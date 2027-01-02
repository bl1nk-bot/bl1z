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
    /// `primary.foreground`
    pub on_accent: Hsla,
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
    /// `base.*` สีพื้นฐานของธีม (สี callout ในหน้า preview)
    pub base: BaseColors,
}

/// สีพื้นฐานของธีม (`base.*`) ที่ callout ในหน้า preview ใช้
#[derive(Clone, Copy)]
pub struct BaseColors {
    /// `base.red`
    pub red: Hsla,
    /// `base.red.light`
    pub red_light: Hsla,
    /// `base.yellow`
    pub yellow: Hsla,
    /// `base.green`
    pub green: Hsla,
    /// `base.blue`
    pub blue: Hsla,
    /// `base.magenta`
    pub magenta: Hsla,
    /// `base.magenta.light`
    pub magenta_light: Hsla,
}

impl BaseColors {
    /// สีของ callout จากชื่อสีใน IR (`yellow_bg`, `red_bg`, `blue_bg`, …)
    ///
    /// ธีมไม่มีสีส้มและชมพู จึงใช้สีสว่างของแดงและม่วงแดงแทน
    ///
    /// # Arguments
    ///
    /// * `name` - ชื่อสีจาก IR ตรงตัว จะมี `_bg` ต่อท้ายหรือไม่ก็ได้ ไม่สนตัวพิมพ์
    ///
    /// # Returns
    ///
    /// สีพื้นฐานของธีมที่จับคู่ไว้ หรือ `None` สำหรับ default/gray/ชื่อที่ไม่รู้จัก
    /// (ผู้เรียกใช้สีการ์ดปกติ)
    ///
    /// # Examples
    ///
    /// ```ignore
    /// // bl1z เป็น binary crate จึงรัน doc-test ไม่ได้ ตัวอย่างนี้ตรงกับเทสต์ในไฟล์นี้
    /// let base = Palette::from(cx).base;
    /// assert_eq!(base.callout("yellow_bg"), Some(base.yellow));
    /// assert_eq!(base.callout("gray_bg"), None);
    /// ```
    pub fn callout(&self, name: &str) -> Option<Hsla> {
        let name = name.to_ascii_lowercase();
        match name.strip_suffix("_bg").unwrap_or(&name) {
            "red" => Some(self.red),
            "orange" => Some(self.red_light),
            "yellow" => Some(self.yellow),
            "green" => Some(self.green),
            "blue" => Some(self.blue),
            "purple" | "violet" => Some(self.magenta),
            "pink" => Some(self.magenta_light),
            _ => None,
        }
    }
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
            on_accent: theme.primary_foreground,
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
            base: BaseColors {
                red: theme.red,
                red_light: theme.red_light,
                yellow: theme.yellow,
                green: theme.green,
                blue: theme.blue,
                magenta: theme.magenta,
                magenta_light: theme.magenta_light,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BaseColors;
    use gpui::hsla;

    // ชื่อสี callout จาก IR ได้สีพื้นฐานของธีมตามคู่ที่กำหนด (_bg และตัวพิมพ์ไม่มีผล)
    // default/gray/ชื่อที่ไม่รู้จัก = None (ใช้สีการ์ดปกติ)
    #[test]
    fn callout_names_map_to_theme_base_colors() {
        let base = BaseColors {
            red: hsla(0.01, 0.5, 0.5, 1.),
            red_light: hsla(0.02, 0.5, 0.5, 1.),
            yellow: hsla(0.03, 0.5, 0.5, 1.),
            green: hsla(0.04, 0.5, 0.5, 1.),
            blue: hsla(0.05, 0.5, 0.5, 1.),
            magenta: hsla(0.06, 0.5, 0.5, 1.),
            magenta_light: hsla(0.07, 0.5, 0.5, 1.),
        };
        for (name, expected) in [
            ("red", Some(base.red)),
            ("red_bg", Some(base.red)),
            ("orange_bg", Some(base.red_light)),
            ("Yellow_BG", Some(base.yellow)),
            ("green", Some(base.green)),
            ("blue_bg", Some(base.blue)),
            ("purple_bg", Some(base.magenta)),
            ("violet", Some(base.magenta)),
            ("pink_bg", Some(base.magenta_light)),
            ("default", None),
            ("gray_bg", None),
            ("teal", None),
            // ชื่อที่แค่มีคำสีอยู่ข้างใน ไม่ใช่ชื่อสี
            ("redacted", None),
            ("not-red", None),
            ("blue_background", None),
        ] {
            assert_eq!(base.callout(name), expected, "{name}");
        }
    }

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
