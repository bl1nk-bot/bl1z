//! token ระยะ/มุมโค้ง/ขนาดตัวอักษรของ chrome
//!
//! สีทั้งหมดมาจาก `Theme` ที่โหลดจาก JSON (settings.theme) ไม่มี palette
//! hardcode ในแอปแล้ว — ที่นี่เก็บ spacing/radius และ typography tokens
#![allow(dead_code)]

/// ตัวอักษร UI (chrome/label) — ไม่ใช่เนื้อหา
pub const FONT_UI: f32 = 12.0;
/// ตัวอักษรเนื้อหา (ค่าในตาราง/เนื้อหาเอกสาร)
pub const FONT_CONTENT: f32 = 10.0;

/// ขนาดไอคอนตามขนาดตัวอักษรที่ผู้ใช้ตั้งไว้ (ไม่ฝังค่าตายตัว)
///
/// ไอคอน Fluent 20px ออกแบบมาที่น้ำหนักเส้น 1.5 — ขยาย/ย่อตามตัวอักษร
/// เพื่อให้ยัง "พอดีตา" เมื่อผู้ใช้เปลี่ยนขนาดฟอนต์ใน settings
pub fn icon_px(font_px: f32) -> f32 {
    (font_px * 1.25).round().clamp(14.0, 30.0)
}

pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 12.0;

pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;

/// ความสูงสูงสุดของแผงข้าง (ดาว, เอเจนต์) เกินจากนี้เลื่อนดูในแผง ไม่ดันตัวแก้ไขตกจอ
pub const SIDE_PANEL_MAX_HEIGHT: f32 = 240.0;
