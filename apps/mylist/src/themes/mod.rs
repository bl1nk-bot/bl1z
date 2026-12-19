//! โหลดธีมทั้งหมดที่ฝังมากับแอป (21 ชุดจาก GPUI Kit, Apache-2.0)
//!
//! ไฟล์ธีมทุกไฟล์ (ที่ฝังมาและที่ผู้ใช้วางใน `<config>/mylist/themes/`) เป็นรูปแบบ Zed
//! (schema v0.2.0) เหมือนกันหมด — แอปอ่านตรง ๆ ไม่มีรูปแบบของตัวเอง
//! ธีมที่ผู้ใช้เพิ่มระหว่างรันจะเห็นหลังรีสตาร์ท (`needs_restart` / `restart`)

mod adapter;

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

/// ตั้งธีมตาม settings คืนปัญหาที่ผู้ใช้ต้องเห็น (โฟลเดอร์ธีมสร้างไม่ได้, ไฟล์ธีมอ่านไม่ได้)
pub fn init(cx: &mut App, settings: &Settings) -> Vec<String> {
    let mut problems = Vec::new();
    // สร้างโฟลเดอร์ให้ผู้ใช้วางไฟล์ธีมได้เลย
    if let Err(problem) = ensure_themes_dir(&themes_dir()) {
        problems.push(problem);
    }
    problems.extend(LOADED.with(|cell| cell.get_or_init(load).problems.clone()));
    apply_named(cx, &settings.theme, settings.is_dark());
    problems
}

/// สร้างโฟลเดอร์ธีมของผู้ใช้ (มีอยู่แล้ว = ผ่าน) error เป็นข้อความพร้อม path
fn ensure_themes_dir(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("สร้างโฟลเดอร์ธีมไม่ได้: {} ({error})", dir.display()))
}

pub fn themes_dir() -> PathBuf {
    Settings::config_dir().join("themes")
}

/// อ่านไฟล์ธีม Zed เป็น ThemeSet ของไลบรารี UI (ไม่ใช่ Zed → None)
/// ไลบรารีใช้ชื่อคีย์ของตัวเองภายใน จึงต้องจับคู่คีย์ Zed → คีย์ไลบรารีตรงนี้
fn parse_set(bytes: &[u8]) -> Option<ThemeSet> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    if !adapter::is_theme_file(&value) {
        return None;
    }
    serde_json::from_value(adapter::to_theme_set(&value)).ok()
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
    /// ไฟล์ธีมที่อ่านไม่ได้ (ที่ฝังมาและของผู้ใช้) ให้แอปแสดงบนหน้าจอ
    problems: Vec<String>,
}

fn load() -> Loaded {
    // ไฟล์ธีมคือ .json เท่านั้น (เหมือนโฟลเดอร์ของผู้ใช้ใน `snapshot`)
    let bundled = ThemeAssets::iter()
        .filter(|file| file.ends_with(".json"))
        .filter_map(|file| {
            let asset = ThemeAssets::get(file.as_ref())?;
            Some((file.to_string(), asset.data.into_owned()))
        })
        .collect();
    load_from(bundled, &themes_dir())
}

/// ธีมที่ฝังมาก่อน แล้วตามด้วยไฟล์ที่ผู้ใช้วางใน `dir` ไฟล์ที่อ่านไม่ได้ถูกบันทึกใน `problems`
fn load_from(bundled: Vec<(String, Vec<u8>)>, dir: &std::path::Path) -> Loaded {
    let mut sets = Vec::new();
    let mut problems = Vec::new();
    for (name, bytes) in bundled {
        match parse_set(&bytes) {
            Some(set) => sets.push(set),
            None => problems.push(format!("ธีมที่ฝังมาอ่านไม่ได้: {name}")),
        }
    }
    let seen = snapshot(dir);
    for (name, _) in &seen {
        let path = dir.join(name);
        match std::fs::read(&path).ok().and_then(|b| parse_set(&b)) {
            Some(set) => sets.push(set),
            None => problems.push(format!("อ่านธีมไม่ได้ (ต้องเป็นไฟล์ธีม Zed): {}", path.display())),
        }
    }
    Loaded {
        sets,
        seen,
        problems,
    }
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

/// เปิดแอปตัวใหม่แล้วปิดตัวนี้ (ปุ่ม "Restart to load themes") error ให้ผู้เรียกแสดง
pub fn restart(cx: &mut App) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|err| format!("รีสตาร์ทไม่ได้: {err}"))?;
    std::process::Command::new(exe)
        .spawn()
        .map_err(|err| format!("รีสตาร์ทไม่ได้: {err}"))?;
    cx.quit();
    Ok(())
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
    use super::{ensure_themes_dir, load_from, parse_set, snapshot, ThemeAssets};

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

    // ธีมที่ฝังมาหรือไฟล์ของผู้ใช้ที่อ่านไม่ได้ต้องถูกรายงานพร้อมชื่อไฟล์ ไม่หายเงียบ
    // ส่วนไฟล์ที่ถูกต้องยังโหลดตามปกติ
    #[test]
    fn unreadable_themes_are_reported_by_file_name() {
        let dir = std::env::temp_dir().join(format!("mylist-themes-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("broken-user.json"), "{ not json").unwrap();
        let good = ThemeAssets::iter().find(|f| f.ends_with(".json")).unwrap();
        let good_bytes = ThemeAssets::get(good.as_ref()).unwrap().data.into_owned();
        let bundled = vec![
            (good.to_string(), good_bytes),
            ("broken-bundled.json".to_owned(), b"{}".to_vec()),
        ];
        let loaded = load_from(bundled, &dir);
        assert_eq!(loaded.sets.len(), 1);
        assert_eq!(loaded.problems.len(), 2, "{:?}", loaded.problems);
        assert!(loaded.problems[0].contains("broken-bundled.json"));
        assert!(loaded.problems[1].contains("broken-user.json"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // สร้างโฟลเดอร์ธีมไม่ได้ (มีไฟล์ชื่อเดียวกันขวาง) ต้องได้ข้อความบอก path ไม่ใช่เงียบ
    #[test]
    fn themes_dir_failure_is_reported() {
        let blocker =
            std::env::temp_dir().join(format!("mylist-themes-file-{}", std::process::id()));
        std::fs::write(&blocker, "not a folder").unwrap();
        let problem = ensure_themes_dir(&blocker).unwrap_err();
        assert!(
            problem.contains(&blocker.display().to_string()),
            "{problem}"
        );
        assert!(ensure_themes_dir(&std::env::temp_dir()).is_ok());
        std::fs::remove_file(&blocker).unwrap();
    }
}
