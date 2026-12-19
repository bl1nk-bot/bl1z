//! รูปในช่องตาราง: ถอดรหัสแล้วย่อเหลือขนาดที่แสดง ผ่าน cache asset ของ GPUI
//!
//! `img(path)` ของ GPUI ถอดรหัสและถือรูปเต็มขนาดไว้ใน cache (ได้ถึง 4096x4096 ≈ 64 MB ต่อรูป);
//! ที่นี่ถอดรหัสเต็มแค่ชั่วคราวแล้วเก็บรูปย่อ GPUI โหลดครั้งเดียวต่อ (ไฟล์, ความสูง)
//! ความสูงมีแค่สองค่าในแอป (แถวตารางและรูปการ์ด) คูณ scale ของแต่ละจอที่หน้าต่างเคยอยู่
//! จำนวนรูปย่อต่อไฟล์จึงมีจำกัด ย้ายจอกลับไปมาใช้รูปเดิมใน cache ไม่โหลดเพิ่ม

use gpui::{App, Asset, ImageCacheError, ImageSource, RenderImage, SharedString, Window};
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

/// ความกว้างสูงสุดของรูปย่อเป็น pixel จริง: ช่องที่แสดงรูปกว้างไม่เกินจอ
/// และจอที่กว้างที่สุดที่ใช้กันทั่วไปคือ 8K (7680 pixel)
const MAX_SHOWN_WIDTH: u32 = 7680;

/// ตัวโหลดรูปย่อของ GPUI: ถอดรหัสใน future ของ asset ไม่บล็อกการวาด
enum PreviewLoader {}

impl Asset for PreviewLoader {
    /// (ไฟล์รูป, ความสูงเป็น pixel จริงของจอ)
    type Source = (PathBuf, u32);
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(
        source: Self::Source,
        _cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        // future ต้องไม่ยืม App (โหลดเบื้องหลัง) จึงแยก source ออกมาก่อนเข้า async
        let (path, height) = source;
        async move {
            let mut pixels = base_view::asset::decode_preview(&path, MAX_SHOWN_WIDTH, height)
                .map_err(|error| ImageCacheError::Asset(SharedString::from(error.to_string())))?;
            // RenderImage ของ GPUI วาด pixel แบบ BGRA (ตัวโหลดรูปของ GPUI เองก็สลับแบบนี้)
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            Ok(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
        }
    }
}

/// แหล่งรูปสำหรับ `img()` ที่เก็บรูปย่อสูง `height` จุด (คูณ scale ของจอให้คมบนจอ HiDPI)
///
/// SVG ส่งเป็น path ตรง ๆ เพราะ GPUI วาด SVG ตามขนาดที่แสดงอยู่แล้ว
pub fn source(path: PathBuf, height: f32) -> ImageSource {
    let is_svg = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
    if is_svg {
        return path.into();
    }
    ImageSource::Custom(Arc::new(move |window: &mut Window, cx: &mut App| {
        let pixels = (height * window.scale_factor()).ceil().max(1.0) as u32;
        window.use_asset::<PreviewLoader>(&(path.clone(), pixels), cx)
    }))
}
