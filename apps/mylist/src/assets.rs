//! asset source รวมของ GPUI
//!
//! เสิร์ฟสองชุดผ่าน [`AssetSource`] ตัวเดียว:
//! - glyph ที่ gpui-component ฝังมา (path `icons/*.svg`) สำหรับ widget ของมัน
//! - ไอคอน **Fluent UI System** ของเราที่ `filled/` และ `regular/`
//!   (MIT, © Microsoft) — ไอคอนในแอปใช้ `filled/`, มาร์กแอปใช้ `regular/`
#![allow(dead_code)]

use gpui::{AssetSource, Result, SharedString};
use rust_embed::RustEmbed;
use std::borrow::Cow;

#[derive(RustEmbed)]
#[folder = "assets/fluent"]
struct FluentAssets;

/// asset source ที่ส่งให้ `Application::with_assets`
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        // ลองชุด Fluent ที่ฝังไว้ก่อน แล้วค่อย fallback ไป glyph ของ gpui-component
        // ไม่ต้อง hardcode ชื่อโฟลเดอร์ เพิ่มกลุ่มไอคอนใหม่ได้เลย
        if let Some(file) = FluentAssets::get(path) {
            return Ok(Some(file.data));
        }
        gpui_component_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut out = gpui_component_assets::Assets.list(path)?;
        out.extend(
            FluentAssets::iter()
                .filter(|p| p.starts_with(path))
                .map(|p| SharedString::from(p.to_string())),
        );
        Ok(out)
    }
}
