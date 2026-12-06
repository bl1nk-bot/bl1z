//! ธีมภาพ (GPUI) ของแอป mylist
//!
//! แอปเป็น UI ที่สร้างเองด้วย GPUI; A2UI เป็นส่วนเสริม สี/ระยะ/มุมโค้งทั้งหมด
//! เก็บไว้ที่นี่ และ [`apply`] จะตั้ง `Theme` ของ gpui-component ให้ widget
//! พื้นฐาน (Button, Input, Scrollbar, focus ring ฯลฯ) ตรงกับ palette ของเรา
//!
//! palette นี้เป็นแหล่งความจริงเดียวของแอป; surface ของ A2UI ควรอ้าง token
//! เหล่านี้แทนการก๊อปสีไปใช้เอง
#![allow(dead_code)]

use gpui::{Hsla, Rgba};
use gpui_component::{theme::ThemeMode, Theme};

// ---------------------------------------------------------------------------
// Palette — โทนCatppuccin-Mocha + accent สีเขียว
// ฟิลด์ของ `Rgba` เป็น pub f32 จึงเขียน const constructor ได้
// (rgb()/hsla() ของ gpui เป็น runtime fn)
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

/// พื้นหลังรวมของทั้งแอป
pub const CRUST: Rgba = rgb(0x11, 0x11, 0x1B);
/// โทนของ sidebar / top bar
pub const MANTLE: Rgba = rgb(0x18, 0x18, 0x25);
/// พื้นผิวเนื้อหาหลัก
pub const BASE: Rgba = rgb(0x1E, 0x1E, 0x2E);
/// พื้นผิวยกขึ้น — การ์ด, input, แถวที่เลือก
pub const SURFACE0: Rgba = rgb(0x31, 0x32, 0x44);
/// พื้นผิว hover
pub const SURFACE1: Rgba = rgb(0x45, 0x47, 0x5A);
/// เส้นคั่นบาง ๆ ระหว่าง panel
pub const LINE: Rgba = rgba(0xC6, 0xD0, 0xF5, 0.06);
/// เส้นขอบจางรอบการ์ด/input
pub const EDGE: Rgba = rgba(0xC6, 0xD0, 0xF5, 0.08);
/// ข้อความหลัก
pub const TEXT: Rgba = rgb(0xCD, 0xD6, 0xF4);
/// ข้อความรอง
pub const SUBTEXT0: Rgba = rgb(0xA6, 0xAD, 0xC8);
/// ข้อความระดับสาม — คำใบ้, caption
pub const SUBTEXT1: Rgba = rgb(0x93, 0x99, 0xB0);
/// สีแบรนด์ (เขียว) — ปุ่มหลัก + สถานะเลือก
pub const ACCENT: Rgba = rgb(0x3D, 0xD6, 0x8C);
/// accent สว่างขึ้นสำหรับ hover
pub const ACCENT_HI: Rgba = rgb(0x6B, 0xE9, 0xB0);
/// accent แบบโปร่ง — แถวที่เลือก, focus ring
pub const ACCENT_WASH: Rgba = rgba(0x3D, 0xD6, 0x8C, 0.16);
/// ฉากมืดด้านหลัง modal
pub const SCRIM: Rgba = rgba(0x00, 0x00, 0x00, 0.55);

// ---------------------------------------------------------------------------
// token ระยะ (px เป็น f32; เรียก px(theme::SPACE_MD) ที่จุดใช้งาน)
// ---------------------------------------------------------------------------

pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 12.0;

pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;

/// ตั้งธีมครั้งเดียวตอนบูต (หลัง `gpui_component::init`)
///
/// สลับเป็น dark mode และตั้ง `primary`/`accent` เป็นสีเขียวแบรนด์ เพื่อให้
/// widget ที่ไม่ได้ถูกจัดสไตล์เองยังตรงกับ chrome
pub fn apply(cx: &mut gpui::App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let accent: Hsla = ACCENT.into();
    let theme = Theme::global_mut(cx);
    theme.primary = accent;
    theme.accent = accent;
}
