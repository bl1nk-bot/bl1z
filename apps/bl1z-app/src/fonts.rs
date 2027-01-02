//! ฟอนต์ของแอป — ฝังไฟล์ไว้ในไบนารี แล้วลงทะเบียนกับ text system ตอนเปิดแอป
//!
//! ทำไมฝังและลงทะเบียนเอง (ไม่พึ่ง fontconfig ของเครื่อง):
//! - แอปเป็น editor: ต้องได้ผลเหมือนกันทุกเครื่อง รวมเครื่องปิดที่ไม่มีฟอนต์ติดตั้ง
//! - ภาษาไทยต้องไม่กลายเป็นกล่อง และโค้ดต้องมี monospace จริง
//! - ค่า family มาจาก `settings.json` (ค่าตั้ง) ไม่ hardcode ในโค้ดวิดเจ็ต
//!
//! ไฟล์ที่ฝัง: Geist (UI/เนื้อหา), Geist Mono (โค้ด), Noto Sans Thai (ไทย)
//! ใบอนุญาตอยู่ใน `assets/fonts/LICENSE-*.txt` (OFL 1.1 ทั้งคู่)

use crate::settings::Settings;
use gpui::App;
use gpui::component::Theme;
use std::borrow::Cow;

/// ฟอนต์ที่ฝังมากับแอป: (ชื่อ family ที่คาดหวัง, ข้อมูลไบต์)
const BUNDLED: &[(&str, &[u8])] = &[
    ("Geist", include_bytes!("../assets/fonts/Geist-Regular.ttf")),
    ("Geist", include_bytes!("../assets/fonts/Geist-Medium.ttf")),
    (
        "Geist",
        include_bytes!("../assets/fonts/Geist-SemiBold.ttf"),
    ),
    (
        "Geist Mono",
        include_bytes!("../assets/fonts/GeistMono-Regular.ttf"),
    ),
    (
        "Noto Sans Thai",
        include_bytes!("../assets/fonts/NotoSansThai-Regular.ttf"),
    ),
];

/// ลงทะเบียนฟอนต์ที่ฝังมากับแอป แล้วตั้ง family ตาม `settings.fonts`
///
/// ถ้าฟอนต์ที่ตั้งไว้ไม่มีจริง (เช่นผู้ใช้พิมพ์ชื่อผิด) จะฟ้องทาง stderr
/// ไม่ปล่อยให้แอปวาดด้วยฟอนต์อื่นเงียบ ๆ
pub fn install(cx: &mut App, settings: &Settings) {
    let fonts: Vec<Cow<'static, [u8]>> = BUNDLED
        .iter()
        .map(|(_, bytes)| Cow::Borrowed(*bytes))
        .collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("bl1z: ลงทะเบียนฟอนต์ที่ฝังไว้ไม่สำเร็จ: {error}");
    }

    apply(cx, settings);
}

/// family ที่ฝังมากับแอป (เลือกได้เสมอแม้เครื่องไม่ได้ติดตั้ง)
pub fn bundled_families() -> impl Iterator<Item = &'static str> {
    BUNDLED.iter().map(|(family, _)| *family)
}

/// ตั้ง family ตาม `settings.fonts` (เรียกซ้ำได้หลังเปลี่ยนค่าหรือเปลี่ยนธีม)
pub fn apply(cx: &mut App, settings: &Settings) {
    let theme = Theme::global_mut(cx);
    theme.font_family = settings.fonts.ui.clone().into();
    // gpui-component `Editor` วาดข้อความด้วย `mono_font_family` เสมอ (ไม่มี setter ของมันเอง)
    // → ช่องแก้โน้ตจึงต้องตั้งช่องนี้เป็นฟอนต์เนื้อหา (Geist) ไม่ใช่ monospace
    // โค้ด/ตารางฝั่ง preview ยังใช้ `fonts.mono` ตรง ๆ (เราวาดเอง)
    theme.mono_font_family = settings.fonts.editor.clone().into();

    // ตรวจว่ามี family ที่ตั้งไว้จริง — ไม่มี = บอกผู้ใช้ ไม่ใช่เงียบ
    let names = cx.text_system().all_font_names();
    let mut required: Vec<&str> = vec![&settings.fonts.ui, &settings.fonts.editor];
    if settings.fonts.mono != settings.fonts.editor {
        required.push(&settings.fonts.mono);
    }
    for family in required {
        if !names.iter().any(|name| name == family) {
            eprintln!(
                "bl1z: ไม่พบฟอนต์ '{family}' (ตรวจ settings.fonts) — จะใช้ฟอนต์สำรองของระบบไปก่อน"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BUNDLED;

    #[test]
    fn embedded_fonts_are_real_sfnt_files() {
        assert!(BUNDLED.len() >= 4, "ต้องมีฟอนต์ UI/mono/ไทย ครบ");
        for (family, bytes) in BUNDLED {
            assert!(bytes.len() > 10_000, "{family}: ไฟล์เล็กผิดปกติ");
            // sfnt: 0x00010000 (TrueType) หรือ 'OTTO' (CFF)
            let magic = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            assert!(
                magic == 0x0001_0000 || magic == u32::from_be_bytes(*b"OTTO"),
                "{family}: ไม่ใช่ไฟล์ฟอนต์ (magic {magic:#x})"
            );
        }
    }
}
