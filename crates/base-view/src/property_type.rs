//! ชนิดของ property ที่อนุมานจากค่าจริงในคอลัมน์
//!
//! `.base` ของ Obsidian ไม่เก็บ type ไว้ (ยกเว้นสูตรที่ขึ้นต้น `formula.`)
//! จึงอนุมานจากตัวอย่างค่า: วันที่, ตัวเลข, ลิงก์, อีเมล, list, multi_select

/// ชนิด property ที่ตารางใช้เลือกไอคอนและการจัดวาง
///
/// ชนิดของคอลัมน์ที่ขึ้นต้นด้วย `formula.` และ `file.` จะถูกเลือกจากชื่อ
/// ก่อนพิจารณาค่าตัวอย่าง ส่วนคอลัมน์ทั่วไปจะเลือกจากค่าที่ไม่ว่างสูงสุด 20 ค่าแรก
///
/// # Examples
///
/// ```
/// use base_view::property_type::{infer_property_type, PropertyType};
/// let kind = infer_property_type("priority", ["1", "2"].into_iter());
/// assert_eq!(kind, PropertyType::Number);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyType {
    Text,
    Number,
    Date,
    List,
    MultiSelect,
    Formula,
    File,
    Link,
    Email,
}

/// ตรวจว่าข้อความเป็นตัวเลขที่ renderer จัดวางได้หรือไม่
///
/// # Arguments
///
/// * `value` - ข้อความที่อาจเป็นจำนวนจริง โดยอนุญาต whitespace รอบค่า
///
/// # Returns
///
/// `true` เมื่อ parse เป็น `f64` ที่ไม่ใช่ค่าว่างและไม่เป็นอนันต์หรือ `NaN`
///
/// # Examples
///
/// ```
/// use base_view::property_type::is_numeric_text;
/// assert!(is_numeric_text(" 42.5 "));
/// assert!(!is_numeric_text("pending"));
/// ```
pub fn is_numeric_text(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && trimmed
            .parse::<f64>()
            .is_ok_and(|number| number.is_finite())
}

/// อนุมานชนิดจากชื่อคอลัมน์และตัวอย่างค่า โดยข้ามค่าว่าง
///
/// ชื่อคอลัมน์ที่ขึ้นต้นด้วย `formula.` หรือ `file.` มี precedence เหนือค่าตัวอย่าง
/// ส่วนคอลัมน์อื่นจะตรวจเฉพาะ 20 ค่าที่ไม่ว่างแรกตามลำดับที่ iterator ให้มา
///
/// # Arguments
///
/// * `column` - ชื่อคอลัมน์ที่ใช้ตรวจ prefix พิเศษ
/// * `values` - iterator ของค่าที่ใช้อนุมานชนิด
///
/// # Returns
///
/// `PropertyType` ที่เหมาะกับชื่อคอลัมน์หรือค่าตัวอย่าง หากไม่มีตัวอย่างจะคืน `Text`
///
/// # Examples
///
/// ```
/// use base_view::property_type::{infer_property_type, PropertyType};
/// let kind = infer_property_type("formula.total", ["1"].into_iter());
/// assert_eq!(kind, PropertyType::Formula);
/// ```
pub fn infer_property_type<'a>(
    column: &str,
    values: impl Iterator<Item = &'a str>,
) -> PropertyType {
    let lowered = column.to_ascii_lowercase();
    if lowered.starts_with("formula.") {
        return PropertyType::Formula;
    }
    if lowered.starts_with("file.") {
        return PropertyType::File;
    }

    let samples: Vec<&str> = values
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .take(20)
        .collect();
    if samples.is_empty() {
        return PropertyType::Text;
    }

    if samples.iter().all(|value| looks_like_email(value)) {
        return PropertyType::Email;
    }
    if samples.iter().all(|value| looks_like_url(value)) {
        return PropertyType::Link;
    }
    if samples.iter().all(|value| looks_like_date(value)) {
        return PropertyType::Date;
    }
    if samples.iter().all(|value| looks_like_number(value)) {
        return PropertyType::Number;
    }

    let has_commas = samples
        .iter()
        .any(|value| value.contains(',') || value.contains(';'));
    if has_commas {
        return PropertyType::MultiSelect;
    }
    let multiline_list = samples
        .iter()
        .any(|value| value.starts_with("- ") || value.contains("\n- "));
    if multiline_list {
        return PropertyType::List;
    }

    PropertyType::Text
}

fn looks_like_number(value: &str) -> bool {
    value.parse::<f64>().is_ok_and(|number| number.is_finite())
}

fn looks_like_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    // YYYY-MM-DD หรือ YYYY/MM/DD (รวม datetime ที่ต่อท้าย)
    if bytes.len() < 10 {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| bytes[range].iter().all(u8::is_ascii_digit);
    digits(0..4)
        && matches!(bytes[4], b'-' | b'/')
        && digits(5..7)
        && matches!(bytes[7], b'-' | b'/')
        && digits(8..10)
}

fn looks_like_url(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("www.")
}

fn looks_like_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}
