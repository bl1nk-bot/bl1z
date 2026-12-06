//! Semantic icon set for the native GPUI app.
//!
//! Glyphs come from the `gpui-component-assets` bundle (`icons/*.svg`) and are
//! addressed through `gpui_component::IconName`. View code asks for an
//! [`AppIcon`] (semantic) instead of hard-coding a raw [`IconName`], so the
//! glyph/vendor can change in one place.
//!
//! Render one in a GPUI tree with either:
//! - `IconName::from(AppIcon::Search.icon_name())` via gpui-component's `Icon`, or
//! - `AppIcon::Search.icon_name()` directly as an element where a widget accepts
//!   `IconName` (it implements `IconNamed`).
#![allow(dead_code)]

use gpui_component::IconName;

/// Semantic icons used by the app chrome / navigation.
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

impl AppIcon {
    /// Every semantic icon, for tests / gallery / exhaustive checks.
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

    /// Map a semantic icon to the bundled `gpui-component` glyph.
    pub const fn icon_name(self) -> IconName {
        match self {
            AppIcon::NewDocument => IconName::File,
            AppIcon::OpenFolder => IconName::FolderOpen,
            AppIcon::Document => IconName::File,
            AppIcon::Folder => IconName::Folder,
            AppIcon::Dashboard => IconName::LayoutDashboard,
            AppIcon::Map => IconName::Map,
            AppIcon::Theme => IconName::Palette,
            AppIcon::DarkMode => IconName::Moon,
            AppIcon::Settings => IconName::Inspector,
            AppIcon::Agent => IconName::Bot,
            AppIcon::Help => IconName::Info,
            AppIcon::Notifications => IconName::Bell,
            AppIcon::Delete => IconName::Delete,
            AppIcon::Copy => IconName::Copy,
            AppIcon::ExternalLink => IconName::ExternalLink,
            AppIcon::Check => IconName::Check,
            AppIcon::Close => IconName::Close,
            AppIcon::ChevronRight => IconName::ChevronRight,
            AppIcon::Menu => IconName::Menu,
            AppIcon::Globe => IconName::Globe,
            AppIcon::Calendar => IconName::Calendar,
            AppIcon::Search => IconName::Search,
            AppIcon::Book => IconName::BookOpen,
            AppIcon::User => IconName::CircleUser,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AppIcon;

    #[test]
    fn every_icon_maps_without_panicking() {
        for icon in AppIcon::ALL {
            let _ = icon.icon_name();
        }
    }
}
