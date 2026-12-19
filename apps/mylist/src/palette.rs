//! สีทุกสีที่แอปวาดเอง อ่านจากธีมที่นี่ที่เดียว ทุกวิวใช้ตัวนี้ร่วมกัน
//!
//! ชื่อฟิลด์บอกบทบาท ส่วนคีย์ธีมและจุดที่ใช้บนจอดูที่ `COLOR_MAP` ใน `themes/adapter.rs`

use gpui::component::ActiveTheme;
use gpui::{App, Background, Hsla};

/// สีจากธีมปัจจุบัน (Copy เข้า closure ของ list ได้)
#[derive(Clone, Copy)]
pub struct Palette {
    /// `background`
    pub background: Hsla,
    /// `foreground`
    pub text: Hsla,
    /// `muted.foreground`
    pub muted: Hsla,
    /// `primary.background`
    pub accent: Hsla,
    /// `border`
    pub border: Hsla,
    /// `popover.background`
    pub popover: Hsla,
    /// `popover.foreground`
    pub popover_text: Hsla,
    /// `secondary.background`
    pub surface: Hsla,
    /// `sidebar.background`
    pub sidebar: Hsla,
    /// `sidebar.foreground`
    pub sidebar_text: Hsla,
    /// `selection.background`
    pub selection: Hsla,
    /// `danger.background`
    pub danger: Hsla,
    /// `table.background`
    pub table_row: Background,
    /// `table.head.background`
    pub table_head: Background,
    /// `table.head.foreground`
    pub table_head_text: Hsla,
    /// `table.hover.background`
    pub table_hover: Hsla,
    /// `table.row.border`
    pub table_line: Hsla,
}

impl Palette {
    /// อ่านสีจากธีมที่ใช้อยู่
    pub fn from(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            background: theme.background,
            text: theme.foreground,
            muted: theme.muted_foreground,
            accent: theme.primary,
            border: theme.border,
            popover: theme.popover,
            popover_text: theme.popover_foreground,
            surface: theme.secondary,
            sidebar: theme.sidebar,
            sidebar_text: theme.sidebar_foreground,
            selection: theme.selection,
            danger: theme.danger,
            table_row: theme.tokens.table.background,
            table_head: theme.tokens.table_head.background,
            table_head_text: theme.table_head_foreground,
            table_hover: theme.table_hover,
            table_line: theme.table_row_border,
        }
    }
}

#[cfg(test)]
mod tests {
    // โค้ดวาดหน้าจอของแอปต้องไม่มีสี hardcode: ทุกสีมาจาก Palette (ซึ่งอ่านจากธีม)
    #[test]
    fn drawing_code_has_no_hardcoded_colors() {
        let sources = [
            ("editor.rs", include_str!("editor.rs")),
            ("table.rs", include_str!("table.rs")),
            ("views.rs", include_str!("views.rs")),
            ("icons.rs", include_str!("icons.rs")),
        ];
        for (file, source) in sources {
            for (number, line) in source.lines().enumerate() {
                let code = line.split("//").next().unwrap_or_default();
                for pattern in [
                    "rgb(",
                    "rgba(",
                    "hsla(",
                    "gpui::red",
                    "gpui::white",
                    "gpui::black",
                ] {
                    assert!(!code.contains(pattern), "{file}:{}: {line}", number + 1);
                }
            }
        }
    }
}
