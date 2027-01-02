//! รูปหน้าการ์ด: ถอดรหัสแล้วย่อเหลือขนาดที่แสดง ผ่าน cache asset ของ GPUI (ตารางไม่วาดรูป)
//!
//! `img(path)` ของ GPUI ถอดรหัสและถือรูปเต็มขนาดไว้ใน cache (ได้ถึง 4096x4096 ≈ 64 MB ต่อรูป)
//! และอ่านไฟล์เองโดยไม่ผ่านการกัน vault; ที่นี่ถอดผ่าน [`base_gpui_thumbnail::decode_preview`]
//! ทุกชนิด (SVG ด้วย) แล้วเก็บแค่รูปย่อ GPUI โหลดครั้งเดียวต่อ (ไฟล์และรุ่นของไฟล์, ความสูง)
//! ไฟล์ที่ถูกเขียนทับได้รุ่นใหม่เมื่อโหลดตารางใหม่ จึงไม่แสดงรูปเก่าค้าง และรูปย่อของรุ่นเก่า
//! ถูกลบออกจาก cache ทันทีที่ขอรุ่นใหม่ (cache ของ GPUI ไม่ลบเอง) จึงไม่สะสมตามจำนวนครั้งที่แก้ไฟล์
//! ความสูงมีค่าเดียวในแอป (รูปการ์ด) คูณ scale ของแต่ละจอที่หน้าต่างเคยอยู่
//! จำนวนรูปย่อต่อไฟล์จึงมีจำกัด ย้ายจอกลับไปมาใช้รูปเดิมใน cache ไม่โหลดเพิ่ม

use base_view::asset::VaultImage;
use gpui::{App, Asset, ImageCacheError, RenderImage, SharedString, Window};
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// ด้านที่ยาวสุดของรูปครอบกล่องเป็น pixel จริง กันการถอดรหัสรูปสัดส่วนสุดโต่งเต็มขนาด
const MAX_COVER_SIDE: u32 = 4096;

/// ความกว้างสูงสุดของรูปย่อเป็น pixel จริง: ช่องที่แสดงรูปกว้างไม่เกินจอ
/// และจอที่กว้างที่สุดที่ใช้กันทั่วไปคือ 8K (7680 pixel)
const MAX_SHOWN_WIDTH: u32 = 7680;

/// กล่องที่รูปย่อต้องพอดี เป็น pixel จริงของจอ: (กว้าง, สูง, ครอบเต็มกล่องหรือไม่)
/// ครอบ (cover) = ถอดรหัสให้ใหญ่พอครอบกล่องโดยไม่ต้องขยายตอนวาด; ไม่ครอบ = ย่อให้อยู่ในกล่อง
type PreviewBox = (u32, u32, bool);

/// key ของรูปย่อหนึ่งรูปใน cache ของ GPUI
type PreviewKey = (VaultImage, PreviewBox);

/// ตัวโหลดรูปย่อของ GPUI: ถอดรหัสใน future ของ asset ไม่บล็อกการวาด
enum PreviewLoader {}

impl Asset for PreviewLoader {
    type Source = (VaultImage, PreviewBox);
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(
        source: Self::Source,
        _cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        // future ต้องไม่ยืม App (โหลดเบื้องหลัง) จึงแยก source ออกมาก่อนเข้า async
        let (image, (width, height, cover)) = source;
        async move {
            let (target_width, target_height) = if cover {
                cover_target(&image, width, height)
            } else {
                (MAX_SHOWN_WIDTH, height)
            };
            let mut pixels =
                base_gpui_thumbnail::decode_preview(&image, target_width, target_height).map_err(
                    |error| ImageCacheError::Asset(SharedString::from(error.to_string())),
                )?;
            // RenderImage ของ GPUI วาด pixel แบบ BGRA (ตัวโหลดรูปของ GPUI เองก็สลับแบบนี้)
            base_view::asset::swap_red_blue(&mut pixels);
            Ok(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
        }
    }
}

/// ขนาดที่ถอดรหัสรูปให้ครอบกล่องได้พอดี; ไม่ใช่ raster หรืออ่านขนาดไม่ได้ ใช้ขนาดกล่องแทน
fn cover_target(image: &VaultImage, width: u32, height: u32) -> (u32, u32) {
    match image.raster_dimensions() {
        Ok(Some((source_width, source_height))) => {
            cover_size(source_width, source_height, width, height)
        }
        _ => (width, height),
    }
}

/// ขนาดรูป `source_width` x `source_height` ที่ครอบกล่อง `width` x `height` ได้โดยไม่ขยายรูปต้นฉบับ
/// ด้านที่สั้นกว่าจะถูกขยายจนเต็มกล่อง แล้วจำกัดทั้งสองด้านไม่เกิน [`MAX_COVER_SIDE`]
/// (รูปสัดส่วนสุดโต่งจากไฟล์ที่ไม่น่าเชื่อถือจะถอดรหัสเต็มขนาดไม่ได้)
fn cover_size(source_width: u32, source_height: u32, width: u32, height: u32) -> (u32, u32) {
    let scale = f64::max(
        f64::from(width) / f64::from(source_width.max(1)),
        f64::from(height) / f64::from(source_height.max(1)),
    );
    let out_width = (f64::from(source_width) * scale).ceil().max(1.0);
    let out_height = (f64::from(source_height) * scale).ceil().max(1.0);
    let max = f64::from(MAX_COVER_SIDE);
    let shrink = (max / out_width).min(max / out_height).min(1.0);
    let fit = |side: f64| (side * shrink).ceil().clamp(1.0, max) as u32;
    (fit(out_width), fit(out_height))
}

/// จำนวนไฟล์ที่จำรูปย่อไว้ใน cache (หน้าจอแสดงการ์ดพร้อมกันไม่กี่สิบใบ
/// เลื่อนกลับไปดูไฟล์ล่าสุดยังไม่ต้องถอดรหัสใหม่) ไฟล์ที่ไม่ได้แสดงนานที่สุดถูกลบออกก่อน
const MAX_SHOWN_FILES: usize = 128;

/// ไฟล์ที่แสดงภายในช่วงนี้ยังถือว่าอยู่บนจอ ไม่ถูกลบแม้จำเกิน [`MAX_SHOWN_FILES`]
/// (หน้าจอวาดรูปที่ยังเห็นซ้ำทุกเฟรม เวลาจึงสดอยู่เสมอ)
const RECENTLY_SHOWN: Duration = Duration::from_secs(1);

/// รูปย่อที่จดว่าแสดงแล้ว: ของแต่ละไฟล์ (ทุกความสูง ของรุ่นล่าสุด) และลำดับที่แสดงล่าสุด
#[derive(Default)]
struct ShownImages {
    keys: HashMap<PathBuf, Vec<PreviewKey>>,
    /// path ของไฟล์กับเวลาที่แสดงล่าสุด เรียงจากที่แสดงนานที่สุดไปล่าสุด
    order: VecDeque<(PathBuf, Instant)>,
}

impl ShownImages {
    /// จด `key` ว่าแสดงตอนนี้ ดู [`ShownImages::record_at`]
    fn record(&mut self, key: &PreviewKey) -> Vec<PreviewKey> {
        self.record_at(key, Instant::now())
    }

    /// จด `key` ว่าแสดงเมื่อ `now` คืนรูปย่อที่ต้องลบออกจาก cache: รุ่นอื่นของไฟล์เดียวกัน
    /// (ทุกความสูง) และรูปย่อทั้งหมดของไฟล์ที่ไม่ได้แสดงนานที่สุดเมื่อจำเกิน [`MAX_SHOWN_FILES`] ไฟล์
    /// ไฟล์ที่แสดงภายใน [`RECENTLY_SHOWN`] ไม่ถูกลบ (จำเกินชั่วคราวได้ ลบเมื่อพ้นจอไปแล้ว)
    fn record_at(&mut self, key: &PreviewKey, now: Instant) -> Vec<PreviewKey> {
        let path = key.0.path().to_path_buf();
        self.order.retain(|(shown, _)| *shown != path);
        self.order.push_back((path.clone(), now));
        let keys = self.keys.entry(path).or_default();
        let (current, mut evicted): (Vec<_>, Vec<_>) =
            keys.drain(..).partition(|(image, _)| *image == key.0);
        *keys = current;
        if !keys.contains(key) {
            keys.push(key.clone());
        }
        while self.order.len() > MAX_SHOWN_FILES {
            match self.order.front() {
                Some((_, at)) if now.saturating_duration_since(*at) >= RECENTLY_SHOWN => {}
                _ => break,
            }
            if let Some((oldest, _)) = self.order.pop_front() {
                evicted.extend(self.keys.remove(&oldest).unwrap_or_default());
            }
        }
        evicted
    }
}

/// รูปย่อที่แสดงแล้วทั้งโปรเซส (cache รูปของ GPUI เป็นของทั้งแอป)
static SHOWN: Mutex<Option<ShownImages>> = Mutex::new(None);

/// รูปย่อของ `image` ให้พอดีกล่อง `size` จุด (คูณ scale ของจอให้คมบนจอ HiDPI)
///
/// `cover` = ครอบกล่องเต็ม (ถอดรหัสให้ใหญ่พอ ไม่ต้องขยายตอนวาด) ไม่เช่นนั้นย่อให้อยู่ในกล่อง
/// `None` ระหว่างถอดรหัส (หน้าต่างวาดใหม่เองเมื่อเสร็จ) ส่วน `Some(Err)` บอกเหตุที่ถอดรหัสไม่ได้
/// ให้แสดงแทนรูป รูปย่อของรุ่นเก่าของไฟล์เดียวกันถูกลบออกจาก cache ตอนนี้
pub fn card_image(
    image: &VaultImage,
    (width, height): (f32, f32),
    cover: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
    let scale = window.scale_factor();
    let device = |points: f32| (points * scale).ceil().max(1.0) as u32;
    let key = (image.clone(), (device(width), device(height), cover));
    let evicted = {
        let mut shown = SHOWN
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        shown.get_or_insert_with(ShownImages::default).record(&key)
    };
    for old in evicted {
        cx.remove_asset::<PreviewLoader>(&old);
    }
    window.use_asset::<PreviewLoader>(&key, cx)
}

#[cfg(test)]
mod tests {
    use super::{MAX_COVER_SIDE, MAX_SHOWN_FILES, RECENTLY_SHOWN, ShownImages, cover_size};
    use base_view::asset::AssetIndex;
    use std::time::Instant;

    /// กล่องแบบไม่ครอบ สูงเท่ากันทั้งสองด้าน (ใช้กับเทสต์ cache)
    fn boxed(height: u32) -> super::PreviewBox {
        (height, height, false)
    }

    // ครอบกล่องแล้วต้องไม่เล็กกว่ากล่องในทั้งสองด้าน และไม่ถอดใหญ่กว่าที่จำเป็นเกินหนึ่งพิกเซล
    #[test]
    fn cover_size_fills_the_box_without_upscaling_the_source() {
        let (width, height) = cover_size(900, 1600, 800, 200);
        assert!(width >= 800 && height >= 200, "{width}x{height}");
        assert!(width <= 801, "{width}x{height}");

        let (width, height) = cover_size(400, 300, 200, 200);
        assert!(width >= 200 && height >= 200, "{width}x{height}");
        assert!(width <= 268 && height <= 201, "{width}x{height}");
    }

    // เกินเพดาน: ย่อทั้งสองด้านตามสัดส่วน ไม่ตัดรูป และไม่เกิน MAX_COVER_SIDE
    #[test]
    fn cover_size_is_bounded_on_both_sides() {
        let (width, height) = cover_size(20_000, 10, 100, 10);
        assert_eq!(width, MAX_COVER_SIDE);
        assert!((1..=MAX_COVER_SIDE).contains(&height));

        // สัดส่วนสุดโต่งแบบ 1 x 16 ล้าน pixel: ความสูงต้องไม่พุ่งไปถึงหลายหมื่นล้าน
        let (width, height) = cover_size(1, 16_777_216, 800, 200);
        assert!((1..=MAX_COVER_SIDE).contains(&width), "{width}x{height}");
        assert_eq!(height, MAX_COVER_SIDE);
    }

    // รูปย่อที่จดว่าแสดงแล้วเก็บไว้ไม่เกิน MAX_SHOWN_FILES ไฟล์: ไฟล์ที่ไม่ได้แสดงนานที่สุด
    // (และพ้นจอไปแล้ว) ถูกคืนให้ลบออกจาก cache เลื่อนดู vault ใหญ่นาน ๆ หน่วยความจำจึงไม่โตไม่หยุด
    // ไฟล์ที่เพิ่งแสดงซ้ำนับเป็นไฟล์ล่าสุด ไม่ถูกลบก่อน
    #[test]
    fn shown_images_keep_only_the_latest_files() {
        let vault = tempfile::tempdir().unwrap();
        let assets = AssetIndex::new(vault.path());
        let images: Vec<_> = (0..=MAX_SHOWN_FILES)
            .map(|index| {
                let name = format!("{index}.png");
                image::RgbaImage::new(1, 1)
                    .save(vault.path().join(&name))
                    .unwrap();
                assets.resolve_image(&name).unwrap()
            })
            .collect();
        let mut shown = ShownImages::default();
        let start = Instant::now();
        for image in &images[..MAX_SHOWN_FILES] {
            assert!(
                shown
                    .record_at(&(image.clone(), boxed(120)), start)
                    .is_empty()
            );
        }
        let later = start + RECENTLY_SHOWN;
        assert!(
            shown
                .record_at(&(images[0].clone(), boxed(120)), later)
                .is_empty()
        );
        let evicted = shown.record_at(&(images[MAX_SHOWN_FILES].clone(), boxed(120)), later);
        assert_eq!(evicted, vec![(images[1].clone(), boxed(120))]);
    }

    // หน้าจอแสดงการ์ดเกิน MAX_SHOWN_FILES ใบพร้อมกัน (จดติด ๆ กันในเฟรมเดียว): ไม่มีรูปไหนถูกคืนให้ลบ
    // ไม่อย่างนั้นรูปที่ยังอยู่บนจอถูกลบแล้วถอดรหัสใหม่ทุกเฟรม
    #[test]
    fn images_shown_together_are_not_evicted() {
        let vault = tempfile::tempdir().unwrap();
        let assets = AssetIndex::new(vault.path());
        let mut shown = ShownImages::default();
        // เวลาเดียวกันทุกรูป: ไม่ขึ้นกับว่าเครื่องที่รันเทสต์ช้าแค่ไหน
        let start = Instant::now();
        for index in 0..=MAX_SHOWN_FILES + 10 {
            let name = format!("{index}.png");
            image::RgbaImage::new(1, 1)
                .save(vault.path().join(&name))
                .unwrap();
            let image = assets.resolve_image(&name).unwrap();
            assert!(
                shown.record_at(&(image, boxed(120)), start).is_empty(),
                "{name}"
            );
        }
        // เฟรมหลังจากนั้นที่แสดงไฟล์ใหม่: ไฟล์ที่พ้นจอไปแล้วถูกคืนให้ลบ จนเหลือ MAX_SHOWN_FILES ไฟล์
        image::RgbaImage::new(1, 1)
            .save(vault.path().join("next.png"))
            .unwrap();
        let next = assets.resolve_image("next.png").unwrap();
        let evicted = shown.record_at(&(next, boxed(120)), start + RECENTLY_SHOWN);
        assert_eq!(evicted.len(), 12);
    }

    // รูปเดียวกันที่สองความสูง (สองจอ) เก็บไว้ทั้งคู่ แต่เมื่อไฟล์ถูกเขียนทับเป็นรุ่นใหม่
    // รูปย่อของรุ่นเก่าทุกความสูงถูกคืนให้ลบออกจาก cache เหลือแค่ของรุ่นใหม่
    #[test]
    fn older_versions_of_a_shown_image_are_evicted() {
        let vault = tempfile::tempdir().unwrap();
        let path = vault.path().join("a.png");
        image::RgbaImage::new(2, 2).save(&path).unwrap();
        let old = AssetIndex::new(vault.path())
            .resolve_image("a.png")
            .unwrap();
        image::RgbaImage::new(4, 4).save(&path).unwrap();
        let new = AssetIndex::new(vault.path())
            .resolve_image("a.png")
            .unwrap();
        assert_ne!(old, new);
        let mut shown = ShownImages::default();
        assert!(shown.record(&(old.clone(), boxed(120))).is_empty());
        assert!(shown.record(&(old.clone(), boxed(240))).is_empty());
        assert!(shown.record(&(old.clone(), boxed(120))).is_empty());
        let mut evicted = shown.record(&(new.clone(), boxed(120)));
        evicted.sort_by_key(|(_, (_, height, _))| *height);
        assert_eq!(evicted, vec![(old.clone(), boxed(120)), (old, boxed(240))]);
        assert!(shown.record(&(new, boxed(120))).is_empty());
    }
}
