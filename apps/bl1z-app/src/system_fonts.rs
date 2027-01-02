//! ชื่อฟอนต์ที่ติดตั้งในเครื่อง (CoreText / DirectWrite / fontconfig) ใช้ร่วมกันทั้ง CLI, TUI และแอป

use font_kit::source::SystemSource;

/// ชื่อ family ทั้งหมด เรียงตามตัวอักษร ไม่ซ้ำ
pub fn families() -> Result<Vec<String>, String> {
    // Linux โหลด fontconfig ตอนรัน: เครื่องที่ไม่มีต้องได้ข้อความ ไม่ใช่ล้ม
    // (release ใช้ panic = "abort" จึงดัก panic ทีหลังไม่ได้)
    #[cfg(target_os = "linux")]
    if fontconfig_sys::statics::LIB_RESULT.is_err() {
        return Err("fontconfig (libfontconfig.so.1) is not installed".to_owned());
    }
    let mut names = SystemSource::new()
        .all_families()
        .map_err(|error| error.to_string())?;
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    Ok(names)
}

#[cfg(test)]
mod tests {
    #[test]
    fn families_are_sorted_and_unique_or_explain_why_not() {
        match super::families() {
            Ok(names) => assert!(
                names
                    .windows(2)
                    .all(|pair| pair[0].to_lowercase() <= pair[1].to_lowercase()
                        && pair[0] != pair[1])
            ),
            Err(message) => assert!(!message.is_empty()),
        }
    }
}
