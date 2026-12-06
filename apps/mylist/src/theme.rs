//! Native GPUI visual theme for the mylist app.
//!
//! The app is a **hand-built GPUI UI**; A2UI surfaces are supplementary. All
//! chrome (colors, spacing, radii) is owned here, and [`apply`] retints the
//! global gpui-component `Theme` so native widgets (Button, Input, Scrollbar,
//! focus rings, …) agree with the bespoke palette.
//!
//! The palette is the single source of truth for the app; A2UI surfaces should
//! reference these tokens rather than carry their own copy.
#![allow(dead_code)]

use gpui::{Hsla, Rgba};
use gpui_component::{theme::ThemeMode, Theme};

// ---------------------------------------------------------------------------
// Palette — Catppuccin-Mocha-style neutrals with a green accent.
// `Rgba` fields are pub f32, so a const constructor works (gpui's rgb()/hsla()
// are runtime fns).
// ---------------------------------------------------------------------------

const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: 1.0,
    }
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Rgba {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

/// Whole-app background behind every panel.
pub const CRUST: Rgba = rgb(0x11, 0x11, 0x1B);
/// Sidebar / top-bar tint.
pub const MANTLE: Rgba = rgb(0x18, 0x18, 0x25);
/// Main content surface.
pub const BASE: Rgba = rgb(0x1E, 0x1E, 0x2E);
/// Elevated surface — cards, inputs, selected rows.
pub const SURFACE0: Rgba = rgb(0x31, 0x32, 0x44);
/// Hover surface.
pub const SURFACE1: Rgba = rgb(0x45, 0x47, 0x5A);
/// 1px hairline between panels.
pub const LINE: Rgba = rgba(0xC6, 0xD0, 0xF5, 0.06);
/// Faint border around cards / inputs.
pub const EDGE: Rgba = rgba(0xC6, 0xD0, 0xF5, 0.08);
/// Primary text.
pub const TEXT: Rgba = rgb(0xCD, 0xD6, 0xF4);
/// Secondary text.
pub const SUBTEXT0: Rgba = rgb(0xA6, 0xAD, 0xC8);
/// Tertiary text — hints, captions.
pub const SUBTEXT1: Rgba = rgb(0x93, 0x99, 0xB0);
/// Brand accent (green) — primary buttons + selection.
pub const ACCENT: Rgba = rgb(0x3D, 0xD6, 0x8C);
/// Brighter accent for hover.
pub const ACCENT_HI: Rgba = rgb(0x6B, 0xE9, 0xB0);
/// Translucent accent — selected-row washes, focus rings.
pub const ACCENT_WASH: Rgba = rgba(0x3D, 0xD6, 0x8C, 0.16);
/// Dimmed scrim behind a modal overlay.
pub const SCRIM: Rgba = rgba(0x00, 0x00, 0x00, 0.55);

// ---------------------------------------------------------------------------
// Layout tokens (px as f32; call `px(theme::SPACE_MD)` at the call site).
// ---------------------------------------------------------------------------

pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 12.0;

pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;

/// Apply the app theme once at boot, after `gpui_component::init`.
///
/// Flips gpui-component to dark mode and sets `primary`/`accent` to the brand
/// green so native widgets not restyled explicitly still match the chrome.
pub fn apply(cx: &mut gpui::App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let accent: Hsla = ACCENT.into();
    let theme = Theme::global_mut(cx);
    theme.primary = accent;
    theme.accent = accent;
}
