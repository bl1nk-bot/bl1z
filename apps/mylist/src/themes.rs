//! โหลดธีมทั้งหมดที่ฝังมากับแอป (21 ชุดจาก GPUI Kit, Apache-2.0)
//!
//! ไฟล์ธีมทุกไฟล์ (ที่ฝังมาและที่ผู้ใช้วางใน `<config>/mylist/themes/`) เป็นรูปแบบ Zed
//! (schema v0.2.0) เหมือนกันหมด — แอปอ่านตรง ๆ ไม่มีรูปแบบของตัวเอง
//! ธีมที่ผู้ใช้เพิ่มระหว่างรันจะเห็นหลังรีสตาร์ท (`needs_restart` / `restart`)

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
    // สร้างโฟลเดอร์ให้ผู้ใช้วางไฟล์ธีมได้เลย
    let _ = std::fs::create_dir_all(themes_dir());
    apply_named(cx, &settings.theme, settings.is_dark());
}

pub fn themes_dir() -> PathBuf {
    Settings::config_dir().join("themes")
}

/// อ่านไฟล์ธีม Zed เป็น ThemeSet ของไลบรารี UI (ไม่ใช่ Zed → None)
/// ไลบรารีใช้ชื่อคีย์ของตัวเองภายใน จึงต้องจับคู่คีย์ Zed → คีย์ไลบรารีตรงนี้
fn parse_set(bytes: &[u8]) -> Option<ThemeSet> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    if !mylist_core::zed_theme::is_zed(&value) {
        return None;
    }
    serde_json::from_value(mylist_core::zed_theme::convert(&value)).ok()
}

/// ไฟล์ .json ในโฟลเดอร์ธีม (ชื่อ + เวลาแก้ไข เรียงแล้ว) — ใช้ดูว่าผู้ใช้เพิ่ม/ลบ/แก้ไฟล์ไหม
fn snapshot(dir: &std::path::Path) -> Vec<(String, Option<std::time::SystemTime>)> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .map(|e| {
            let modified = e.metadata().and_then(|m| m.modified()).ok();
            (e.file_name().to_string_lossy().into_owned(), modified)
        })
        .collect();
    files.sort();
    files
}

struct Loaded {
    sets: Vec<ThemeSet>,
    /// ไฟล์ของผู้ใช้ที่เห็นตอนโหลด — เทียบกับตอนนี้เพื่อรู้ว่าต้องรีสตาร์ทไหม
    seen: Vec<(String, Option<std::time::SystemTime>)>,
}

/// ธีมที่ฝังมาก่อน แล้วตามด้วยไฟล์ที่ผู้ใช้วางเอง
fn load() -> Loaded {
    let mut sets: Vec<ThemeSet> = ThemeAssets::iter()
        .filter_map(|file| ThemeAssets::get(file.as_ref()))
        .filter_map(|asset| parse_set(&asset.data))
        .collect();
    let seen = snapshot(&themes_dir());
    for (name, _) in &seen {
        let path = themes_dir().join(name);
        match std::fs::read(&path).ok().and_then(|b| parse_set(&b)) {
            Some(set) => sets.push(set),
            None => eprintln!("อ่านธีมไม่ได้ (ต้องเป็นไฟล์ธีม Zed): {}", path.display()),
        }
    }
    Loaded { sets, seen }
}

thread_local! {
    // โหลดครั้งเดียวต่อการรันแอป — names() ถูกเรียกทุกการ render
    static LOADED: std::cell::OnceCell<Loaded> = const { std::cell::OnceCell::new() };
}

fn with_sets<R>(f: impl FnOnce(&[ThemeSet]) -> R) -> R {
    LOADED.with(|cell| f(&cell.get_or_init(load).sets))
}

/// ผู้ใช้เพิ่ม/ลบ/แก้ไฟล์ธีมหลังแอปเปิดไหม — ถ้าใช่ต้องรีสตาร์ทถึงจะเห็น
pub fn needs_restart() -> bool {
    LOADED.with(|cell| cell.get_or_init(load).seen != snapshot(&themes_dir()))
}

/// เปิดแอปตัวใหม่แล้วปิดตัวนี้ (ปุ่ม "Restart to load themes")
pub fn restart(cx: &mut App) {
    match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).spawn()) {
        Ok(_) => cx.quit(),
        Err(err) => eprintln!("รีสตาร์ทไม่ได้: {err}"),
    }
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
    use super::{parse_set, snapshot, ThemeAssets};

    // ธีมที่ฝังมาทุกไฟล์ต้องเป็น Zed และโหลดเป็น ThemeSet ได้จริง
    #[test]
    fn every_bundled_theme_is_zed_and_loads() {
        let mut count = 0;
        for file in ThemeAssets::iter().filter(|f| f.ends_with(".json")) {
            let asset = ThemeAssets::get(file.as_ref()).unwrap();
            let set = parse_set(&asset.data).unwrap_or_else(|| panic!("โหลดไม่ได้: {file}"));
            assert!(!set.themes.is_empty(), "{file}");
            count += 1;
        }
        assert_eq!(count, 21);
    }

    // รูปแบบเดิมของแอป (ไม่ใช่ Zed) ต้องถูกปฏิเสธ ไม่แอบรองรับสองแบบ
    #[test]
    fn non_zed_file_is_rejected() {
        let native = br#"{"name":"T","themes":[{"name":"T","mode":"dark","colors":{}}]}"#;
        assert!(parse_set(native).is_none());
    }

    // snapshot ต้องเปลี่ยนเมื่อไฟล์ถูกเพิ่ม แก้ หรือลบ (ใช้ตัดสินว่าต้องโชว์ปุ่มรีสตาร์ท)
    #[test]
    fn snapshot_changes_on_add_edit_remove() {
        let dir = std::env::temp_dir().join(format!("mylist-themes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let before = snapshot(&dir);

        let file = dir.join("a.json");
        std::fs::write(&file, "{}").unwrap();
        let added = snapshot(&dir);
        assert_ne!(before, added);

        // แก้ไฟล์เดิม: ตั้งเวลาแก้ไขให้ต่างแน่ ๆ (ไม่พึ่งความละเอียดนาฬิกา)
        let f = std::fs::File::options().write(true).open(&file).unwrap();
        f.set_modified(std::time::SystemTime::UNIX_EPOCH).unwrap();
        assert_ne!(added, snapshot(&dir));

        std::fs::remove_file(&file).unwrap();
        assert_eq!(before, snapshot(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
