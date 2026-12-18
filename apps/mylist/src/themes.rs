//! โหลดธีมทั้งหมดที่ฝังมากับแอป (21 ชุดจาก GPUI Kit, Apache-2.0)
//!
//! ธีมถูก materialize ลง `<config>/mylist/themes/` เพื่อให้ `ThemeRegistry`
//! ดูไฟล์ได้ (ผู้ใช้เพิ่มธีมเองได้) แต่การเลือกธีมทำจาก JSON ที่ฝังมาโดยตรง
//! จึงไม่ต้องรอ watcher — `names()` ใช้ทำ theme picker

use crate::settings::Settings;
use gpui::component::theme::{ThemeMode, ThemeRegistry};
use gpui::component::{Theme, ThemeConfig, ThemeSet};
use gpui::App;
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

/// แปลง bytes เป็น ThemeSet — รับทั้งรูปแบบของแอปและรูปแบบ Zed
fn parse_set(bytes: &[u8]) -> Option<ThemeSet> {
    let mut value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    if mylist_core::zed_theme::is_zed(&value) {
        value = mylist_core::zed_theme::convert(&value);
    }
    serde_json::from_value(value).ok()
}

/// ธีมที่ฝังมาก่อน แล้วตามด้วยไฟล์ที่ผู้ใช้เพิ่มเอง (ข้ามสำเนาของธีมที่ฝังมา)
fn load_sets() -> Vec<ThemeSet> {
    let embedded = ThemeAssets::iter()
        .filter_map(|file| ThemeAssets::get(file.as_ref()))
        .filter_map(|asset| parse_set(&asset.data));
    let user = std::fs::read_dir(themes_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter(|e| ThemeAssets::get(&e.file_name().to_string_lossy()).is_none())
        .filter_map(|e| {
            let parsed = std::fs::read(e.path()).ok().and_then(|b| parse_set(&b));
            if parsed.is_none() {
                eprintln!("อ่านธีมไม่ได้: {}", e.path().display());
            }
            parsed
        });
    embedded.chain(user).collect()
}

thread_local! {
    // โหลดครั้งเดียวต่อการรันแอป — names() ถูกเรียกทุกการ render
    // shortcut: ธีมที่ผู้ใช้เพิ่มระหว่างรันต้อง restart แอปถึงจะเห็น
    static SETS: std::cell::OnceCell<Vec<ThemeSet>> = const { std::cell::OnceCell::new() };
}

fn with_sets<R>(f: impl FnOnce(&[ThemeSet]) -> R) -> R {
    SETS.with(|cell| f(cell.get_or_init(load_sets)))
}

/// ชื่อธีมทั้งหมด (เรียงตัวอักษร) สำหรับ picker
pub fn names() -> Vec<String> {
    let mut out: Vec<String> = with_sets(|sets| {
        sets.iter()
            .flat_map(|set| set.themes.iter().map(|t| t.name.to_string()))
            .collect()
    });
    out.sort();
    out.dedup();
    out
}

fn config_for(name: &str) -> Option<Rc<ThemeConfig>> {
    with_sets(|sets| {
        sets.iter()
            .flat_map(|set| set.themes.iter())
            .find(|theme| theme.name.to_string().eq_ignore_ascii_case(name))
            .cloned()
            .map(Rc::new)
    })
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
        let changed = !path.exists();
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

#[cfg(test)]
mod tests {
    use super::parse_set;

    // ธีม Zed ต้องแปลงแล้วโหลดเป็น ThemeSet ของไลบรารี UI ได้จริง
    #[test]
    fn zed_theme_loads_as_theme_set() {
        let zed = br##"{"name":"T","author":"a","themes":[{"name":"T Dark","appearance":"dark",
            "style":{"background":"#111111ff","editor.background":"#222222ff","text":"#eeeeeeff",
            "players":[{"cursor":"#ff0000ff","selection":"#ff000033"}],
            "syntax":{"comment":{"color":"#888888ff"}}}}]}"##;
        let set = parse_set(zed).expect("ต้องโหลดได้");
        assert_eq!(set.themes[0].name.to_string(), "T Dark");
    }
}
