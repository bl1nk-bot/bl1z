//! Table Structures

use crate::ir::inline::InlineElement;
use crate::ir::style::StyleRef;
use serde::{Deserialize, Serialize};

/// Table cell
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableCell {
    pub content: Vec<InlineElement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colspan: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rowspan: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<StyleRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<CellAlignment>,
}

/// Cell alignment
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellAlignment {
    Left,
    Center,
    Right,
}

/// Row type for header vs body
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableRowType {
    Header,
    Body,
}

/// แยกหัวตารางกับแถวข้อมูล โดยรับได้ทั้งสองสำเนียงที่ผู้ใช้ import เข้ามา
///
/// - GFM: หัวตารางอยู่ใน `header`
/// - HTML `<table>` / Lark / Obsidian: หัวตารางเป็นแถวแรกที่ `row_type == Header`
///
/// ตัวอ่านต้องใช้ฟังก์ชันนี้เสมอ ไม่งั้นตารางจากแอปอื่นจะ "หัวหาย" กลายเป็นแถวข้อมูล
pub fn split_header(
    rows: &[TableRow],
    header: &Option<Vec<TableCell>>,
) -> (Vec<TableCell>, Vec<TableRow>) {
    if let Some(cells) = header {
        return (cells.clone(), rows.to_vec());
    }
    match rows.first() {
        Some(first) if first.row_type == TableRowType::Header => {
            (first.cells.clone(), rows[1..].to_vec())
        }
        _ => (Vec::new(), rows.to_vec()),
    }
}

/// Table row (re-exported from blocks.rs for convenience)
pub use crate::ir::blocks::TableRow;

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(text: &str) -> TableCell {
        TableCell {
            content: vec![crate::ir::inline::InlineElement::TextRun {
                content: text.to_owned(),
                style: None,
            }],
            colspan: None,
            rowspan: None,
            style: None,
            align: None,
        }
    }

    fn row(kind: TableRowType, texts: &[&str]) -> TableRow {
        TableRow {
            cells: texts.iter().map(|text| cell(text)).collect(),
            row_type: kind,
            style: None,
        }
    }

    #[test]
    fn gfm_header_field_wins() {
        let rows = vec![row(TableRowType::Body, &["1", "2"])];
        let (header, body) = split_header(&rows, &Some(vec![cell("a"), cell("b")]));
        assert_eq!(header.len(), 2, "หัวต้องมาจาก header field");
        assert_eq!(body.len(), 1, "body ต้องไม่ถูกกินหัวเข้าไป");
    }

    #[test]
    fn header_row_from_html_is_lifted_out() {
        // HTML <table> / Lark: หัวตารางเป็นแถวแรกที่ row_type = Header และ header = None
        let rows = vec![
            row(TableRowType::Header, &["ชื่อ", "จำนวน"]),
            row(TableRowType::Body, &["หนึ่ง", "1"]),
        ];
        let (header, body) = split_header(&rows, &None);
        assert_eq!(header.len(), 2, "หัวต้องไม่หาย");
        assert_eq!(body.len(), 1, "แถวหัวต้องไม่ถูกนับเป็นข้อมูล");
        assert_eq!(body[0].cells.len(), 2);
    }

    #[test]
    fn table_without_header_keeps_all_rows() {
        let rows = vec![row(TableRowType::Body, &["x"])];
        let (header, body) = split_header(&rows, &None);
        assert!(header.is_empty());
        assert_eq!(body.len(), 1);
    }
}
