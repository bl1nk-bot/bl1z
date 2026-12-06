//! โหลดธีมทั้งหมดที่ฝังมากับแอป (21 ชุดจาก GPUI Kit, Apache-2.0)
//!
//! ธีมถูก materialize ลง `<config>/mylist/themes/` เพื่อให้ `ThemeRegistry`
//! ดูไฟล์ได้ (ผู้ใช้เพิ่มธีมเองได้) แต่การเลือกธีมทำจาก JSON ที่ฝังมาโดยตรง
//! จึงไม่ต้องรอ watcher — `names()` ใช้ทำ theme picker

use crate::settings::Settings;
use gpui::App;
use gpui::component::theme::{ThemeMode, ThemeRegistry};
use gpui::component::{Theme, ThemeConfig, ThemeSet};
use rust_embed::RustEmbed;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(RustEmbed)]
#[folder = "themes/"]
struct ThemeAssets;

pub fn init(cx: &mut App, settings: &Settings) {
    let dir = themes_dir();
    materialize(&dir);

    // ใช้ธีมที่เลือกทันที (ไม่รอ watcher)
    apply_named(cx, &settings.theme, settings.is_dark());

    let name = settings.theme.clone();
    let dark = settings.is_dark();
    let _ = ThemeRegistry::watch_dir(dir, cx, move |cx| {
        apply_named(cx, &name, dark);
    });
}

pub fn themes_dir() -> PathBuf {
    Settings::config_dir().join("themes")
}

/// ชื่อธีมทั้งหมดที่ฝังมา (เรียงตัวอักษร) สำหรับ picker
pub fn names() -> Vec<String> {
    let mut out = Vec::new();
    for file in ThemeAssets::iter() {
        let Some(asset) = ThemeAssets::get(file.as_ref()) else {
            continue;
        };
        let Ok(set) = serde_json::from_slice::<ThemeSet>(&asset.data) else {
            continue;
        };
        out.extend(set.themes.into_iter().map(|theme| theme.name.to_string()));
    }
    out.sort();
    out.dedup();
    out
}

fn config_for(name: &str) -> Option<Rc<ThemeConfig>> {
    for file in ThemeAssets::iter() {
        let Some(asset) = ThemeAssets::get(file.as_ref()) else {
            continue;
        };
        let Ok(set) = serde_json::from_slice::<ThemeSet>(&asset.data) else {
            continue;
        };
        if let Some(theme) = set
            .themes
            .into_iter()
            .find(|theme| theme.name.to_string().eq_ignore_ascii_case(name))
        {
            return Some(Rc::new(theme));
        }
    }
    None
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

/// เลือกธีมตามชื่อ (ไม่สนตัวพิมพ์) แล้ว apply; ถ้าไม่พบใช้ค่า default ของ mode
pub fn apply_named(cx: &mut App, name: &str, dark: bool) {
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };

    let config = config_for(name)
        .or_else(|| {
            let registry = ThemeRegistry::global(cx);
            registry.themes().get(name).cloned().or_else(|| {
                registry
                    .themes()
                    .values()
                    .find(|t| t.name.to_string().eq_ignore_ascii_case(name))
                    .cloned()
            })
        })
        .unwrap_or_else(|| {
            let registry = ThemeRegistry::global(cx);
            if dark {
                registry.default_dark_theme().clone()
            } else {
                registry.default_light_theme().clone()
            }
        });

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
