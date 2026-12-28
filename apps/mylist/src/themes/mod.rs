//! นำปลั๊กอินธีม ([`plugin::theme`]) ไปใช้บนจอ: แปลงคีย์ Zed เป็นสีของไลบรารี UI แล้ว apply
//!
//! การหาและอ่านไฟล์ (core ที่ฝังมา และ external ใน `<config>/mylist/themes/`) อยู่ที่โฮสธีม
//! ธีมที่ผู้ใช้เพิ่มระหว่างรันจะเห็นหลังรีสตาร์ท (`needs_restart` / `restart`)

mod adapter;

use crate::settings::Settings;
use gpui::component::theme::{ThemeMode, ThemeRegistry};
use gpui::component::{Theme, ThemeConfig, ThemeSet};
use gpui::App;
use plugin::theme::Snapshot;
use std::path::PathBuf;
use std::rc::Rc;

/// ตั้งธีมตาม settings
///
/// ธีมมีผลแค่สี ไม่กระทบเลย์เอาต์หรือการทำงาน ปัญหาของธีม (โฟลเดอร์สร้างไม่ได้,
/// ไฟล์อ่านไม่ได้) จึงลง log พร้อมไฟล์ บรรทัด และสาเหตุ แล้วใช้ธีมที่อ่านได้/ธีมเริ่มต้นแทน
/// ไม่ขึ้นอะไรบนพื้นที่ทำงาน; ธีมที่อ่านไม่ได้ไม่อยู่ในรายการให้เลือก
pub fn init(cx: &mut App, settings: &Settings) {
    // สร้างโฟลเดอร์ให้ผู้ใช้วางไฟล์ธีมได้เลย
    if let Err(problem) = plugin::theme::ensure_dir(&themes_dir()) {
        mylist_core::log::write(&problem);
    }
    LOADED.with(|cell| {
        for problem in &cell.get_or_init(load).problems {
            mylist_core::log::write(problem);
        }
    });
    apply_named(cx, &settings.theme, settings.is_dark());
}

pub fn themes_dir() -> PathBuf {
    Settings::config_dir().join("themes")
}

/// แปลงธีม Zed ที่อ่านแล้วเป็น ThemeSet ของไลบรารี UI
///
/// บางคีย์เสีย = Ok พร้อมรายการปัญหารายคีย์สำหรับ log (คีย์นั้นใช้สีของธีมเริ่มต้น)
/// ไลบรารีใช้ชื่อคีย์ของตัวเองภายใน จึงต้องจับคู่คีย์ Zed → คีย์ไลบรารีตรงนี้
fn convert(value: &serde_json::Value) -> Result<(ThemeSet, Vec<String>), String> {
    let (set, problems) = adapter::to_theme_set(value);
    serde_json::from_value(set)
        .map(|set| (set, problems))
        .map_err(|error| format!("ค่าในธีมไม่ถูกต้อง: {error}"))
}

struct Loaded {
    sets: Vec<ThemeSet>,
    /// ไฟล์ของผู้ใช้ที่เห็นตอนโหลด — เทียบกับตอนนี้เพื่อรู้ว่าต้องรีสตาร์ทไหม
    seen: Snapshot,
    /// ไฟล์ธีมที่อ่านไม่ได้ (ที่ฝังมาและของผู้ใช้) พร้อมสาเหตุ สำหรับ log
    problems: Vec<String>,
}

fn load() -> Loaded {
    load_from(plugin::theme::core_files(), &themes_dir())
}

/// ธีม core ก่อน แล้วตามด้วยไฟล์ที่ผู้ใช้วางใน `dir` ไฟล์ที่อ่านไม่ได้ถูกบันทึกใน `problems`
fn load_from(core: Vec<(String, Vec<u8>)>, dir: &std::path::Path) -> Loaded {
    let found = plugin::theme::find(core, dir);
    let mut sets = Vec::new();
    let mut problems = Vec::new();
    for file in found.files {
        match file.value.and_then(|value| convert(&value)) {
            Ok((set, keys)) => {
                sets.push(set);
                problems.extend(
                    keys.into_iter()
                        .map(|key| format!("{}: {key}", file.source)),
                );
            }
            Err(why) if file.core => {
                problems.push(format!("ธีมที่ฝังมาอ่านไม่ได้: {}: {why}", file.source))
            }
            Err(why) => problems.push(format!("อ่านธีมไม่ได้: {}: {why}", file.source)),
        }
    }
    if let Err(why) = &found.seen {
        problems.push(format!("อ่านโฟลเดอร์ธีมไม่ได้: {}: {why}", dir.display()));
    }
    Loaded {
        sets,
        seen: found.seen,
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
    LOADED.with(|cell| cell.get_or_init(load).seen != plugin::theme::snapshot(&themes_dir()))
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
    use super::{convert, load_from};
    use gpui::component::ThemeSet;

    fn parse_set(bytes: &[u8]) -> Result<(ThemeSet, Vec<String>), String> {
        plugin::theme::parse(bytes).and_then(|value| convert(&value))
    }

    // ธีมที่ฝังมาทุกไฟล์ต้องเป็น Zed และโหลดเป็น ThemeSet ได้จริง
    #[test]
    fn every_bundled_theme_is_zed_and_loads() {
        let mut count = 0;
        for (file, bytes) in plugin::theme::core_files() {
            let (set, problems) = parse_set(&bytes).unwrap_or_else(|why| panic!("{file}: {why}"));
            assert!(!set.themes.is_empty(), "{file}");
            assert!(problems.is_empty(), "{file}: {problems:?}");
            count += 1;
        }
        assert_eq!(count, 21);
    }

    // รูปแบบเดิมของแอป (ไม่ใช่ Zed) ต้องถูกปฏิเสธ ไม่แอบรองรับสองแบบ
    #[test]
    fn non_zed_file_is_rejected() {
        let native = br#"{"name":"T","themes":[{"name":"T","mode":"dark","colors":{}}]}"#;
        assert!(parse_set(native).is_err());
    }

    // ธีมที่ฝังมาหรือไฟล์ของผู้ใช้ที่อ่านไม่ได้ต้องถูกรายงานพร้อมชื่อไฟล์ ไม่หายเงียบ
    // ส่วนไฟล์ที่ถูกต้องยังโหลดตามปกติ
    #[test]
    fn unreadable_themes_are_reported_by_file_name() {
        let dir = std::env::temp_dir().join(format!("mylist-themes-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("broken-user.json"), "{ not json").unwrap();
        let (good, good_bytes) = plugin::theme::core_files().remove(0);
        let bundled = vec![
            (good, good_bytes),
            ("broken-bundled.json".to_owned(), b"{}".to_vec()),
        ];
        let loaded = load_from(bundled, &dir);
        assert_eq!(loaded.sets.len(), 1);
        assert_eq!(loaded.problems.len(), 2, "{:?}", loaded.problems);
        assert!(loaded.problems[0].contains("broken-bundled.json"));
        assert!(loaded.problems[1].contains("broken-user.json"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // log ของธีมที่อ่านไม่ได้ต้องบอกไฟล์ บรรทัด และสาเหตุ ให้แก้ไฟล์ได้ตรงจุด
    // และธีมนั้นต้องไม่อยู่ในรายการให้เลือก
    #[test]
    fn broken_theme_log_says_where_and_why() {
        let dir = std::env::temp_dir().join(format!("mylist-themes-why-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("typo.json"), "{\n  \"name\": \"Typo\",\n  oops\n}").unwrap();
        std::fs::write(dir.join("other-app.json"), r#"{"name":"T"}"#).unwrap();
        let loaded = load_from(Vec::new(), &dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(loaded.sets.is_empty());
        assert_eq!(loaded.problems.len(), 2, "{:?}", loaded.problems);
        let typo = loaded
            .problems
            .iter()
            .find(|p| p.contains("typo.json"))
            .unwrap();
        assert!(typo.contains("line 3"), "{typo}");
        let other = loaded
            .problems
            .iter()
            .find(|p| p.contains("other-app.json"))
            .unwrap();
        assert!(other.contains("Zed"), "{other}");
    }

    // โฟลเดอร์ธีมที่มีอยู่แต่อ่านรายการไม่ได้ (ที่นี่: path เป็นไฟล์ ไม่ใช่โฟลเดอร์)
    // ต้องถูกบันทึกใน problems พร้อม path ไม่ใช่เงียบแล้วทำเหมือนโฟลเดอร์ว่าง
    // ส่วนโฟลเดอร์ที่ไม่มีเลยเป็นเรื่องปกติ (ผู้ใช้ยังไม่ได้วางธีม) ไม่ใช่ปัญหา
    #[test]
    fn unreadable_theme_folder_is_reported() {
        let base = std::env::temp_dir().join(format!("mylist-themes-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let not_a_dir = base.join("themes");
        std::fs::write(&not_a_dir, "x").unwrap();
        let loaded = load_from(Vec::new(), &not_a_dir);
        let missing = load_from(Vec::new(), &base.join("missing"));
        std::fs::remove_dir_all(&base).unwrap();
        assert_eq!(loaded.problems.len(), 1, "{:?}", loaded.problems);
        assert!(
            loaded.problems[0].contains(&not_a_dir.display().to_string()),
            "{:?}",
            loaded.problems
        );
        assert!(missing.problems.is_empty(), "{:?}", missing.problems);
    }

    /// ไฟล์ธีม Zed หนึ่งธีมจาก `style`
    fn zed_theme(appearance: &str, style: serde_json::Value) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "name": "Mine",
            "themes": [{"name": "Mine", "appearance": appearance, "style": style}]
        }))
        .unwrap()
    }

    // ธีมที่บางคีย์ค่าเสีย (สีผิดรูป, ผิดชนิด) ยังโหลดได้: คีย์ที่ดีใช้สีของธีมนั้น
    // คีย์ที่เสียใช้สีของธีมเริ่มต้นเฉพาะคีย์นั้น และ log บอกชื่อคีย์
    #[test]
    fn bad_color_keys_fall_back_one_by_one() {
        let bytes = zed_theme(
            "dark",
            serde_json::json!({
                "background": "#102030ff",
                "text": "not-a-color",
                "border": 5,
                "syntax": {
                    "comment": {"color": 5},
                    "keyword": {"color": "#ff0000ff"}
                }
            }),
        );
        let (set, problems) = parse_set(&bytes).expect("theme still loads");
        let config = std::rc::Rc::new(set.themes[0].clone());
        let mut theme = gpui::component::Theme::default();
        theme.apply_config(&config);
        let default = gpui::component::ThemeColor::dark();
        let parse = |c: &str| gpui::component::try_parse_color(c).unwrap();
        assert_eq!(theme.background, parse("#102030ff"));
        assert_eq!(theme.foreground, default.foreground);
        assert_eq!(theme.border, default.border);
        let syntax = &set.themes[0].highlight.as_ref().unwrap().syntax;
        assert!(format!("{syntax:?}").contains("keyword"), "{syntax:?}");
        for key in ["text", "border", "syntax.comment"] {
            assert!(
                problems.iter().any(|p| p.contains(key)),
                "{key}: {problems:?}"
            );
        }
    }

    // appearance ที่ไม่ใช่ light/dark ใช้ dark แทน ไม่ทิ้งทั้งธีม
    #[test]
    fn bad_appearance_falls_back_to_dark() {
        let bytes = zed_theme("blue", serde_json::json!({"background": "#102030ff"}));
        let (set, problems) = parse_set(&bytes).expect("theme still loads");
        assert!(set.themes[0].mode.is_dark());
        assert!(
            problems.iter().any(|p| p.contains("appearance")),
            "{problems:?}"
        );
    }

    // ตารางในแอปอ่านสีจากคีย์ table.* จึงต้องได้สีจากธีม Zed ไม่ใช่ค่าตั้งต้นของไลบรารี
    #[test]
    fn table_keys_come_from_the_theme() {
        let bytes = zed_theme(
            "dark",
            serde_json::json!({
                "editor.background": "#101010ff",
                "surface.background": "#202020ff",
                "text.muted": "#303030ff",
                "ghost_element.hover": "#404040ff",
                "border.variant": "#505050ff"
            }),
        );
        let (set, _) = parse_set(&bytes).unwrap();
        let colors = serde_json::to_value(&set.themes[0].colors).unwrap();
        assert_eq!(colors["table.background"], "#101010ff");
        assert_eq!(colors["table.head.background"], "#202020ff");
        assert_eq!(colors["table.head.foreground"], "#303030ff");
        assert_eq!(colors["table.hover.background"], "#404040ff");
        assert_eq!(colors["table.row.border"], "#505050ff");
    }
}
