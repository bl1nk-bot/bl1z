//! โหลดธีมทั้งหมดที่ฝังมากับแอป (21 ชุดจาก GPUI Kit, Apache-2.0)
//!
//! ธีมถูก materialize ลง `<config>/mylist/themes/` แล้ว `ThemeRegistry::watch_dir`
//! จะโหลด/รีโหลดให้อัตโนมัติ (ผู้ใช้เพิ่มธีมเองได้) จากนั้นเลือกธีมตาม
//! `settings.theme` ด้วย `Theme::apply_config`

use crate::settings::Settings;
use gpui::App;
use gpui_component::theme::{ThemeMode, ThemeRegistry};
use gpui_component::Theme;
use rust_embed::RustEmbed;
use std::path::PathBuf;

#[derive(RustEmbed)]
#[folder = "themes/"]
struct ThemeAssets;

pub fn init(cx: &mut App, settings: &Settings) {
    let dir = themes_dir();
    materialize(&dir);

    let name = settings.theme.clone();
    let dark = settings.is_dark();

    let _ = ThemeRegistry::watch_dir(dir, cx, move |cx| {
        apply(cx, &name, dark);
    });
}

pub fn themes_dir() -> PathBuf {
    Settings::config_dir().join("themes")
}

fn materialize(dir: &PathBuf) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    for file in ThemeAssets::iter() {
        let path = dir.join(file.as_ref());
        let Some(asset) = ThemeAssets::get(file.as_ref()) else {
            continue;
        };
        let bytes = asset.data.to_vec();
        let changed = std::fs::read(&path).map(|old| old != bytes).unwrap_or(true);
        if changed {
            let _ = std::fs::write(&path, bytes);
        }
    }
}

fn apply(cx: &mut App, name: &str, dark: bool) {
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };

    let config = {
        let registry = ThemeRegistry::global(cx);
        registry
            .themes()
            .get(name)
            .cloned()
            .or_else(|| {
                registry
                    .themes()
                    .values()
                    .find(|t| t.name.to_string().eq_ignore_ascii_case(name))
                    .cloned()
            })
            .unwrap_or_else(|| {
                if dark {
                    registry.default_dark_theme().clone()
                } else {
                    registry.default_light_theme().clone()
                }
            })
    };

    if !cx.has_global::<Theme>() {
        Theme::change(mode, None, cx);
    }
    {
        let theme = Theme::global_mut(cx);
        if dark {
            theme.dark_theme = config.clone();
        } else {
            theme.light_theme = config.clone();
        }
    }
    Theme::change(mode, None, cx);
}
