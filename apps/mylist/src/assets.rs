//! Combined GPUI asset source.
//!
//! Serves two bundles through one [`AssetSource`]:
//! - `gpui-component`'s bundled glyphs (paths like `icons/*.svg`) for its widgets.
//! - Our curated **Fluent UI System Icons** under `filled/` and `regular/`
//!   (MIT, © Microsoft). In-app icons use `filled/`; the app mark uses
//!   `regular/` (outline).
#![allow(dead_code)]

use gpui::{AssetSource, Result, SharedString};
use rust_embed::RustEmbed;
use std::borrow::Cow;

#[derive(RustEmbed)]
#[folder = "assets/fluent"]
struct FluentAssets;

/// Asset source passed to `Application::with_assets`.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path.starts_with("filled/") || path.starts_with("regular/") {
            return Ok(FluentAssets::get(path).map(|file| file.data));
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
