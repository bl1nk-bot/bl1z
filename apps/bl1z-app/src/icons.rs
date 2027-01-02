//! ไอคอนของแอป (Fluent UI System — MIT, © Microsoft)
//!
//! # กติกา (สองชั้น: กฎเหล็ก กับ กฎที่แอปเลือกได้)
//!
//! **กฎเหล็ก (แก้ไม่ได้)**
//! - ใช้ **Fluent UI System Icons** เท่านั้น ไม่ผสมชุดอื่น
//! - **ไอคอนหลัก** ([`PRIMARY`]: มาร์กแอป + ทางเข้าหลัก) ใช้ **outline เสมอ**
//!   ห้าม filled ทุกกรณี แม้ settings สั่ง — บังคับใน [`AppIcon::style`] และมีเทสต์กันไว้
//!
//! **กฎที่แอปเลือกเองได้**
//! - ไอคอน UI อื่น ๆ ใช้ได้ทั้ง outline และ filled: ตามสถานะ (ปิด = outline,
//!   เลือก/เปิด/ติดดาว = filled) หรือตาม `settings.icons.style` ของผู้ใช้
//!   (`auto` / `outline` / `filled`)
//!
//! ไฟล์ SVG: `assets/fluent/{regular,filled}/<name>.svg` ขนาด 20px
//! (regular = น้ำหนักเส้น 1.5) เสิร์ฟผ่าน [`crate::assets::AppAssets`]
//!
//! เอโมจิ: **ไม่ใช้ใน UI** — จะมาพร้อม emoji picker (ยังไม่มีในแอป รอรอบถัดไป)
//! เอโมจิที่ผู้ใช้พิมพ์ในเนื้อหาใช้ฟอนต์เอโมจิของระบบ ไม่ใช่ SVG ของเรา

use crate::settings::IconStyleSetting;
use gpui::{svg, Svg};

/// ไอคอนเชิงความหมายที่ใช้ในแอป
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppIcon {
    NewDocument,
    OpenFolder,
    Document,
    Dashboard,
    Theme,
    Settings,
    Agent,
    ExternalLink,
    Calendar,
    Search,
    Book,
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
    /// แถบไฟล์ แถบเครื่องมือ และปุ่มที่ใช้ไอคอนแทนข้อความ
    Folder,
    ChevronRight,
    ChevronDown,
    CollapseAll,
    TableFile,
    CsvFile,
    Preview,
    Edit,
    Close,
    ArrowUp,
    ArrowLeft,
    ArrowDown,
    Replace,
    ReplaceAll,
    History,
}

/// ไอคอนหลักของแอป — **outline เท่านั้น ห้าม filled**
///
/// เพิ่ม/ลดรายการนี้ = เปลี่ยนกฎของผลิตภัณฑ์ (จบในที่เดียว)
pub const PRIMARY: &[AppIcon] = &[
    AppIcon::Book,
    AppIcon::NewDocument,
    AppIcon::OpenFolder,
    AppIcon::Search,
    AppIcon::Settings,
];

/// รูปแบบภาพของไอคอน Fluent
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconStyle {
    /// เส้น (ออกแบบที่น้ำหนัก 1.5 สำหรับ 20px)
    Outline,
    /// ทึบ
    Filled,
}

impl IconStyle {
    const fn dir(self) -> &'static str {
        match self {
            IconStyle::Outline => "regular",
            IconStyle::Filled => "filled",
        }
    }
}

/// สถานะของไอคอนบนจอ — ใช้ตัดสินแบบภาพเมื่อนโยบายเป็น `auto`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconState {
    /// ปกติ / ไม่ได้เลือก
    Idle,
    /// กำลังเลือก / เปิดอยู่ / ติดดาว
    Active,
}

impl AppIcon {
    /// ไอคอนทั้งหมด (เทสต์ใช้ตรวจว่ามีไฟล์ครบ)
    #[cfg(test)]
    pub const ALL: &'static [AppIcon] = &[
        AppIcon::NewDocument,
        AppIcon::OpenFolder,
        AppIcon::Document,
        AppIcon::Dashboard,
        AppIcon::Theme,
        AppIcon::Settings,
        AppIcon::Agent,
        AppIcon::ExternalLink,
        AppIcon::Calendar,
        AppIcon::Search,
        AppIcon::Book,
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
        AppIcon::Folder,
        AppIcon::ChevronRight,
        AppIcon::ChevronDown,
        AppIcon::CollapseAll,
        AppIcon::TableFile,
        AppIcon::CsvFile,
        AppIcon::Preview,
        AppIcon::Edit,
        AppIcon::Close,
        AppIcon::ArrowUp,
        AppIcon::ArrowLeft,
        AppIcon::ArrowDown,
        AppIcon::Replace,
        AppIcon::ReplaceAll,
        AppIcon::History,
    ];

    /// ชื่อไฟล์ Fluent (ขนาด 20)
    pub const fn fluent_name(self) -> &'static str {
        match self {
            AppIcon::NewDocument => "add",
            AppIcon::OpenFolder => "folder_open",
            AppIcon::Document => "document",
            AppIcon::Dashboard => "board",
            AppIcon::Theme => "paint_brush",
            AppIcon::Settings => "settings",
            AppIcon::Agent => "bot",
            AppIcon::ExternalLink => "open",
            AppIcon::Calendar => "calendar",
            AppIcon::Search => "search",
            AppIcon::Book => "book",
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
            AppIcon::Folder => "folder",
            AppIcon::ChevronRight => "chevron_right",
            AppIcon::ChevronDown => "chevron_down",
            AppIcon::CollapseAll => "arrow_collapse_all",
            AppIcon::TableFile => "document_table",
            AppIcon::CsvFile => "document_csv",
            AppIcon::Preview => "eye",
            AppIcon::Edit => "edit",
            AppIcon::Close => "dismiss",
            AppIcon::ArrowUp => "arrow_up",
            AppIcon::ArrowLeft => "arrow_left",
            AppIcon::ArrowDown => "arrow_down",
            AppIcon::Replace => "arrow_swap",
            AppIcon::ReplaceAll => "arrow_repeat_all",
            AppIcon::History => "history",
        }
    }

    /// ไอคอนนี้อยู่ในกลุ่ม "หลัก" หรือไม่ (ห้าม filled)
    pub fn is_primary(self) -> bool {
        PRIMARY.contains(&self)
    }

    /// แบบภาพที่ต้องใช้จริง — **จุดเดียวที่บังคับกฎเหล็ก**
    ///
    /// ไอคอนหลัก = outline เสมอ แม้ settings สั่ง `filled`
    pub fn style(self, state: IconState, policy: IconStyleSetting) -> IconStyle {
        if self.is_primary() {
            return IconStyle::Outline;
        }
        match policy {
            IconStyleSetting::Outline => IconStyle::Outline,
            IconStyleSetting::Filled => IconStyle::Filled,
            IconStyleSetting::Auto => match state {
                IconState::Active => IconStyle::Filled,
                IconState::Idle => IconStyle::Outline,
            },
        }
    }

    /// path ของ asset เช่น `regular/search.svg`
    pub fn path(self, style: IconStyle) -> String {
        format!("{}/{}.svg", style.dir(), self.fluent_name())
    }

    /// สร้าง element SVG ตามกฎ (ขนาด/สีตั้งโดยผู้เรียก)
    pub fn icon(self, state: IconState, policy: IconStyleSetting) -> Svg {
        svg().path(self.path(self.style(state, policy)))
    }
}

/// มาร์กของแอป — ไอคอนหลัก จึงเป็น outline เสมอ
pub const APP_ICON: AppIcon = AppIcon::Book;

/// ไอคอน UI — เรียกผ่านจุดนี้เพื่อไม่ให้กฎหลุด
pub fn in_app(icon: AppIcon, state: IconState, policy: IconStyleSetting) -> Svg {
    icon.icon(state, policy)
}

/// มาร์กแอป (outline — เป็นไอคอนหลัก)
pub fn app_mark() -> Svg {
    APP_ICON.icon(IconState::Idle, IconStyleSetting::Outline)
}

#[cfg(test)]
mod tests {
    use super::{AppIcon, IconState, IconStyle, IconStyleSetting, PRIMARY};
    use crate::assets::AppAssets;
    use gpui::AssetSource;

    const POLICIES: [IconStyleSetting; 3] = [
        IconStyleSetting::Auto,
        IconStyleSetting::Outline,
        IconStyleSetting::Filled,
    ];

    #[test]
    fn primary_icons_are_never_filled() {
        for &icon in PRIMARY {
            for policy in POLICIES {
                for state in [IconState::Idle, IconState::Active] {
                    assert_eq!(
                        icon.style(state, policy),
                        IconStyle::Outline,
                        "ไอคอนหลัก {icon:?} ถูกสั่งให้ filled (policy={policy:?}, state={state:?})"
                    );
                }
            }
        }
    }

    #[test]
    fn non_primary_follow_policy_and_state() {
        let icon = AppIcon::Star;
        assert_eq!(
            icon.style(IconState::Active, IconStyleSetting::Auto),
            IconStyle::Filled,
            "auto + active ต้องเป็น filled"
        );
        assert_eq!(
            icon.style(IconState::Idle, IconStyleSetting::Auto),
            IconStyle::Outline,
            "auto + idle ต้องเป็น outline"
        );
        assert_eq!(
            icon.style(IconState::Active, IconStyleSetting::Outline),
            IconStyle::Outline,
            "ผู้ใช้สั่ง outline ต้องได้ outline"
        );
        assert_eq!(
            icon.style(IconState::Idle, IconStyleSetting::Filled),
            IconStyle::Filled,
            "ผู้ใช้สั่ง filled ต้องได้ filled"
        );
    }

    #[test]
    fn every_icon_asset_exists_in_both_variants() {
        for &icon in AppIcon::ALL {
            for style in [IconStyle::Outline, IconStyle::Filled] {
                let path = icon.path(style);
                let found = AppAssets.load(&path).expect("asset load").is_some();
                assert!(found, "missing icon asset: {path}");
            }
        }
    }
}
