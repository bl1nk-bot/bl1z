//! สถานะเล็ก ๆ ที่แอปกับ CLI ใช้ร่วมกัน: ไฟล์ JSON ในโฟลเดอร์ตั้งค่า
//! และบุ๊กมาร์กใน `<vault>/.bl1z`

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// อ่าน JSON ทั้งไฟล์
///
/// # Arguments
///
/// * `path` - ไฟล์ปลายทาง
///
/// # Returns
///
/// `Value::Null` เมื่อยังไม่มีไฟล์; error เมื่ออ่านไม่ได้หรือ JSON เสีย (ผู้เรียกต้องไม่เขียนทับ)
///
/// # Examples
///
/// ```
/// assert!(bl1z_core::state::load("/no/such.json".as_ref()).unwrap().is_null());
/// ```
pub fn load(path: &Path) -> Result<Value, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|error| format!("invalid {}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Value::Null),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

/// เขียน JSON แบบ atomic สร้างโฟลเดอร์แม่ให้
///
/// # Arguments
///
/// * `path` - ไฟล์ปลายทาง
/// * `value` - ค่าที่จะเขียน
///
/// # Returns
///
/// `Ok(())` หรือข้อความ error
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// let path = dir.path().join("a/b.json");
/// bl1z_core::state::save(&path, &serde_json::json!([1])).unwrap();
/// assert_eq!(bl1z_core::state::load(&path).unwrap()[0], 1);
/// ```
pub fn save(path: &Path, value: &Value) -> Result<(), String> {
    let fail = |error: std::io::Error| format!("cannot write {}: {error}", path.display());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(fail)?;
    }
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    crate::atomic_file::replace(path, text.as_bytes()).map_err(fail)
}

fn list(path: &Path) -> Result<Vec<Value>, String> {
    match load(path)? {
        Value::Null => Ok(Vec::new()),
        Value::Array(items) => Ok(items),
        _ => Err(format!("{}: expected a list", path.display())),
    }
}

/// รหัสคงที่ของ vault จาก path
///
/// # Arguments
///
/// * `root` - path เต็มของ vault
///
/// # Returns
///
/// เลขฐานสิบหก 16 ตัว
///
/// # Examples
///
/// ```
/// assert_eq!(bl1z_core::state::vault_id("/a".as_ref()).len(), 16);
/// ```
pub fn vault_id(root: &Path) -> String {
    // FNV-1a
    let hash = root
        .to_string_lossy()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{hash:016x}")
}

/// vault ที่เคยใช้
///
/// # Arguments
///
/// ไม่มี
///
/// # Returns
///
/// path เต็มของ vault ที่ยังมีอยู่บนดิสก์
///
/// # Examples
///
/// ```no_run
/// let all = bl1z_core::state::vaults().unwrap();
/// ```
pub fn vaults() -> Result<Vec<PathBuf>, String> {
    Ok(list(&crate::config::config_dir().join("vaults.json"))?
        .iter()
        .filter_map(Value::as_str)
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .collect())
}

/// จำ vault ไว้ในทะเบียน
///
/// # Arguments
///
/// * `root` - path เต็มของ vault
///
/// # Returns
///
/// `Ok(())` หรือข้อความ error
///
/// # Examples
///
/// ```no_run
/// bl1z_core::state::remember_vault("/notes".as_ref()).unwrap();
/// ```
pub fn remember_vault(root: &Path) -> Result<(), String> {
    let path = crate::config::config_dir().join("vaults.json");
    let mut all = list(&path)?;
    let entry = json!(root.to_string_lossy());
    if all.contains(&entry) {
        return Ok(());
    }
    all.push(entry);
    save(&path, &Value::Array(all))
}

/// ไฟล์ที่เปิดล่าสุดของ vault ใหม่สุดก่อน
///
/// # Arguments
///
/// * `root` - path เต็มของ vault
///
/// # Returns
///
/// path สัมพัทธ์จากราก vault
///
/// # Examples
///
/// ```no_run
/// let recent = bl1z_core::state::recents("/notes".as_ref()).unwrap();
/// ```
pub fn recents(root: &Path) -> Result<Vec<String>, String> {
    let wanted = root.to_string_lossy();
    Ok(list(&crate::config::config_dir().join("recents.json"))?
        .iter()
        .filter(|e| e["vault"] == *wanted)
        .filter_map(|e| e["path"].as_str().map(str::to_owned))
        .collect())
}

/// บันทึกว่าเพิ่งเปิดไฟล์นี้ (เก็บ 50 รายการล่าสุด)
///
/// # Arguments
///
/// * `root` - path เต็มของ vault
/// * `file` - path สัมพัทธ์ของไฟล์
///
/// # Returns
///
/// `Ok(())` หรือข้อความ error
///
/// # Examples
///
/// ```no_run
/// bl1z_core::state::add_recent("/notes".as_ref(), "a.md").unwrap();
/// ```
pub fn add_recent(root: &Path, file: &str) -> Result<(), String> {
    let path = crate::config::config_dir().join("recents.json");
    let mut all = list(&path)?;
    let entry = json!({"vault": root.to_string_lossy(), "path": file});
    all.retain(|e| *e != entry);
    all.insert(0, entry);
    all.truncate(50);
    save(&path, &Value::Array(all))
}

fn bookmark_path(root: &Path) -> PathBuf {
    root.join(".bl1z/bookmarks.json")
}

/// บุ๊กมาร์กของ vault
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
///
/// # Returns
///
/// รายการ object ที่มี `type`, ค่าเป้าหมาย และ `title` (ถ้าตั้ง)
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// assert!(bl1z_core::state::bookmarks(dir.path()).unwrap().is_empty());
/// ```
pub fn bookmarks(root: &Path) -> Result<Vec<Value>, String> {
    list(&bookmark_path(root))
}

/// เพิ่มบุ๊กมาร์ก (ซ้ำกับที่มีอยู่ = ไม่เพิ่ม)
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
/// * `entry` - object ของบุ๊กมาร์ก
///
/// # Returns
///
/// `Ok(())` หรือข้อความ error
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// let entry = serde_json::json!({"type": "url", "url": "https://example.com"});
/// bl1z_core::state::add_bookmark(dir.path(), entry.clone()).unwrap();
/// bl1z_core::state::add_bookmark(dir.path(), entry).unwrap();
/// assert_eq!(bl1z_core::state::bookmarks(dir.path()).unwrap().len(), 1);
/// ```
pub fn add_bookmark(root: &Path, entry: Value) -> Result<(), String> {
    let mut all = bookmarks(root)?;
    if all.contains(&entry) {
        return Ok(());
    }
    all.push(entry);
    save(&bookmark_path(root), &Value::Array(all))
}

fn icon_path(root: &Path) -> PathBuf {
    root.join(".bl1z/icons.json")
}

/// ไอคอนที่ผู้ใช้เลือกของแต่ละ path ใน vault
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
///
/// # Returns
///
/// path สัมพัทธ์ → ชื่อไอคอน
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// bl1z_core::state::set_icon(dir.path(), "a.md", Some("rocket")).unwrap();
/// assert_eq!(bl1z_core::state::icons(dir.path()).unwrap()["a.md"], "rocket");
/// bl1z_core::state::set_icon(dir.path(), "a.md", None).unwrap();
/// assert!(bl1z_core::state::icons(dir.path()).unwrap().is_empty());
/// ```
pub fn icons(root: &Path) -> Result<std::collections::BTreeMap<String, String>, String> {
    let path = icon_path(root);
    match load(&path)? {
        Value::Null => Ok(Default::default()),
        value => serde_json::from_value(value)
            .map_err(|error| format!("invalid {}: {error}", path.display())),
    }
}

/// ตั้งหรือลบ (`None`) ไอคอนของ path
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
/// * `item` - path สัมพัทธ์ของไฟล์หรือโฟลเดอร์
/// * `icon` - ชื่อไอคอน
///
/// # Returns
///
/// `Ok(())` หรือข้อความ error (ไฟล์เดิมเสีย = ไม่เขียนทับ)
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// bl1z_core::state::set_icon(dir.path(), "folder", Some("home")).unwrap();
/// ```
pub fn set_icon(root: &Path, item: &str, icon: Option<&str>) -> Result<(), String> {
    let mut all = icons(root)?;
    match icon {
        Some(name) => all.insert(item.to_owned(), name.to_owned()),
        None => all.remove(item),
    };
    save(&icon_path(root), &json!(all))
}
