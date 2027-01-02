//! Plugin store management for the bl1z CLI.
//!
//! Store layout: `<store>/<id>/plugin.yaml` + `<store>/state.json`
//! mapping each plugin id to `{ enabled, path }` (path may point outside
//! the store for `link`ed plugins). Default store: `~/.bl1z/plugins`,
//! overridable with `BL1Z_PLUGINS_DIR`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use bl1z::error::{ErrorKind, FormulaError};
use bl1z::load_json_plugin;

/// Sanitize plugin ID: only allow [A-Za-z0-9_-]+ (no path traversal).
pub fn sanitize_plugin_id(id: &str) -> Result<String, FormulaError> {
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(FormulaError::new(
            ErrorKind::PluginError,
            "E804",
            &format!("รหัสปลั๊กอินไม่ถูกต้อง: `{id}` (อนุญาตเฉพาะ A-Z a-z 0-9 _ -)"),
            None,
        ));
    }
    Ok(id.to_string())
}

#[derive(Serialize, Deserialize)]
pub struct PluginEntry {
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub path: String,
    #[serde(default)]
    pub managed: bool,
}

pub fn default_true() -> bool {
    true
}

/// ไฟล์ manifest ของปลั๊กอินในโฟลเดอร์
///
/// # Arguments
///
/// * `dir` - โฟลเดอร์ของปลั๊กอิน
///
/// # Returns
///
/// `<dir>/plugin.yaml`
///
/// # Examples
///
/// ```
/// let path = plugin::formula::manifest_in("/x".as_ref());
/// assert!(path.ends_with("plugin.yaml"));
/// ```
pub fn manifest_in(dir: &Path) -> PathBuf {
    dir.join("plugin.yaml")
}

pub fn is_managed_install(entry: &PluginEntry, store: &Path, id: &str) -> bool {
    let dir = store.join(id);
    // `plugin.json` คือที่รุ่นเก่าติดตั้งไว้ ยังต้องถอนได้
    entry.managed
        && (Path::new(&entry.path) == manifest_in(&dir)
            || Path::new(&entry.path) == dir.join("plugin.json"))
}

pub fn insert_scanned_plugin(
    state: &mut BTreeMap<String, PluginEntry>,
    id: &str,
    manifest: &Path,
) -> Result<(), FormulaError> {
    let safe_id = sanitize_plugin_id(id)?;
    // Same ownership rule as uninstall (`is_managed_install`): only a manifest
    // living in `<store>/<id>/` is managed; other layouts are tracked unmanaged
    // so uninstall never deletes a directory the id does not own.
    let canonical_layout = manifest
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name == std::ffi::OsStr::new(&safe_id));
    state.entry(safe_id).or_insert(PluginEntry {
        enabled: true,
        path: manifest.display().to_string(),
        managed: canonical_layout,
    });
    Ok(())
}

pub fn is_transient_store_dir(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with('.'))
}

pub fn cleanup_staging(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

/// Store root. `BL1Z_PLUGINS_DIR` overrides `~/.bl1z/plugins`.
pub fn store_dir() -> PathBuf {
    if let Ok(d) = std::env::var("BL1Z_PLUGINS_DIR") {
        return PathBuf::from(d);
    }
    // ponytail: HOME-only, no XDG_DATA_HOME; add when Linux desktop matters
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".bl1z").join("plugins")
}

pub fn state_path() -> PathBuf {
    store_dir().join("state.json")
}

pub fn load_state() -> Result<BTreeMap<String, PluginEntry>, FormulaError> {
    let p = state_path();
    if !p.exists() {
        return Ok(BTreeMap::new());
    }
    let text = fs::read_to_string(&p).map_err(io_err("อ่าน state.json"))?;
    serde_json::from_str(&text).map_err(|e| {
        FormulaError::new(
            ErrorKind::PluginError,
            "E805",
            &format!("state.json เสีย: {e} (ลบไฟล์ได้เพื่อรีเซ็ต)"),
            None,
        )
    })
}

pub fn save_state(state: &BTreeMap<String, PluginEntry>) -> Result<(), FormulaError> {
    fs::create_dir_all(store_dir()).map_err(io_err("สร้าง plugin store"))?;
    let text = serde_json::to_string_pretty(state).map_err(|e| {
        FormulaError::new(
            ErrorKind::PluginError,
            "E805",
            &format!("state.json เขียนไม่ได้: {e}"),
            None,
        )
    })?;
    let path = state_path();
    let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));
    if let Err(e) = fs::write(&tmp, text) {
        return Err(io_err("เขียน state.json")(e));
    }
    if let Err(e) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&tmp);
        return Err(io_err("แทนที่ state.json")(e));
    }
    Ok(())
}

pub fn io_err(what: &str) -> impl Fn(std::io::Error) -> FormulaError + '_ {
    move |e| {
        FormulaError::new(
            ErrorKind::PluginError,
            "E805",
            &format!("{what}: {e}"),
            None,
        )
    }
}

/// Manifest paths of all enabled plugins — used by eval/repl auto-load.
pub fn enabled_plugin_paths() -> Result<Vec<String>, FormulaError> {
    if restricted() {
        return Ok(Vec::new());
    }
    Ok(load_state()?
        .into_iter()
        .filter(|(_, e)| e.enabled)
        .map(|(_, e)| e.path)
        .collect())
}

/// โหมดจำกัดเปิดอยู่หรือไม่ (เปิดอยู่ = ไม่โหลดปลั๊กอินของผู้ใช้เลย)
///
/// # Arguments
///
/// ไม่มี
///
/// # Returns
///
/// `true` เมื่อมีไฟล์ `restricted` ในที่เก็บปลั๊กอิน
///
/// # Examples
///
/// ```
/// let _ = plugin::formula::restricted();
/// ```
pub fn restricted() -> bool {
    store_dir().join("restricted").exists()
}

/// ปลั๊กอินที่เปิดใช้อยู่และ manifest เป็นชนิด `kind`
///
/// # Arguments
///
/// * `kind` - ค่าของช่อง `kind`
///
/// # Returns
///
/// (id, โฟลเดอร์ของปลั๊กอิน); อ่านสถานะไม่ได้ = ว่าง
///
/// # Examples
///
/// ```
/// assert!(plugin::formula::enabled_of_kind("no-such-kind").is_empty());
/// ```
pub fn enabled_of_kind(kind: &str) -> Vec<(String, PathBuf)> {
    if restricted() {
        return Vec::new();
    }
    let Ok(state) = load_state() else {
        return Vec::new();
    };
    state
        .into_iter()
        .filter(|(_, entry)| entry.enabled)
        .filter_map(|(id, entry)| {
            let text = fs::read(&entry.path).ok()?;
            let value: serde_yaml::Value = serde_yaml::from_slice(&text).ok()?;
            (value["kind"].as_str() == Some(kind))
                .then(|| Some((id, Path::new(&entry.path).parent()?.to_path_buf())))?
        })
        .collect()
}

pub fn get<'a>(
    state: &'a BTreeMap<String, PluginEntry>,
    id: &str,
) -> Result<&'a PluginEntry, FormulaError> {
    state.get(id).ok_or_else(|| {
        FormulaError::new(
            ErrorKind::PluginError,
            "E806",
            &format!("ไม่มีปลั๊กอิน '{id}' — ดู `bl1z plugin list`"),
            None,
        )
    })
}

// ── subcommands ───────────────────────────────────────────────────────────

pub fn install_from(manifest_path: &Path, source: &str) -> Result<String, FormulaError> {
    let plugin = load_json_plugin(manifest_path.to_str().expect("path"))?;
    let store = store_dir();
    let dest_dir = store.join(sanitize_plugin_id(&plugin.id)?);
    let state = load_state()?;
    fs::create_dir_all(&store).map_err(io_err("สร้าง plugin store"))?;
    let nonce = format!(
        "{}.{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let staging_dir = store.join(format!(".{}.install.{nonce}", plugin.id));
    fs::create_dir(&staging_dir).map_err(io_err("สร้าง staging plugin dir"))?;

    let staged = (|| {
        // script อยู่โฟลเดอร์เดียวกับ plugin.yaml — ตัด '/plugin.yaml' ออก
        let base = source.trim_end_matches('/');
        let dir = base.strip_suffix("/plugin.yaml").unwrap_or(base);
        let files = plugin
            .files
            .iter()
            .chain((!plugin.script.is_empty()).then_some(&plugin.script));
        for file in files {
            if file.contains("..") || file.starts_with('/') {
                return Err(FormulaError::new(
                    ErrorKind::PluginError,
                    "E805",
                    &format!("เส้นทางไฟล์ปลั๊กอินไม่ถูกต้อง: `{file}`"),
                    None,
                ));
            }
            let file_dest = staging_dir.join(file);
            if !file_dest.starts_with(&staging_dir) {
                return Err(FormulaError::new(
                    ErrorKind::PluginError,
                    "E805",
                    &format!("เส้นทางไฟล์ปลั๊กอินอยู่นอกปลั๊กอิน: `{file}`"),
                    None,
                ));
            }
            if let Some(parent) = file_dest.parent()
                && let Err(e) = fs::create_dir_all(parent)
            {
                return Err(io_err("สร้างโฟลเดอร์ไฟล์ปลั๊กอิน")(
                    e,
                ));
            }
            let url = format!("{dir}/{file}");
            let ok = Command::new("curl")
                .args(["-fsSL", &url, "-o"])
                .arg(&file_dest)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !ok {
                return Err(FormulaError::new(
                    ErrorKind::PluginError,
                    "E803",
                    &format!("ดาวน์โหลดไฟล์ปลั๊กอิน '{url}' ไม่สำเร็จ"),
                    None,
                ));
            }
        }
        fs::copy(manifest_path, staging_dir.join("plugin.yaml"))
            .map_err(io_err("คัดลอก plugin.yaml"))?;
        Ok(())
    })();
    if let Err(e) = staged {
        cleanup_staging(&staging_dir);
        return Err(e);
    }

    let backup_dir = store.join(format!(".{}.backup.{nonce}", plugin.id));
    let had_existing = dest_dir.exists();
    if had_existing && let Err(e) = fs::rename(&dest_dir, &backup_dir) {
        cleanup_staging(&staging_dir);
        return Err(io_err("ย้ายปลั๊กอินเดิม")(
            e,
        ));
    }
    if let Err(e) = fs::rename(&staging_dir, &dest_dir) {
        if had_existing {
            let _ = fs::rename(&backup_dir, &dest_dir);
        }
        cleanup_staging(&staging_dir);
        return Err(io_err("ติดตั้งปลั๊กอิน")(e));
    }

    let mut state = state;
    state.insert(
        plugin.id.clone(),
        PluginEntry {
            enabled: true,
            path: dest_dir.join("plugin.yaml").display().to_string(),
            managed: true,
        },
    );
    if let Err(e) = save_state(&state) {
        let _ = fs::remove_dir_all(&dest_dir);
        if had_existing {
            let _ = fs::rename(&backup_dir, &dest_dir);
        }
        return Err(e);
    }
    if had_existing {
        let _ = fs::remove_dir_all(&backup_dir);
    }
    let _ = fs::remove_file(manifest_path);
    Ok(format!(
        "Installed {} v{} (id={}) จาก {source}",
        plugin.name, plugin.version, plugin.id
    ))
}

pub fn format_manifest(path: &Path, fix: bool) -> Result<(), FormulaError> {
    let original = fs::read_to_string(path).map_err(io_err("อ่าน manifest"))?;
    let mut value: serde_json::Value = serde_yaml::from_str(&original).map_err(|e| {
        FormulaError::new(
            ErrorKind::PluginError,
            "E802",
            &format!("manifest ไม่ถูกต้อง: {e}"),
            None,
        )
    })?;
    if fix && let serde_json::Value::Object(m) = &mut value {
        if m.get("id").is_none()
            && let Some(name) = m.get("name").and_then(|n| n.as_str())
        {
            let id = sanitize_plugin_id(name)?;
            m.insert("id".into(), serde_json::Value::String(id));
        }
        m.entry(String::from("description"))
            .or_insert(serde_json::Value::String(String::new()));
        m.entry(String::from("author"))
            .or_insert(serde_json::Value::String(String::new()));
    }
    let pretty = serde_yaml::to_string(&value).map_err(|e| {
        FormulaError::new(
            ErrorKind::PluginError,
            "E802",
            &format!("serialize ไม่ได้: {e}"),
            None,
        )
    })?;
    // validate ที่ไฟล์ชั่วคราวก่อน แล้วค่อย rename ทับ (atomic, กันข้อมูลหาย)
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, format!("{pretty}\n")).map_err(io_err("เขียน manifest ชั่วคราว"))?;
    if let Err(e) = load_json_plugin(tmp.to_str().expect("path")) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    fs::rename(&tmp, path).map_err(io_err("แทนที่ manifest"))?;
    let _ = original;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transient_directories_are_not_plugins() {
        assert!(is_transient_store_dir(Path::new(".demo.install.1")));
        assert!(is_transient_store_dir(Path::new(".demo.backup.1")));
        assert!(!is_transient_store_dir(Path::new("demo")));
    }

    #[test]
    fn linked_entries_are_never_managed_installs() {
        let store = Path::new("/tmp/bl1z-store");
        let path = store.join("demo").join("plugin.yaml");
        let managed = PluginEntry {
            enabled: true,
            path: path.display().to_string(),
            managed: true,
        };
        assert!(is_managed_install(&managed, store, "demo"));
        let linked = PluginEntry {
            managed: false,
            ..managed
        };
        assert!(!is_managed_install(&linked, store, "demo"));
    }

    #[test]
    fn scanned_plugin_ids_are_sanitized_and_marked_managed() {
        let mut state = BTreeMap::new();
        let manifest = Path::new("/tmp/bl1z-store/demo/plugin.yaml");

        insert_scanned_plugin(&mut state, "demo", manifest).unwrap();

        let entry = state.get("demo").unwrap();
        assert!(entry.managed);
        assert_eq!(entry.path, manifest.display().to_string());
    }

    #[test]
    fn scanned_manifest_in_mismatched_directory_is_not_managed() {
        let mut state = BTreeMap::new();
        let manifest = Path::new("/tmp/bl1z-store/other-dir/plugin.yaml");

        insert_scanned_plugin(&mut state, "demo", manifest).unwrap();

        let entry = state.get("demo").unwrap();
        assert!(!entry.managed);
        assert!(!is_managed_install(
            entry,
            Path::new("/tmp/bl1z-store"),
            "demo"
        ));
    }

    #[test]
    fn invalid_scanned_plugin_id_is_not_inserted() {
        let mut state = BTreeMap::new();
        let manifest = Path::new("/tmp/bl1z-store/demo/plugin.yaml");

        let err = insert_scanned_plugin(&mut state, "../outside", manifest).unwrap_err();

        assert_eq!(err.code, "E804");
        assert!(state.is_empty());
    }

    #[test]
    fn cleanup_staging_removes_manifest() {
        let path = std::env::temp_dir().join(format!(".bl1z-staging-test-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("plugin.yaml"), "{}").unwrap();
        cleanup_staging(&path);
        assert!(!path.exists());
    }
}
