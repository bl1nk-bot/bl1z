//! รูปหน้าการ์ด: ถอดรหัสแล้วย่อเหลือขนาดที่แสดง ผ่าน cache asset ของ GPUI (ตารางไม่วาดรูป)
//!
//! `img(path)` ของ GPUI ถอดรหัสและถือรูปเต็มขนาดไว้ใน cache (ได้ถึง 4096x4096 ≈ 64 MB ต่อรูป)
//! และอ่านไฟล์เองโดยไม่ผ่านการกัน vault; ที่นี่ถอดผ่าน [`base_gpui_thumbnail::decode_preview`]
//! ทุกชนิด (SVG ด้วย) แล้วเก็บแค่รูปย่อ GPUI โหลดครั้งเดียวต่อ (ไฟล์และรุ่นของไฟล์, ความสูง)
//! ไฟล์ที่ถูกเขียนทับได้รุ่นใหม่เมื่อโหลดตารางใหม่ จึงไม่แสดงรูปเก่าค้างใน cache
//! ความสูงมีค่าเดียวในแอป (รูปการ์ด) คูณ scale ของแต่ละจอที่หน้าต่างเคยอยู่
//! จำนวนรูปย่อต่อไฟล์จึงมีจำกัด ย้ายจอกลับไปมาใช้รูปเดิมใน cache ไม่โหลดเพิ่ม

use base_view::asset::VaultImage;
use gpui::{App, Asset, ImageCacheError, ImageSource, RenderImage, SharedString, Window};
use std::future::Future;
use std::sync::Arc;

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

/// แหล่งรูปสำหรับ `img()` ที่เก็บรูปย่อสูง `height` จุด (คูณ scale ของจอให้คมบนจอ HiDPI)
pub fn source(image: VaultImage, height: f32) -> ImageSource {
    ImageSource::Custom(Arc::new(move |window: &mut Window, cx: &mut App| {
        let pixels = (height * window.scale_factor()).ceil().max(1.0) as u32;
        window.use_asset::<PreviewLoader>(&(image.clone(), pixels), cx)
    }))
}
