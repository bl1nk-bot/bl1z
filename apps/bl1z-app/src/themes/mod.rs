//! โหลดธีมทั้งหมดที่ฝังมากับแอป (21 ชุดจาก GPUI Kit, Apache-2.0)
//!
//! ไฟล์ธีมทุกไฟล์ (ที่ฝังมาและที่ผู้ใช้วางใน `<config>/bl1z/themes/`) เป็นรูปแบบ Zed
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

/// ตั้งธีมตาม settings
///
/// ธีมมีผลแค่สี ไม่กระทบเลย์เอาต์หรือการทำงาน ปัญหาของธีม (โฟลเดอร์สร้างไม่ได้,
/// ไฟล์อ่านไม่ได้) จึงลง log พร้อมไฟล์ บรรทัด และสาเหตุ แล้วใช้ธีมที่อ่านได้/ธีมเริ่มต้นแทน
/// ไม่ขึ้นอะไรบนพื้นที่ทำงาน; ธีมที่อ่านไม่ได้ไม่อยู่ในรายการให้เลือก
pub fn init(cx: &mut App, settings: &Settings) {
    // สร้างโฟลเดอร์ให้ผู้ใช้วางไฟล์ธีมได้เลย
    if let Err(problem) = ensure_themes_dir(&themes_dir()) {
        bl1z_core::log::write(&problem);
    }
    LOADED.with(|cell| {
        for problem in &cell.get_or_init(load).problems {
            bl1z_core::log::write(problem);
        }
    });
    apply_named(cx, &settings.theme, settings.is_dark());
}

/// สร้างโฟลเดอร์ธีมของผู้ใช้ (มีอยู่แล้ว = ผ่าน) error เป็นข้อความพร้อม path
fn ensure_themes_dir(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("สร้างโฟลเดอร์ธีมไม่ได้: {} ({error})", dir.display()))
}

pub fn themes_dir() -> PathBuf {
    Settings::config_dir().join("themes")
}

/// อ่านไฟล์ธีม Zed เป็น ThemeSet ของไลบรารี UI
///
/// ทั้งไฟล์อ่านไม่ได้ = Err สาเหตุ (JSON เสียบอกบรรทัด) แล้วผู้เรียกใช้ธีมเริ่มต้นทั้งชุด;
/// บางคีย์เสีย = Ok พร้อมรายการปัญหารายคีย์สำหรับ log (คีย์นั้นใช้สีของธีมเริ่มต้น)
/// ไลบรารีใช้ชื่อคีย์ของตัวเองภายใน จึงต้องจับคู่คีย์ Zed → คีย์ไลบรารีตรงนี้
fn parse_set(bytes: &[u8]) -> Result<(ThemeSet, Vec<String>), String> {
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|error| format!("JSON เสีย: {error}"))?;
    if !adapter::is_theme_file(&value) {
        return Err("ไม่ใช่ไฟล์ธีม Zed (schema v0.2.0)".to_owned());
    }
    let (set, problems) = adapter::to_theme_set(&value);
    serde_json::from_value(set)
        .map(|set| (set, problems))
        .map_err(|error| format!("ค่าในธีมไม่ถูกต้อง: {error}"))
}

/// ไฟล์ .json ในโฟลเดอร์ธีม (ชื่อ + เวลาแก้ไข เรียงแล้ว) — ใช้ดูว่าผู้ใช้เพิ่ม/ลบ/แก้ไฟล์ไหม
/// ไม่มีโฟลเดอร์ = ว่าง; มีแต่อ่านรายการไม่ได้ = Err พร้อมเหตุ (ตอนเช็กรีสตาร์ทก็เทียบผลนี้)
fn snapshot(dir: &std::path::Path) -> Snapshot {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        // ยังไม่มีโฟลเดอร์ = ผู้ใช้ยังไม่ได้วางธีม เป็นเรื่องปกติ
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        if entry.path().extension().is_some_and(|x| x == "json") {
            let modified = entry.metadata().and_then(|m| m.modified()).ok();
            files.push((entry.file_name().to_string_lossy().into_owned(), modified));
        }
    }
    files.sort();
    Ok(files)
}

/// ไฟล์ธีมของผู้ใช้ (ชื่อ, เวลาแก้ไข) หรือเหตุที่อ่านโฟลเดอร์ไม่ได้
type Snapshot = Result<Vec<(String, Option<std::time::SystemTime>)>, String>;

struct Loaded {
    sets: Vec<ThemeSet>,
    /// ไฟล์ของผู้ใช้ที่เห็นตอนโหลด — เทียบกับตอนนี้เพื่อรู้ว่าต้องรีสตาร์ทไหม
    seen: Snapshot,
    /// ไฟล์ธีมที่อ่านไม่ได้ (ที่ฝังมาและของผู้ใช้) พร้อมสาเหตุ สำหรับ log
    problems: Vec<String>,
}

fn load() -> Loaded {
    // ไฟล์ธีมคือ .json เท่านั้น (เหมือนโฟลเดอร์ของผู้ใช้ใน `snapshot`)
    let mut bundled: Vec<(String, Vec<u8>)> = ThemeAssets::iter()
        .filter(|file| file.ends_with(".json"))
        .filter_map(|file| {
            let asset = ThemeAssets::get(file.as_ref())?;
            Some((file.to_string(), asset.data.into_owned()))
        })
        .collect();
    // ธีมจากปลั๊กอิน (`kind: theme`) ที่เปิดอยู่
    for (_, path) in plugin::theme::files() {
        match std::fs::read(&path) {
            Ok(bytes) => bundled.push((path.display().to_string(), bytes)),
            Err(error) => bl1z_core::log::write(&format!("{}: {error}", path.display())),
        }
    }
    load_from(bundled, &themes_dir())
}

/// ธีมที่ฝังมาก่อน แล้วตามด้วยไฟล์ที่ผู้ใช้วางใน `dir` ไฟล์ที่อ่านไม่ได้ถูกบันทึกใน `problems`
fn load_from(bundled: Vec<(String, Vec<u8>)>, dir: &std::path::Path) -> Loaded {
    let mut sets = Vec::new();
    let mut problems = Vec::new();
    for (name, bytes) in bundled {
        match parse_set(&bytes) {
            Ok((set, keys)) => {
                sets.push(set);
                problems.extend(keys.into_iter().map(|key| format!("{name}: {key}")));
            }
            Err(why) => problems.push(format!("ธีมที่ฝังมาอ่านไม่ได้: {name}: {why}")),
        }
    }
    let seen = snapshot(dir);
    let names = match &seen {
        Ok(files) => files.iter().map(|(name, _)| name.clone()).collect(),
        Err(why) => {
            problems.push(format!("อ่านโฟลเดอร์ธีมไม่ได้: {}: {why}", dir.display()));
            Vec::new()
        }
    };
    for name in &names {
        let path = dir.join(name);
        let parsed = std::fs::read(&path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| parse_set(&bytes));
        match parsed {
            Ok((set, keys)) => {
                sets.push(set);
                let file = path.display();
                problems.extend(keys.into_iter().map(|key| format!("{file}: {key}")));
            }
            Err(why) => problems.push(format!("อ่านธีมไม่ได้: {}: {why}", path.display())),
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
        // ไม่มี `--gui` แล้ว stdin เป็นเทอร์มินัล จะกลายเป็น TUI
        .arg("--gui")
        .spawn()
        .map_err(|err| format!("รีสตาร์ทไม่ได้: {err}"))?;
    cx.quit();
    Ok(())
}

/// รีสตาร์ทตามคำสั่ง CLI: ปล่อย socket ให้ตัวใหม่ และรอให้คำตอบถูกส่งก่อนปิด
pub fn restart_soon(cx: &mut gpui::Context<crate::editor::EditorView>) -> Result<String, String> {
    if let Err(error) = std::fs::remove_file(bl1z_core::ipc::socket_path()) {
        log_socket(&error);
    }
    cx.spawn(async move |_, cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(300))
            .await;
        cx.update(|cx| {
            if let Err(problem) = restart(cx) {
                bl1z_core::log::write(&problem);
            }
        });
    })
    .detach();
    Ok(String::new())
}

fn log_socket(error: &std::io::Error) {
    bl1z_core::log::write(&format!("ipc: {error}"));
}

/// ชื่อธีมทั้งหมด (เรียงตัวอักษร) สำหรับ picker
pub fn names() -> Vec<String> {
    let mut out: Vec<String> = with_sets(|sets| {
        sets.iter()
            .flat_map(|set| set.themes.iter().map(|t| t.name.to_string()))
            .collect()
    });
    // สองธีมนี้มากับชุด UI ต้องเลือกกลับได้
    out.extend(["Default Dark".to_owned(), "Default Light".to_owned()]);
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
            let (set, problems) =
                parse_set(&asset.data).unwrap_or_else(|why| panic!("{file}: {why}"));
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

    // snapshot ต้องเปลี่ยนเมื่อไฟล์ถูกเพิ่ม แก้ หรือลบ (ใช้ตัดสินว่าต้องโชว์ปุ่มรีสตาร์ท)
    #[test]
    fn snapshot_changes_on_add_edit_remove() {
        let dir = std::env::temp_dir().join(format!("bl1z-themes-{}", std::process::id()));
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
        let dir = std::env::temp_dir().join(format!("bl1z-themes-bad-{}", std::process::id()));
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

    // log ของธีมที่อ่านไม่ได้ต้องบอกไฟล์ บรรทัด และสาเหตุ ให้แก้ไฟล์ได้ตรงจุด
    // และธีมนั้นต้องไม่อยู่ในรายการให้เลือก
    #[test]
    fn broken_theme_log_says_where_and_why() {
        let dir = std::env::temp_dir().join(format!("bl1z-themes-why-{}", std::process::id()));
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
        let base = std::env::temp_dir().join(format!("bl1z-themes-dir-{}", std::process::id()));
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

    // สร้างโฟลเดอร์ธีมไม่ได้ (มีไฟล์ชื่อเดียวกันขวาง) ต้องได้ข้อความบอก path ไม่ใช่เงียบ
    #[test]
    fn themes_dir_failure_is_reported() {
        let blocker = std::env::temp_dir().join(format!("bl1z-themes-file-{}", std::process::id()));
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
