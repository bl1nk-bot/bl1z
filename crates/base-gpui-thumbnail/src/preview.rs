//! รูปในช่องตาราง/การ์ดสำหรับฝั่ง GUI: รูป raster ที่ base-view ถอดแล้ว และ SVG ที่วาดที่นี่
//!
//! base-view (core crate) หาไฟล์ ตรวจ และอ่านรูปจากไฟล์ใต้ vault แต่ไม่วาด
//! การวาด SVG เป็น pixel อยู่ที่ crate ฝั่ง render นี้ ใช้ร่วมกันทั้งภาพย่อและแอป

use base_view::asset::{AssetError, Preview, VaultImage};
use image::RgbaImage;
use std::sync::{Arc, Condvar, LazyLock, Mutex};

/// รูปของ `image` ที่พอดีกรอบ `max_width` x `max_height` (pixel จริงของจอ)
///
/// รูป raster ได้จาก [`VaultImage::decode_preview`] ตรง ๆ ส่วน SVG วาดให้พอดีกรอบตามสัดส่วนเดิม
/// (ขยายได้เพราะเป็นภาพเวกเตอร์) โดยไม่อ่าน href ที่เป็น path/URL
///
/// # Arguments
///
/// * `image` - รูปที่หาเจอใน vault
/// * `max_width` - ความกว้างสูงสุด
/// * `max_height` - ความสูงสูงสุด
///
/// # Returns
///
/// รูป RGBA หรือ [`AssetError`] ที่บอกว่าทำไมแสดงไม่ได้
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// std::fs::write(
///     dir.path().join("dot.svg"),
///     r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"/>"#,
/// )
/// .unwrap();
/// let found = base_view::asset::AssetIndex::new(dir.path()).resolve_image("dot.svg").unwrap();
/// let drawn = base_gpui_thumbnail::decode_preview(&found, 100, 10).unwrap();
/// assert_eq!(drawn.dimensions(), (20, 10));
/// ```
pub fn decode_preview(
    image: &VaultImage,
    max_width: u32,
    max_height: u32,
) -> Result<RgbaImage, AssetError> {
    decode_in_slot(
        &DECODE_SLOTS,
        || image.decode_preview(max_width, max_height),
        |text| render_svg(text, max_width.max(1), max_height.max(1)),
    )
}

/// อ่านรูปด้วย `read` แล้ววาด SVG ด้วย `render` ภายในช่องถอดรหัสเดียวกันของ `slots`
///
/// ถอดรหัสเต็มขนาดได้ถึง 64 MB ต่อรูป และ tree ของ SVG ก็ใหญ่ได้ตามข้อความ จึงถือช่องไว้ทั้งสองขั้น
/// (การ์ดหลายใบขอพร้อมกันได้ หน่วยความจำตอนถอดไม่เกินจำนวนช่อง)
fn decode_in_slot(
    slots: &DecodeSlots,
    read: impl FnOnce() -> Result<Preview, AssetError>,
    render: impl FnOnce(&[u8]) -> Result<RgbaImage, AssetError>,
) -> Result<RgbaImage, AssetError> {
    slots.run(|| match read()? {
        Preview::Raster(pixels) => Ok(pixels),
        Preview::Svg(text) => render(&text),
    })
}

/// จำนวนรูปที่ถอดรหัสพร้อมกันได้ทั้งโปรเซส
const MAX_PARALLEL_DECODES: usize = 2;

static DECODE_SLOTS: DecodeSlots = DecodeSlots::new(MAX_PARALLEL_DECODES);

/// ช่องถอดรหัสที่มีจำกัด: งานที่เกินรอจนมีช่องว่าง (หน่วยความจำตอนถอดไม่เกินจำนวนช่อง x รูปเต็ม)
struct DecodeSlots {
    busy: Mutex<usize>,
    freed: Condvar,
    limit: usize,
}

impl DecodeSlots {
    const fn new(limit: usize) -> Self {
        Self {
            busy: Mutex::new(0),
            freed: Condvar::new(),
            limit,
        }
    }

    /// ทำ `work` เมื่อได้ช่อง คืนช่องเมื่อเสร็จ (รวมกรณี panic)
    fn run<T>(&self, work: impl FnOnce() -> T) -> T {
        struct Taken<'a>(&'a DecodeSlots);
        impl Drop for Taken<'_> {
            fn drop(&mut self) {
                *self.0.lock() -= 1;
                self.0.freed.notify_one();
            }
        }
        let mut busy = self.lock();
        while *busy >= self.limit {
            busy = self
                .freed
                .wait(busy)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        *busy += 1;
        drop(busy);
        let _taken = Taken(self);
        work()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, usize> {
        // ตัวนับเสียหายได้แค่เมื่อ thread อื่น panic ระหว่างถือ lock; ตัวนับเองยังถูกต้อง
        self.busy
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// ฟอนต์ของระบบสำหรับข้อความใน SVG โหลดครั้งเดียวต่อโปรเซส (โหลดเมื่อวาด SVG ครั้งแรก)
static SYSTEM_FONTS: LazyLock<Arc<resvg::usvg::fontdb::Database>> = LazyLock::new(|| {
    let mut fonts = resvg::usvg::fontdb::Database::new();
    fonts.load_system_fonts();
    Arc::new(fonts)
});

/// วาด SVG ให้พอดีกรอบตามสัดส่วนเดิม (ขยายได้เพราะเป็นภาพเวกเตอร์)
///
/// href ที่เป็น path/URL ไม่ถูกอ่านเลย รูป raster ที่ฝังแบบ `data:` (ทุกชั้น) ต้องไม่เกิน [`MAX_IMAGE_PIXELS`]
/// ส่วน SVG ที่ฝังแบบ `data:` เป็นภาพเวกเตอร์ วาดลงในกรอบเดียวกับรูปนอก จึงไม่มีขนาด pixel ของตัวเอง
/// แต่ต้องผ่าน [`check_embedded_svg`] เหมือนไฟล์ SVG (รูป raster ที่อยู่ใน SVG ชั้นในผ่านตัวตรวจเดียวกันนี้)
///
/// [`check_embedded_svg`]: base_view::asset::check_embedded_svg
///
/// [`MAX_IMAGE_PIXELS`]: base_view::asset::MAX_IMAGE_PIXELS
fn render_svg(text: &[u8], box_width: u32, box_height: u32) -> Result<RgbaImage, AssetError> {
    use resvg::usvg;
    let options = usvg::Options {
        fontdb: SYSTEM_FONTS.clone(),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|mime, data, options| {
                let bounded = if mime == "image/svg+xml" {
                    // SVG ชั้นในผ่านกฎเดียวกับไฟล์ SVG (ตัวสแกนชั้นนอกอ่าน base64 ข้างในไม่ออก)
                    base_view::asset::check_embedded_svg(&data).is_ok()
                } else {
                    imagesize::blob_size(&data).is_ok_and(|size| {
                        base_view::asset::check_pixels(size.width as u64, size.height as u64)
                            .is_ok()
                    })
                };
                bounded
                    .then(|| {
                        (usvg::ImageHrefResolver::default_data_resolver())(mime, data, options)
                    })
                    .flatten()
            }),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_data(text, &options)
        .map_err(|error| AssetError::Unreadable(error.to_string()))?;
    let size = tree.size();
    let scale = (box_width as f32 / size.width()).min(box_height as f32 / size.height());
    let width = (size.width() * scale).round().clamp(1.0, box_width as f32) as u32;
    let height = (size.height() * scale)
        .round()
        .clamp(1.0, box_height as f32) as u32;
    base_view::asset::check_pixels(u64::from(width), u64::from(height))?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| AssetError::Unreadable("SVG ขนาดไม่ถูกต้อง".into()))?;
    // อัตราย่อเดียวกันทั้งสองด้าน: ด้านที่ปัดขึ้นเป็น 1 pixel ต้องไม่ถูกยืดให้เต็ม pixel นั้น
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    // tiny-skia เก็บสีแบบ premultiplied แต่ RgbaImage เป็นสีตรง
    let pixels = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    RgbaImage::from_raw(width, height, pixels)
        .ok_or_else(|| AssetError::Unreadable("SVG ขนาดไม่ถูกต้อง".into()))
}

#[cfg(test)]
mod tests {
    use super::{DecodeSlots, decode_in_slot};
    use base_view::asset::Preview;
    use image::RgbaImage;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // 8 รูปขอถอดรหัสพร้อมกัน: ถอดอยู่จริงพร้อมกันได้ไม่เกิน 2 รูป (หน่วยความจำตอนถอดไม่เกิน 2 รูปเต็ม)
    // และทุกรูปได้ถอดครบ ไม่มีรูปไหนค้าง
    #[test]
    fn at_most_two_decodes_run_at_once() {
        let slots = DecodeSlots::new(2);
        let (running, peak, done) = (
            AtomicUsize::new(0),
            AtomicUsize::new(0),
            AtomicUsize::new(0),
        );
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    slots.run(|| {
                        let now = running.fetch_add(1, Ordering::SeqCst) + 1;
                        peak.fetch_max(now, Ordering::SeqCst);
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        running.fetch_sub(1, Ordering::SeqCst);
                        done.fetch_add(1, Ordering::SeqCst);
                    })
                });
            }
        });
        assert_eq!(peak.load(Ordering::SeqCst), 2);
        assert_eq!(done.load(Ordering::SeqCst), 8);
    }

    // SVG ถูกวาดระหว่างที่ยังถือช่องถอดรหัสอยู่ (tree ของ SVG และ pixmap กินหน่วยความจำเหมือนรูปเต็มขนาด):
    // ตอนวาดต้องมีช่องที่ถูกใช้อยู่ 1 ช่อง ไม่ใช่ 0
    #[test]
    fn svg_is_rendered_inside_a_decode_slot() {
        let slots = DecodeSlots::new(2);
        let busy_while_rendering = std::cell::Cell::new(0);
        let drawn = decode_in_slot(
            &slots,
            || Ok(Preview::Svg(b"<svg/>".to_vec())),
            |_| {
                busy_while_rendering.set(*slots.lock());
                Ok(RgbaImage::new(1, 1))
            },
        );
        assert!(drawn.is_ok());
        assert_eq!(busy_while_rendering.get(), 1);
    }
}
