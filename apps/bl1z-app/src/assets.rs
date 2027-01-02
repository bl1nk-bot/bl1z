//! asset source รวมของ GPUI
//!
//! เสิร์ฟสองชุดผ่าน [`AssetSource`] ตัวเดียว:
//! - glyph ที่ gpui-component ฝังมา (path `icons/*.svg`) สำหรับ widget ของมัน
//! - ไอคอน **Fluent UI System** ที่ `regular/` (MIT, © Microsoft) — outline 20px (เส้น 1.5) เท่านั้น
//!
//! กฎ: chrome ของแอป (สิ่งที่ไม่ให้ผู้ใช้เลือก/เปลี่ยน) ใช้ outline เท่านั้น

use gpui::{AssetSource, Result, SharedString};
use rust_embed::RustEmbed;
use std::borrow::Cow;

/// ไอคอน Fluent UI System (outline 20px = น้ำหนักเส้น 1.5)
#[derive(RustEmbed)]
#[folder = "assets/fluent"]
struct FluentAssets;

/// path ของไอคอนจากปลั๊กอิน: `pack/<ชุด>:<ชื่อ>`
pub const PACK_PREFIX: &str = "pack/";

/// โฟลเดอร์ชุดไอคอนของผู้ใช้
pub fn user_packs() -> std::path::PathBuf {
    bl1z_core::config::config_dir().join("icon-packs")
}

/// asset source ที่ส่งให้ `Application::with_assets`
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(id) = path.strip_prefix(PACK_PREFIX) {
            return Ok(plugin::icons::load(&user_packs(), id));
        }
        if let Some(file) = FluentAssets::get(path) {
            return Ok(Some(file.data));
        }
        gpui::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut out = gpui::assets::Assets.list(path)?;
        out.extend(
            FluentAssets::iter()
                .filter(|candidate| candidate.starts_with(path))
                .map(|candidate| SharedString::from(candidate.to_string())),
        );
        Ok(out)
    }
}
