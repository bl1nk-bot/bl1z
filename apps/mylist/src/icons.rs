//! ไอคอน Fluent UI System (MIT, © Microsoft) สำหรับแอป GPUI
//!
//! กฎการใช้งาน:
//! - ไอคอน **UI** (chrome / navigation / หัวตาราง) ใช้แบบ **Regular** (outline)
//! - ไอคอน **ในเนื้อหา** (ค่า/แถว/การ์ด) ใช้แบบ **Filled**
//! - **มาร์กของแอป** (โลโก้) ใช้แบบ **Regular**
//!
//! ไฟล์ SVG เก็บที่ `assets/fluent/{filled,regular}/` และเสิร์ฟผ่าน
//! [`crate::assets::AppAssets`] GPUI จะทาสี SVG ตามสีตัวอักษรของ element

use gpui::{svg, Svg};

/// ไอคอนเชิงความหมายที่ใช้ในแอป — เป็นชุดคำศัพท์ไอคอนที่กำหนดไว้ล่วงหน้า (มี SVG ครบ) จึงยังมีตัวที่ไม่ถูกเรียก
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "ชุดไอคอนที่กำหนดไว้ล่วงหน้าพร้อม SVG ครบ ยังไม่ถูกเรียกครบทุกตัว"
    )
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppIcon {
    NewDocument,
    OpenFolder,
    Document,
    Folder,
    Dashboard,
    Map,
    Theme,
    DarkMode,
    Settings,
    Agent,
    Help,
    Notifications,
    Delete,
    Copy,
    ExternalLink,
    Check,
    Close,
    ChevronRight,
    Menu,
    Globe,
    Calendar,
    Search,
    Book,
    User,
    /// ปักดาว / รายการโปรด
    Star,
    /// ชนิด property
    TextProperty,
    ListProperty,
    NumberProperty,
    FormulaProperty,
    MultiSelectProperty,
    LinkProperty,
    MailProperty,
}

/// รูปแบบภาพของ Fluent
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconStyle {
    /// แบบทึบ — ใช้กับไอคอน **ในเนื้อหา**
    Filled,
    /// แบบเส้น (outline) — ใช้กับไอคอน **UI** และมาร์กแอป
    Regular,
}

impl IconStyle {
    /// ชื่อโฟลเดอร์ใน `assets/fluent`
    pub const fn dir(self) -> &'static str {
        match self {
            IconStyle::Filled => "filled",
            IconStyle::Regular => "regular",
        }
    }
}

impl AppIcon {
    #[cfg(test)]
    pub const ALL: &'static [AppIcon] = &[
        AppIcon::NewDocument,
        AppIcon::OpenFolder,
        AppIcon::Document,
        AppIcon::Folder,
        AppIcon::Dashboard,
        AppIcon::Map,
        AppIcon::Theme,
        AppIcon::DarkMode,
        AppIcon::Settings,
        AppIcon::Agent,
        AppIcon::Help,
        AppIcon::Notifications,
        AppIcon::Delete,
        AppIcon::Copy,
        AppIcon::ExternalLink,
        AppIcon::Check,
        AppIcon::Close,
        AppIcon::ChevronRight,
        AppIcon::Menu,
        AppIcon::Globe,
        AppIcon::Calendar,
        AppIcon::Search,
        AppIcon::Book,
        AppIcon::User,
        AppIcon::Star,
        AppIcon::TextProperty,
        AppIcon::ListProperty,
        AppIcon::NumberProperty,
        AppIcon::FormulaProperty,
        AppIcon::MultiSelectProperty,
        AppIcon::LinkProperty,
        AppIcon::MailProperty,
    ];

    /// ชื่อไฟล์ Fluent พื้นฐาน (ไม่รวมขนาด/รูปแบบ)
    pub const fn fluent_name(self) -> &'static str {
        match self {
            AppIcon::NewDocument => "add",
            AppIcon::OpenFolder => "folder_open",
            AppIcon::Document => "document",
            AppIcon::Folder => "folder",
            AppIcon::Dashboard => "board",
            AppIcon::Map => "map",
            AppIcon::Theme => "paint_brush",
            AppIcon::DarkMode => "weather_moon",
            AppIcon::Settings => "settings",
            AppIcon::Agent => "bot",
            AppIcon::Help => "question_circle",
            AppIcon::Notifications => "alert",
            AppIcon::Delete => "delete",
            AppIcon::Copy => "copy",
            AppIcon::ExternalLink => "open",
            AppIcon::Check => "checkmark",
            AppIcon::Close => "dismiss",
            AppIcon::ChevronRight => "chevron_right",
            AppIcon::Menu => "navigation",
            AppIcon::Globe => "globe",
            AppIcon::Calendar => "calendar",
            AppIcon::Search => "search",
            AppIcon::Book => "book",
            AppIcon::User => "person",
            AppIcon::Star => "star",
            AppIcon::TextProperty => "text_description",
            AppIcon::ListProperty => "list",
            AppIcon::NumberProperty => "number_symbol",
            AppIcon::FormulaProperty => "math_formula",
            AppIcon::MultiSelectProperty => "tag_multiple",
            AppIcon::LinkProperty => "link",
            AppIcon::MailProperty => "mail",
        }
    }

    /// path ของ asset เช่น `filled/search.svg` หรือ `regular/book.svg`
    pub fn path(self, style: IconStyle) -> String {
        format!("{}/{}.svg", style.dir(), self.fluent_name())
    }

    /// สร้าง element SVG (ขนาด/สีตั้งโดยผู้เรียก)
    pub fn icon(self, style: IconStyle) -> Svg {
        svg().path(self.path(style))
    }
}

/// มาร์กของแอป — ใช้แบบ Regular (outline) เสมอ
pub const APP_ICON: AppIcon = AppIcon::Book;

/// ไอคอน UI (outline) — chrome, navigation, หัวตาราง
pub fn in_app(icon: AppIcon) -> Svg {
    icon.icon(IconStyle::Regular)
}

/// มาร์กแอป (Regular / outline)
pub fn app_mark() -> Svg {
    APP_ICON.icon(IconStyle::Regular)
}

#[cfg(test)]
mod tests {
    use super::{AppIcon, IconStyle};
    use crate::assets::AppAssets;
    use gpui::AssetSource;

    #[test]
    fn every_icon_asset_exists_in_both_variants() {
        for &icon in AppIcon::ALL {
            for style in [IconStyle::Filled, IconStyle::Regular] {
                let path = icon.path(style);
                let found = AppAssets.load(&path).expect("asset load").is_some();
                assert!(found, "missing icon asset: {path}");
            }
        }
    }
}
