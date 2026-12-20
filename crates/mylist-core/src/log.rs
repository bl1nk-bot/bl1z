//! บรรทัด log ของแอปไป stderr
//!
//! ข้อความ log มักมีค่าจากไฟล์ของผู้ใช้ (ชื่อธีม, path, สูตร) ซึ่งอาจมีรหัสควบคุมเทอร์มินัล
//! จึงแปลงอักขระควบคุมเป็นตัวอักษรที่มองเห็นก่อนเขียน เทอร์มินัลไม่ทำตามรหัสในไฟล์

/// บรรทัด log ที่จะเขียน: ขึ้นต้นด้วย `mylist: ` และอักขระควบคุมกับตัวกลับทิศข้อความ
/// แสดงเป็นรหัสที่มองเห็น
///
/// # Arguments
///
/// * `message` - ข้อความ log (อาจมีค่าจากไฟล์ของผู้ใช้)
///
/// # Returns
///
/// บรรทัดที่ไม่มีอักขระควบคุมหรือตัวกลับทิศข้อความ ตัวอักษรอื่นคงเดิม
///
/// # Examples
///
/// ```
/// assert_eq!(mylist_core::log::line("ธีม\u{1b}x"), "mylist: ธีม\\u{1b}x");
/// ```
pub fn line(message: &str) -> String {
    let mut out = String::from("mylist: ");
    for c in message.chars() {
        if c.is_control() || is_bidi_control(c) {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

/// ส่วนต้นของค่าที่จะใส่ใน log ไม่เกิน `max_chars` ตัวอักษร ค่าที่ยาวกว่าถูกตัดแล้วต่อด้วย `…`
///
/// ค่าจากไฟล์ของผู้ใช้ (ชื่อธีม, ค่าในไฟล์) ยาวเท่าไรก็ได้ ตัดก่อนใส่ log ไม่ให้บรรทัดเดียวยาวไม่จำกัด
///
/// # Arguments
///
/// * `text` - ค่าที่จะแสดง
/// * `max_chars` - จำนวนตัวอักษรสูงสุดที่แสดง (ไม่นับ `…`)
///
/// # Returns
///
/// `text` เดิมถ้าไม่เกิน ไม่เช่นนั้น `max_chars` ตัวแรกต่อด้วย `…`
///
/// # Examples
///
/// ```
/// assert_eq!(mylist_core::log::excerpt("ธีมมืด", 10), "ธีมมืด");
/// assert_eq!(mylist_core::log::excerpt("abcdef", 3), "abc…");
/// ```
pub fn excerpt(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

/// อักขระที่สั่งเปลี่ยนทิศข้อความ (bidi) ซึ่งทำให้เทอร์มินัลเรียงบรรทัดใหม่จนอ่านผิด
fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// เขียน [`line`] ของข้อความลง stderr (เขียนไม่ได้ = ข้ามเงียบ ๆ ไม่ panic)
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
    // stderr ปิดหรือเขียนไม่ได้: ไม่ทำอะไร การเขียน log ต้องไม่ทำให้แอปล้มแทนงานเดิม
    // (eprintln! จะ panic ในกรณีนี้)
    use std::io::Write;
    let _ = writeln!(std::io::stderr().lock(), "{}", line(message));
}

#[cfg(test)]
mod tests {
    // ตัวกลับทิศข้อความ (bidi เช่น U+202E) ในชื่อไฟล์ต้องออกมาเป็นรหัสที่มองเห็น
    // ไม่งั้นเทอร์มินัลจะเรียงข้อความใหม่จนอ่านชื่อไฟล์ผิด
    #[test]
    fn bidi_controls_are_shown_not_sent() {
        let line = super::line("theme\u{202e}nosj.evil");
        assert!(!line.contains('\u{202e}'), "{line:?}");
        assert!(line.contains("\\u{202e}"), "{line:?}");
    }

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
