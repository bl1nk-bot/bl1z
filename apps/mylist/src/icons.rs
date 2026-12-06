//! Fluent UI System Icons (MIT, © Microsoft) for the native GPUI app.
//!
//! Two roles, matching the design rule:
//! - **In-app** chrome / navigation icons use the **Filled** variant.
//! - The **app mark** (the app's own logo) uses the **Regular** (outline) variant.
//!
//! SVG files are vendored under `assets/fluent/{filled,regular}/` and served by
//! [`crate::assets::AppAssets`]. GPUI tints an SVG with the element's text color
//! (`window.paint_svg(.., color)`), so callers set color/size via `.text_color`
//! and `.size`.
#![allow(dead_code)]

use gpui::{svg, Svg};

/// Semantic icons used by the app chrome.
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
}

/// Fluent artwork variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconStyle {
    /// Solid glyph — used inside the app.
    Filled,
    /// Outline glyph — used for the app mark.
    Regular,
}

impl IconStyle {
    /// Folder name inside `assets/fluent`.
    pub const fn dir(self) -> &'static str {
        match self {
            IconStyle::Filled => "filled",
            IconStyle::Regular => "regular",
        }
    }
}

impl AppIcon {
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
    ];

    /// Base Fluent glyph name (filename without size/style suffix).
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
        }
    }

    /// Asset path, e.g. `filled/search.svg` or `regular/book.svg`.
    pub fn path(self, style: IconStyle) -> String {
        format!("{}/{}.svg", style.dir(), self.fluent_name())
    }

    /// Build the SVG element (size + color set by the caller).
    pub fn icon(self, style: IconStyle) -> Svg {
        svg().path(self.path(style))
    }
}

/// The application's own mark — always the Regular (outline) Fluent variant.
pub const APP_ICON: AppIcon = AppIcon::Book;

/// In-app icon (Filled).
pub fn in_app(icon: AppIcon) -> Svg {
    icon.icon(IconStyle::Filled)
}

/// App mark (Regular / outline).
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
