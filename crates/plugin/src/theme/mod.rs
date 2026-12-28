//! ปลั๊กอินธีม: หาและอ่านไฟล์ธีมรูปแบบ Zed (schema v0.2.0)
//!
//! สองชั้นตาม `GLOSSARY.md`: core = ธีมที่ฝังมากับแอป (21 ชุดจาก GPUI Kit, Apache-2.0),
//! external = ไฟล์ที่ผู้ใช้วางในโฟลเดอร์ธีม โมดูลนี้ไม่รู้จัก GPUI:
//! การแปลงเป็นสีบนจอเป็นงานของแอป

use rust_embed::RustEmbed;
use serde_json::Value;
use std::path::Path;
use std::time::SystemTime;

#[derive(RustEmbed)]
#[folder = "themes/"]
struct Core;

/// ไฟล์ธีมของผู้ใช้ (ชื่อ, เวลาแก้ไข) หรือเหตุที่อ่านโฟลเดอร์ไม่ได้
pub type Snapshot = Result<Vec<(String, Option<SystemTime>)>, String>;

/// ไฟล์ธีมหนึ่งไฟล์ที่พบ
pub struct ThemeFile {
    /// ชื่อไฟล์ (core) หรือ path เต็ม (external)
    pub source: String,
    /// true = ปลั๊กอิน core
    pub core: bool,
    /// เนื้อหา JSON หรือเหตุที่อ่านไม่ได้
    pub value: Result<Value, String>,
}

/// ผลการหาธีมหนึ่งรอบ
pub struct Found {
    /// core ก่อน แล้วตามด้วย external
    pub files: Vec<ThemeFile>,
    /// สภาพโฟลเดอร์ของผู้ใช้ตอนหา ใช้เทียบว่าต้องรีสตาร์ทไหม
    pub seen: Snapshot,
}

/// ไฟล์ธีม core ทั้งหมดที่ฝังมา
///
/// # Arguments
///
/// ไม่มี
///
/// # Returns
///
/// คู่ (ชื่อไฟล์, เนื้อหา) ของไฟล์ `.json`
///
/// # Examples
///
/// ```
/// assert_eq!(plugin::theme::core_files().len(), 21);
/// ```
pub fn core_files() -> Vec<(String, Vec<u8>)> {
    Core::iter()
        .filter(|file| file.ends_with(".json"))
        .filter_map(|file| {
            let asset = Core::get(file.as_ref())?;
            Some((file.to_string(), asset.data.into_owned()))
        })
        .collect()
}

/// อ่านเนื้อไฟล์ธีม Zed
///
/// # Arguments
///
/// * `bytes` - เนื้อไฟล์
///
/// # Returns
///
/// JSON ของธีม หรือเหตุที่ใช้ไม่ได้ (JSON เสียบอกบรรทัด หรือไม่ใช่ธีม Zed)
///
/// # Examples
///
/// ```
/// assert!(plugin::theme::parse(b"{ not json").is_err());
/// assert!(plugin::theme::parse(br#"{"themes":[{"appearance":"dark","style":{}}]}"#).is_ok());
/// ```
pub fn parse(bytes: &[u8]) -> Result<Value, String> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|error| format!("JSON เสีย: {error}"))?;
    let is_zed = value
        .get("themes")
        .and_then(Value::as_array)
        .and_then(|themes| themes.first())
        .is_some_and(|theme| theme.get("style").is_some() && theme.get("appearance").is_some());
    if is_zed {
        Ok(value)
    } else {
        Err("ไม่ใช่ไฟล์ธีม Zed (schema v0.2.0)".to_owned())
    }
}

/// หาธีมทั้งสองชั้น: `core` ก่อน แล้วไฟล์ `.json` ใน `dir`
///
/// # Arguments
///
/// * `core` - ธีม core (ปกติคือ [`core_files`])
/// * `dir` - โฟลเดอร์ธีมของผู้ใช้
///
/// # Returns
///
/// ไฟล์ที่พบพร้อมผลการอ่านรายไฟล์ ไฟล์ที่เสียไม่หายไปเงียบ ๆ
///
/// # Examples
///
/// ```
/// let found = plugin::theme::find(plugin::theme::core_files(), std::path::Path::new("ไม่มี"));
/// assert!(found.files.iter().all(|file| file.core && file.value.is_ok()));
/// ```
pub fn find(core: Vec<(String, Vec<u8>)>, dir: &Path) -> Found {
    let mut files: Vec<ThemeFile> = core
        .into_iter()
        .map(|(source, bytes)| ThemeFile {
            source,
            core: true,
            value: parse(&bytes),
        })
        .collect();
    let seen = snapshot(dir);
    for (name, _) in seen.iter().flatten() {
        let path = dir.join(name);
        files.push(ThemeFile {
            source: path.display().to_string(),
            core: false,
            value: std::fs::read(&path)
                .map_err(|error| error.to_string())
                .and_then(|bytes| parse(&bytes)),
        });
    }
    Found { files, seen }
}

/// รายการไฟล์ `.json` ในโฟลเดอร์ธีม (ชื่อ + เวลาแก้ไข เรียงแล้ว)
///
/// # Arguments
///
/// * `dir` - โฟลเดอร์ธีมของผู้ใช้
///
/// # Returns
///
/// ไม่มีโฟลเดอร์ = ว่าง; มีแต่อ่านรายการไม่ได้ = Err พร้อมเหตุ
///
/// # Examples
///
/// ```
/// assert_eq!(plugin::theme::snapshot(std::path::Path::new("ไม่มี")), Ok(Vec::new()));
/// ```
pub fn snapshot(dir: &Path) -> Snapshot {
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

/// สร้างโฟลเดอร์ธีมของผู้ใช้ให้วางไฟล์ได้
///
/// # Arguments
///
/// * `dir` - โฟลเดอร์ที่ต้องมี
///
/// # Returns
///
/// `Ok` เมื่อมีโฟลเดอร์แล้ว หรือข้อความพร้อม path ที่สร้างไม่ได้
///
/// # Examples
///
/// ```
/// assert!(plugin::theme::ensure_dir(&std::env::temp_dir()).is_ok());
/// ```
pub fn ensure_dir(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("สร้างโฟลเดอร์ธีมไม่ได้: {} ({error})", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::{ensure_dir, snapshot};

    // snapshot ต้องเปลี่ยนเมื่อไฟล์ถูกเพิ่ม แก้ หรือลบ (ใช้ตัดสินว่าต้องโชว์ปุ่มรีสตาร์ท)
    #[test]
    fn snapshot_changes_on_add_edit_remove() {
        let dir = std::env::temp_dir().join(format!("plugin-themes-{}", std::process::id()));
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
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // สร้างโฟลเดอร์ธีมไม่ได้ (มีไฟล์ชื่อเดียวกันขวาง) ต้องได้ข้อความบอก path ไม่ใช่เงียบ
    #[test]
    fn themes_dir_failure_is_reported() {
        let blocker =
            std::env::temp_dir().join(format!("plugin-themes-file-{}", std::process::id()));
        std::fs::write(&blocker, "not a folder").unwrap();
        let problem = ensure_dir(&blocker).unwrap_err();
        assert!(
            problem.contains(&blocker.display().to_string()),
            "{problem}"
        );
        std::fs::remove_file(&blocker).unwrap();
    }
}
