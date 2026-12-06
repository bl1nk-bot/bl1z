//! เอนจิน autocomplete ที่ไม่ผูก UI
//!
//! แปลง `(buffer, cursor_char_index)` เป็น candidate จากตาราง symbol
//! (ชื่อฟังก์ชัน + ชื่อตัวแปรใน context) แนวคิด prefix/trigger มาจาก text
//! expander อย่าง espanso (`espanso-match`) แต่เขียนใหม่เองทั้งหมด — ไม่คัดลอก
//! โค้ด espanso (GPL-3.0) เข้า workspace ที่เป็น MIT/Apache-2.0 นี้
//!
//! ไม่มี dependency ด้าน UI: แอปเป็นเจ้าของ popup/การกดปุ่ม ส่วน core เป็นเจ้าของ
//! การจับคู่ prefix→candidate จึงยูนิตเทสต์ได้โดยไม่ต้องมี GPUI

use std::collections::BTreeMap;

/// ชนิดของ symbol
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    /// ฟังก์ชัน เช่น `sum(array)`
    Function,
    /// ค่าที่ผูกไว้ เช่นตัวแปร `score`
    Variable,
    /// คำสงวน เช่น `true`, `false`, `null`
    Keyword,
    /// ตัวดำเนินการ เช่น `==`, `=>`, `+`
    Operator,
}

/// symbol ที่เอนจินใช้เติมให้
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// ชื่อที่พิมพ์ เช่น `sum`
    pub name: String,
    /// เป็นฟังก์ชันหรือตัวแปร
    pub kind: SymbolKind,
    /// ลายเซ็นไว้แสดงผล เช่น `sum(array)`
    pub signature: Option<String>,
}

impl Symbol {
    /// สร้าง symbol ชนิดฟังก์ชัน พร้อมลายเซ็น
    pub fn function(name: impl Into<String>, signature: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: SymbolKind::Function,
            signature: Some(signature.into()),
        }
    }

    /// สร้าง symbol ชนิดตัวแปร
    pub fn variable(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: SymbolKind::Variable,
            signature: None,
        }
    }

    /// สร้าง symbol ชนิดคำสงวน
    pub fn keyword(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: SymbolKind::Keyword,
            signature: None,
        }
    }

    /// สร้าง symbol ชนิดตัวดำเนินการ
    pub fn operator(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: SymbolKind::Operator,
            signature: None,
        }
    }
}

impl SymbolKind {
    /// marker สั้น ๆ สำหรับแสดงใน popup
    pub fn marker(self) -> &'static str {
        match self {
            SymbolKind::Function => "fn",
            SymbolKind::Variable => "var",
            SymbolKind::Keyword => "kw",
            SymbolKind::Operator => "op",
        }
    }
}

/// เอนจินเติมคำแบบ prefix บนตาราง symbol คงที่
#[derive(Debug, Clone, Default)]
pub struct CompletionEngine {
    symbols: Vec<Symbol>,
}

impl CompletionEngine {
    /// สร้างเอนจินจาก `symbols`
    pub fn new(symbols: Vec<Symbol>) -> Self {
        Self { symbols }
    }

    /// สร้างจาก iterator ของ symbol
    pub fn from_symbols(symbols: impl IntoIterator<Item = Symbol>) -> Self {
        Self {
            symbols: symbols.into_iter().collect(),
        }
    }

    /// candidate ของ identifier ที่อยู่ซ้ายของ `cursor`
    ///
    /// `cursor` เป็น **character index** (ตรงกับ selection ของ editor) ไม่ใช่
    /// byte offset จึงรองรับข้อความหลายไบต์อย่างไทย คืนค่าเป็น borrow จากตาราง
    /// (เรียงตามตัวอักษร, ไม่ซ้ำ); ว่างเมื่อไม่มี prefix ที่ cursor
    pub fn candidates(&self, buffer: &str, cursor: usize) -> Vec<&Symbol> {
        let Some(prefix) = token_prefix(buffer, cursor) else {
            return Vec::new();
        };

        let mut out: Vec<&Symbol> = self
            .symbols
            .iter()
            .filter(|symbol| symbol.name.starts_with(prefix))
            // ตัว operator ที่พิมพ์ครบแล้วไม่ต้องเด้ง popup ซ้ำ
            .filter(|symbol| {
                !(matches!(symbol.kind, SymbolKind::Operator) && symbol.name == prefix)
            })
            .collect();

        out.sort_by(|a, b| {
            a.name
                .cmp(&b.name)
                .then_with(|| kind_rank(a.kind).cmp(&kind_rank(b.kind)))
        });
        out.dedup_by(|a, b| a.name == b.name);
        out
    }
}

/// prefix ของ identifier/operator ที่ลงท้ายที่ `cursor` (character index)
/// เป็น slice ของ `buffer` (ข้อความ)
///
/// identifier ยึดตาม lexer ของสูตร: ขึ้นต้นด้วย alphabetic หรือ `_` แล้วตามด้วย
/// Unicode alphanumeric หรือ `_` (`ราคา` เติมได้) ส่วน operator ใช้
/// `is_operator_char` หลังเครื่องหมาย; ตัวนำหน้าเป็นตัวเลขจึงไม่ใช่ identifier
/// คืน `None` เมื่อไม่มี prefix ไม่มีการ allocate: แปลง cursor เป็น byte
/// boundary แล้วสแกนถอยหลังบน `&str` เดิม
pub fn token_prefix(buffer: &str, cursor: usize) -> Option<&str> {
    let byte = buffer
        .char_indices()
        .nth(cursor)
        .map(|(i, _)| i)
        .unwrap_or(buffer.len());
    let head = &buffer[..byte];

    let last = head.chars().last()?;
    let identifier = is_identifier_char(last);
    let scan: fn(char) -> bool = if identifier {
        is_identifier_char
    } else if is_operator_char(last) {
        is_operator_char
    } else {
        return None;
    };

    let start = head
        .char_indices()
        .rev()
        .take_while(|(_, c)| scan(*c))
        .last()
        .map(|(i, _)| i)
        .unwrap_or(byte);

    if start == byte {
        return None;
    }
    // identifier ต้องขึ้นต้นด้วย alphabetic หรือ _ (ไม่ใช่ตัวเลข)
    if identifier
        && !buffer[start..byte]
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
    {
        return None;
    }
    Some(&buffer[start..byte])
}

/// นำ `completion` ไปแทน prefix ที่ลงท้าย `cursor` (char index)
///
/// ใช้ร่วมกับ [`token_prefix`]; คืน (ข้อความใหม่, cursor ใหม่เป็น char index)
/// ถ้าไม่มี prefix จะแทรกที่ cursor ตรง ๆ
pub fn apply_completion(buffer: &str, cursor: usize, completion: &str) -> (String, usize) {
    let cursor = cursor.min(buffer.chars().count());
    let prefix_len = token_prefix(buffer, cursor)
        .map(|prefix| prefix.chars().count())
        .unwrap_or(0);
    let start = cursor - prefix_len;

    let start_byte = buffer
        .char_indices()
        .nth(start)
        .map(|(i, _)| i)
        .unwrap_or(buffer.len());
    let cursor_byte = buffer
        .char_indices()
        .nth(cursor)
        .map(|(i, _)| i)
        .unwrap_or(buffer.len());

    let mut out = String::with_capacity(buffer.len() + completion.len());
    out.push_str(&buffer[..start_byte]);
    out.push_str(completion);
    out.push_str(&buffer[cursor_byte..]);

    (out, start + completion.chars().count())
}

/// คำ (identifier) ที่ขึ้นต้นด้วย prefix ที่ `cursor` จาก buffer เอง
///
/// เรียงตามความถี่มาก→น้อย แล้วชื่อ; ตัดคำที่เท่ากับ prefix ปัจจุบันออก
pub fn word_candidates(buffer: &str, cursor: usize, limit: usize) -> Vec<Symbol> {
    let Some(prefix) = token_prefix(buffer, cursor) else {
        return Vec::new();
    };
    if prefix.is_empty() {
        return Vec::new();
    }

    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for word in buffer.split(|c: char| !is_identifier_char(c)) {
        if word.is_empty() || word == prefix {
            continue;
        }
        if word.starts_with(prefix) {
            *counts.entry(word).or_default() += 1;
        }
    }

    let mut ranked: Vec<(&str, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    ranked.truncate(limit);
    ranked
        .into_iter()
        .map(|(word, _)| Symbol::variable(word.to_string()))
        .collect()
}

/// เลื่อน index แบบ wrap-around ในลิสต์ยาว `len` (len = 0 → 0)
pub fn cycle_index(current: usize, len: usize, delta: i32) -> usize {
    if len == 0 {
        return 0;
    }
    let len = len as i64;
    let mut next = (current as i64 + delta as i64) % len;
    if next < 0 {
        next += len;
    }
    next as usize
}

fn is_identifier_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_operator_char(c: char) -> bool {
    matches!(
        c,
        '+' | '-' | '*' | '/' | '%' | '=' | '<' | '>' | '!' | '&' | '|'
    )
}

fn kind_rank(kind: SymbolKind) -> u8 {
    match kind {
        SymbolKind::Keyword => 0,
        SymbolKind::Operator => 1,
        SymbolKind::Function => 2,
        SymbolKind::Variable => 3,
    }
}
