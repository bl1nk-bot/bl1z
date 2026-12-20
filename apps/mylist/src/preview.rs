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
use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// ความกว้างสูงสุดของรูปย่อเป็น pixel จริง: ช่องที่แสดงรูปกว้างไม่เกินจอ
/// และจอที่กว้างที่สุดที่ใช้กันทั่วไปคือ 8K (7680 pixel)
const MAX_SHOWN_WIDTH: u32 = 7680;

/// ตัวโหลดรูปย่อของ GPUI: ถอดรหัสใน future ของ asset ไม่บล็อกการวาด
enum PreviewLoader {}

impl Asset for PreviewLoader {
    /// (รูปใน vault พร้อมรุ่นของไฟล์, ความสูงเป็น pixel จริงของจอ)
    type Source = (VaultImage, u32);
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(
        source: Self::Source,
        _cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        // future ต้องไม่ยืม App (โหลดเบื้องหลัง) จึงแยก source ออกมาก่อนเข้า async
        let (image, height) = source;
        async move {
            let mut pixels = base_gpui_thumbnail::decode_preview(&image, MAX_SHOWN_WIDTH, height)
                .map_err(|error| {
                ImageCacheError::Asset(SharedString::from(error.to_string()))
            })?;
            // RenderImage ของ GPUI วาด pixel แบบ BGRA (ตัวโหลดรูปของ GPUI เองก็สลับแบบนี้)
            base_view::asset::swap_red_blue(&mut pixels);
            Ok(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
        }
    }
}

/// key ของรูปย่อหนึ่งรูปใน cache ของ GPUI
type PreviewKey = (VaultImage, u32);

/// รูปย่อที่เคยขอแล้วของแต่ละไฟล์ (ทุกความสูง ของรุ่นล่าสุดที่ขอ)
static SHOWN: Mutex<Option<HashMap<PathBuf, Vec<PreviewKey>>>> = Mutex::new(None);

/// รูปย่อสูง `height` จุด (คูณ scale ของจอให้คมบนจอ HiDPI) ของ `image`
///
/// `None` ระหว่างถอดรหัส (หน้าต่างวาดใหม่เองเมื่อเสร็จ) ส่วน `Some(Err)` บอกเหตุที่ถอดรหัสไม่ได้
/// ให้แสดงแทนรูป รูปย่อของรุ่นเก่าของไฟล์เดียวกันถูกลบออกจาก cache ตอนนี้
pub fn card_image(
    image: &VaultImage,
    height: f32,
    window: &mut Window,
    cx: &mut App,
) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
    let pixels = (height * window.scale_factor()).ceil().max(1.0) as u32;
    let key = (image.clone(), pixels);
    let evicted = {
        let mut shown = SHOWN
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        record_shown(shown.get_or_insert_with(HashMap::new), &key)
    };
    for old in evicted {
        cx.remove_asset::<PreviewLoader>(&old);
    }
    window.use_asset::<PreviewLoader>(&key, cx)
}

/// จด `key` ว่าแสดงแล้ว คืนรูปย่อของรุ่นอื่นของไฟล์เดียวกัน (ทุกความสูง) ที่ต้องลบออกจาก cache
fn record_shown(
    shown: &mut HashMap<PathBuf, Vec<PreviewKey>>,
    key: &PreviewKey,
) -> Vec<PreviewKey> {
    let keys = shown.entry(key.0.path().to_path_buf()).or_default();
    let (current, evicted): (Vec<_>, Vec<_>) =
        keys.drain(..).partition(|(image, _)| *image == key.0);
    *keys = current;
    if !keys.contains(key) {
        keys.push(key.clone());
    }
    evicted
}

#[cfg(test)]
mod tests {
    use super::record_shown;
    use base_view::asset::AssetIndex;
    use std::collections::HashMap;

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
        let mut shown = HashMap::new();
        assert!(record_shown(&mut shown, &(old.clone(), 120)).is_empty());
        assert!(record_shown(&mut shown, &(old.clone(), 240)).is_empty());
        assert!(record_shown(&mut shown, &(old.clone(), 120)).is_empty());
        let mut evicted = record_shown(&mut shown, &(new.clone(), 120));
        evicted.sort_by_key(|(_, height)| *height);
        assert_eq!(evicted, vec![(old.clone(), 120), (old, 240)]);
        assert!(record_shown(&mut shown, &(new, 120)).is_empty());
    }
}
