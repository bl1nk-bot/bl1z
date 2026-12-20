//! ไอคอนของแอป (Fluent UI System — MIT, © Microsoft)
//!
//! กฎของ chrome (สิ่งที่ผู้ใช้ไม่ได้เลือก/เปลี่ยนเอง — navigation, ปุ่ม, หัวตาราง, มาร์กแอป):
//! - ใช้ **Regular (outline) ขนาด 20px = น้ำหนักเส้น 1.5** เท่านั้น ไม่มี filled
//! - ขนาดบนจอผูกกับขนาดตัวอักษรของผู้ใช้ ไม่ใช่ค่าตายตัว (`metrics::icon_px`)
//!
//! เอโมจิ: **ไม่ใช้ใน UI** — เอโมจิจะมาพร้อม emoji picker (ยังไม่มีในแอป รอรอบถัดไป)
//! เอโมจิที่ผู้ใช้พิมพ์ในเนื้อหาใช้ฟอนต์เอโมจิของระบบ ไม่ใช่ SVG ของเรา
#![allow(dead_code)]

use gpui::{svg, Svg};

/// ไอคอนเชิงความหมายที่ใช้ในแอป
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
    /// กล่องเลือกงาน — เลือกแล้ว / ยังไม่เลือก
    CheckboxChecked,
    CheckboxUnchecked,
    /// ตัวแทนสื่อในเนื้อหา
    Image,
    Attach,
    Video,
}

impl AppIcon {
    /// ไอคอนทั้งหมด (ใช้ในเทสต์ว่ามีไฟล์ครบ)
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
        AppIcon::CheckboxChecked,
        AppIcon::CheckboxUnchecked,
        AppIcon::Image,
        AppIcon::Attach,
        AppIcon::Video,
    ];

    /// ชื่อไฟล์ Fluent (ขนาด 20 / outline)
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
            AppIcon::CheckboxChecked => "checkbox_checked",
            AppIcon::CheckboxUnchecked => "checkbox_unchecked",
            AppIcon::Image => "image",
            AppIcon::Attach => "attach",
            AppIcon::Video => "video",
        }
    }

    /// path ของ asset เช่น `regular/search.svg`
    pub fn path(self) -> String {
        format!("regular/{}.svg", self.fluent_name())
    }

    /// สร้าง element SVG (ขนาด/สีตั้งโดยผู้เรียก)
    pub fn icon(self) -> Svg {
        svg().path(self.path())
    }
}

/// มาร์กของแอป
pub const APP_ICON: AppIcon = AppIcon::Book;

/// ไอคอน UI (outline) — chrome, navigation, หัวตาราง, มาร์กแอป
pub fn in_app(icon: AppIcon) -> Svg {
    icon.icon()
}

/// มาร์กแอป (outline)
pub fn app_mark() -> Svg {
    APP_ICON.icon()
}

#[cfg(test)]
mod tests {
    use super::AppIcon;
    use crate::assets::AppAssets;
    use gpui::AssetSource;

    #[test]
    fn every_icon_asset_exists_in_outline() {
        for &icon in AppIcon::ALL {
            let path = icon.path();
            assert!(path.starts_with("regular/"), "chrome ต้องใช้ outline: {path}");
            let found = AppAssets.load(&path).expect("asset load").is_some();
            assert!(found, "missing icon asset: {path}");
        }
    }
}
