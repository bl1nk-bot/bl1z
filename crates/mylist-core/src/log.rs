//! บรรทัด log ของแอปไป stderr
//!
//! ข้อความ log มักมีค่าจากไฟล์ของผู้ใช้ (ชื่อธีม, path, สูตร) ซึ่งอาจมีรหัสควบคุมเทอร์มินัล
//! จึงแปลงอักขระควบคุมเป็นตัวอักษรที่มองเห็นก่อนเขียน เทอร์มินัลไม่ทำตามรหัสในไฟล์

/// บรรทัด log ที่จะเขียน: ขึ้นต้นด้วย `mylist: ` และอักขระควบคุมแสดงเป็นรหัสที่มองเห็น
///
/// # Arguments
///
/// * `message` - ข้อความ log (อาจมีค่าจากไฟล์ของผู้ใช้)
///
/// # Returns
///
/// บรรทัดที่ไม่มีอักขระควบคุม ภาษาอื่นนอกจากอักขระควบคุมคงเดิม
///
/// # Examples
///
/// ```
/// assert_eq!(mylist_core::log::line("ธีม\u{1b}x"), "mylist: ธีม\\u{1b}x");
/// ```
pub fn line(message: &str) -> String {
    let mut out = String::from("mylist: ");
    for c in message.chars() {
        if c.is_control() {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

/// เขียน [`line`] ของข้อความลง stderr
///
/// # Arguments
///
/// * `message` - ข้อความ log
///
/// # Returns
///
/// ไม่มี
///
/// # Examples
///
/// ```
/// mylist_core::log::write("ไฟล์ธีมอ่านไม่ได้: a.json");
/// ```
pub fn write(message: &str) {
    eprintln!("{}", line(message));
}

#[cfg(test)]
mod tests {
    // ข้อความ log ที่มีรหัสควบคุมเทอร์มินัล (ESC) ต้องออกมาเป็นตัวอักษรที่มองเห็น
    // ไม่ใช่ไบต์ควบคุมดิบที่เทอร์มินัลจะทำตาม ส่วนภาษาไทยต้องคงเดิม
    #[test]
    fn control_characters_are_shown_not_sent() {
        let line = super::line("ธีม \u{1b}]0;hacked\u{7}x");
        assert!(!line.chars().any(char::is_control), "{line:?}");
        assert!(line.contains("ธีม"), "{line:?}");
        assert!(line.contains("\\u{1b}"), "{line:?}");
    }
}
