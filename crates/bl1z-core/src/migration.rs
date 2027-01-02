use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_yaml::{Mapping, Value};

#[derive(Debug, PartialEq, Eq)]
pub struct MigrationReport {
    pub migrated: Vec<PathBuf>,
}

#[derive(Debug)]
pub enum MigrationError {
    Corrupt {
        path: PathBuf,
        reason: String,
    },
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl std::fmt::Display for MigrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Corrupt { path, reason } => {
                write!(f, "legacy input is corrupt ({}): {reason}", path.display())
            }
            Self::Io { path, source } => write!(
                f,
                "legacy migration I/O error ({}): {source}",
                path.display()
            ),
        }
    }
}

impl std::error::Error for MigrationError {}

#[derive(Debug, Clone)]
pub struct LegacyMigration {
    root: PathBuf,
}

impl LegacyMigration {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn migrate(&self) -> Result<MigrationReport, MigrationError> {
        self.adopt_legacy_dir()?;
        let mut migrated = Vec::new();
        for (source_name, destination_name) in [
            ("workspace-desktop.json", ".bl1z/workspace.json"),
            ("types.json", ".bl1z/types.json"),
            ("backlink.json", ".bl1z/backlinks.json"),
        ] {
            if self.copy_json_if_needed(source_name, destination_name)? {
                migrated.push(PathBuf::from(source_name));
            }
        }
        self.migrate_dashboard(&mut migrated)?;
        Ok(MigrationReport { migrated })
    }

    /// เปลี่ยนชื่อโฟลเดอร์ `.mylist` เดิมเป็น `.bl1z` (ไม่ตามลิงก์สัญลักษณ์ ไม่ทับของที่มีอยู่)
    fn adopt_legacy_dir(&self) -> Result<(), MigrationError> {
        let legacy = self.root.join(".mylist");
        let current = self.root.join(".bl1z");
        let is_real_dir = fs::symlink_metadata(&legacy).is_ok_and(|m| m.is_dir());
        if !is_real_dir || fs::symlink_metadata(&current).is_ok() {
            return Ok(());
        }
        fs::rename(&legacy, &current).map_err(|source| MigrationError::Io {
            path: PathBuf::from(".mylist"),
            source,
        })
    }

    fn copy_json_if_needed(
        &self,
        source_name: &str,
        destination_name: &str,
    ) -> Result<bool, MigrationError> {
        let source = self.root.join(source_name);
        if !source.is_file() {
            return Ok(false);
        }
        self.ensure_contained(&source, source_name)?;
        let raw = fs::read_to_string(&source).map_err(|source| MigrationError::Io {
            path: PathBuf::from(source_name),
            source,
        })?;
        serde_json::from_str::<serde_json::Value>(&raw).map_err(|source| {
            MigrationError::Corrupt {
                path: PathBuf::from(source_name),
                reason: source.to_string(),
            }
        })?;
        let destination = self.root.join(destination_name);
        self.ensure_contained(&destination, destination_name)?;
        if fs::symlink_metadata(&destination).is_ok() {
            self.remove_if_installed(&source, source_name, &destination, raw.as_bytes())?;
            return Ok(false);
        }
        self.atomic_write(&destination, destination_name, raw.as_bytes())?;
        self.remove_if_installed(&source, source_name, &destination, raw.as_bytes())?;
        Ok(true)
    }

    fn migrate_dashboard(&self, migrated: &mut Vec<PathBuf>) -> Result<(), MigrationError> {
        let source = self.root.join("dashboard.yaml");
        if !source.is_file() {
            return Ok(());
        }
        self.ensure_contained(&source, "dashboard.yaml")?;
        let raw = fs::read_to_string(&source).map_err(|source| MigrationError::Io {
            path: PathBuf::from("dashboard.yaml"),
            source,
        })?;
        let value: Value =
            serde_yaml::from_str(&raw).map_err(|source| MigrationError::Corrupt {
                path: PathBuf::from("dashboard.yaml"),
                reason: source.to_string(),
            })?;
        let destination = self.root.join(".bl1z/bases/dashboard.base.yaml");
        self.ensure_contained(&destination, ".bl1z/bases/dashboard.base.yaml")?;
        let normalized = normalize_dashboard(value).map_err(|reason| MigrationError::Corrupt {
            path: PathBuf::from("dashboard.yaml"),
            reason,
        })?;
        let output =
            serde_yaml::to_string(&normalized).map_err(|source| MigrationError::Corrupt {
                path: PathBuf::from("dashboard.yaml"),
                reason: source.to_string(),
            })?;
        if fs::symlink_metadata(&destination).is_ok() {
            return self.remove_if_installed(
                &source,
                "dashboard.yaml",
                &destination,
                output.as_bytes(),
            );
        }
        self.atomic_write(
            &destination,
            ".bl1z/bases/dashboard.base.yaml",
            output.as_bytes(),
        )?;
        self.remove_if_installed(&source, "dashboard.yaml", &destination, output.as_bytes())?;
        migrated.push(PathBuf::from("dashboard.yaml"));
        Ok(())
    }

    /// ลบต้นฉบับเก่าเฉพาะเมื่อปลายทางมีข้อมูลชุดเดียวกับที่ย้ายแล้ว ข้อมูลจึงอยู่ที่เดียว
    /// ปลายทางที่เป็นข้อมูลอื่น (เช่น มีคนเขียนแทรกระหว่างทาง) ไม่ทำให้ต้นฉบับหายไป
    fn remove_if_installed(
        &self,
        source: &Path,
        display: &str,
        destination: &Path,
        expected: &[u8],
    ) -> Result<(), MigrationError> {
        // เฉพาะไฟล์ปกติที่ขนาดเท่ากัน: symlink (รวมที่ชี้ไปต้นฉบับ) และ FIFO ไม่ถูกอ่านหรือลบทิ้ง
        let regular_and_same_size = fs::symlink_metadata(destination)
            .is_ok_and(|m| m.file_type().is_file() && m.len() == expected.len() as u64);
        if regular_and_same_size && fs::read(destination).is_ok_and(|bytes| bytes == expected) {
            fs::remove_file(source).map_err(|source| MigrationError::Io {
                path: PathBuf::from(display),
                source,
            })?;
        }
        Ok(())
    }

    fn ensure_contained(&self, path: &Path, display: &str) -> Result<(), MigrationError> {
        let root = fs::canonicalize(&self.root).map_err(|source| MigrationError::Io {
            path: self.root.clone(),
            source,
        })?;
        let mut existing = path;
        while fs::symlink_metadata(existing).is_err() {
            existing = existing.parent().ok_or_else(|| MigrationError::Corrupt {
                path: PathBuf::from(display),
                reason: "path has no existing parent inside vault".into(),
            })?;
        }
        let resolved = fs::canonicalize(existing).map_err(|source| MigrationError::Io {
            path: PathBuf::from(display),
            source,
        })?;
        if !resolved.starts_with(&root) {
            return Err(MigrationError::Corrupt {
                path: PathBuf::from(display),
                reason: "path resolves outside vault".into(),
            });
        }
        Ok(())
    }

    fn atomic_write(
        &self,
        destination: &Path,
        display: &str,
        contents: &[u8],
    ) -> Result<(), MigrationError> {
        let parent = destination
            .parent()
            .expect("canonical migration destination has parent");
        self.ensure_contained(parent, display)?;
        fs::create_dir_all(parent).map_err(|source| MigrationError::Io {
            path: PathBuf::from(display),
            source,
        })?;
        // path check ข้างบน pin directory handle ด้วย API แบบ portable นี้ไม่ได้ จึงเช็คซ้ำ
        // หลังสร้าง parent ที่ขาด เพื่อ reject symlink/การแทน parent ที่มีอยู่เมื่อสังเกตได้
        // การแก้ไขพร้อมกันหลังเช็คยังเป็นข้อจำกัดของแพลตฟอร์ม และไม่ถือว่า race-proof
        self.ensure_contained(parent, display)?;
        let file_name = destination
            .file_name()
            .expect("destination has file name")
            .to_string_lossy();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        let temp = parent.join(format!(
            ".{file_name}.migration-{}-{stamp}",
            std::process::id()
        ));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|source| MigrationError::Io {
                path: PathBuf::from(display),
                source,
            })?;
        file.write_all(contents)
            .and_then(|_| file.sync_all())
            .map_err(|source| MigrationError::Io {
                path: PathBuf::from(display),
                source,
            })?;
        let installed = install_no_replace(&temp, destination, contents).map_err(|source| {
            MigrationError::Io {
                path: PathBuf::from(display),
                source,
            }
        })?;
        if !installed {
            let _ = fs::remove_file(&temp);
            return Ok(());
        }
        #[cfg(unix)]
        fs::File::open(parent)
            .and_then(|dir| dir.sync_all())
            .map_err(|source| MigrationError::Io {
                path: PathBuf::from(display),
                source,
            })?;
        Ok(())
    }
}

#[cfg(unix)]
fn install_no_replace(
    temp: &Path,
    destination: &Path,
    _contents: &[u8],
) -> Result<bool, std::io::Error> {
    match fs::hard_link(temp, destination) {
        Ok(()) => {
            fs::remove_file(temp)?;
            Ok(true)
        }
        Err(source) if source.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(source) => Err(source),
    }
}

#[cfg(not(unix))]
fn install_no_replace(
    temp: &Path,
    destination: &Path,
    contents: &[u8],
) -> Result<bool, std::io::Error> {
    // Windows และ non-Unix ใช้ create_new เป็น primitive no-replace
    // fallback นี้รักษาปลายทางที่มีอยู่ แต่ไม่ใช่ atomic publish
    let mut destination_file = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
    {
        Ok(file) => file,
        Err(source) if source.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
        Err(source) => return Err(source),
    };
    destination_file.write_all(contents)?;
    destination_file.sync_all()?;
    fs::remove_file(temp)?;
    Ok(true)
}

pub fn migrate_legacy(root: impl AsRef<Path>) -> Result<MigrationReport, MigrationError> {
    LegacyMigration::new(root.as_ref()).migrate()
}

fn key(name: &str) -> Value {
    Value::String(name.into())
}

fn mapping(value: Value, name: &str) -> Result<Mapping, String> {
    match value {
        Value::Mapping(value) => Ok(value),
        _ => Err(format!("{name} must be a mapping")),
    }
}

fn normalize_dashboard(value: Value) -> Result<Value, String> {
    let mut root = mapping(value, "dashboard root")?;
    if let Some(properties) = root.remove(key("properties")) {
        root.insert(key("properties"), normalize_properties(properties)?);
    }
    if let Some(formulas) = root.remove(key("formulas")) {
        let formulas = mapping(formulas, "formulas")?;
        let properties = root
            .entry(key("properties"))
            .or_insert_with(|| Value::Mapping(Mapping::new()));
        let properties = match properties {
            Value::Mapping(properties) => properties,
            _ => return Err("properties must be a mapping".into()),
        };
        for (name, expression) in formulas {
            if properties.contains_key(&name) {
                return Err(format!("formula property name collision: {name:?}"));
            }
            let mut declaration = Mapping::new();
            declaration.insert(key("type"), Value::String("formula".into()));
            declaration.insert(key("expression"), expression);
            properties.insert(name, Value::Mapping(declaration));
        }
    }
    let filters = root.remove(key("filters"));
    let order = root.remove(key("order"));
    if filters.is_some() || order.is_some() {
        let query = root
            .entry(key("query"))
            .or_insert_with(|| Value::Mapping(Mapping::new()));
        let query = match query {
            Value::Mapping(query) => query,
            _ => return Err("query must be a mapping".into()),
        };
        if let Some(filters) = filters {
            query.insert(key("filter"), filters);
        }
        if let Some(order) = order {
            query.insert(key("sort"), order);
        }
    }
    if let Some(query) = root.get(key("query")) {
        if !matches!(query, Value::Mapping(_)) {
            return Err("query must be a mapping".into());
        }
    }
    if let Some(views) = root.remove(key("views")) {
        root.insert(key("views"), normalize_views(views)?);
    }
    Ok(Value::Mapping(root))
}

fn normalize_properties(value: Value) -> Result<Value, String> {
    let properties = mapping(value, "properties")?;
    let mut output = Mapping::new();
    for (property_key, value) in properties {
        let mut declaration = mapping(value, "property declaration")?;
        if let Some(display_name) = declaration.remove(key("displayName")) {
            declaration.insert(key("display_name"), display_name);
        }
        output.insert(property_key, Value::Mapping(declaration));
    }
    Ok(Value::Mapping(output))
}

fn normalize_views(value: Value) -> Result<Value, String> {
    let Value::Sequence(views) = value else {
        return Err("views must be a sequence".into());
    };
    views
        .into_iter()
        .map(normalize_view)
        .collect::<Result<Vec<_>, _>>()
        .map(Value::Sequence)
}

fn normalize_view(value: Value) -> Result<Value, String> {
    let mut view = mapping(value, "view")?;
    let kind = view
        .remove(key("type"))
        .or_else(|| view.get(key("kind")).cloned());
    if let Some(kind) = kind {
        let kind = match kind.as_str() {
            Some("cards") => Value::String("card".into()),
            Some("board") => Value::String("kanban".into()),
            _ => kind,
        };
        view.insert(key("kind"), kind);
    }
    if let Some(group_by) = view.remove(key("groupBy")) {
        view.insert(key("group_by"), group_by);
    }
    let order = view.remove(key("order"));
    let limit = view.remove(key("limit"));
    if order.is_some() || limit.is_some() {
        let query = view
            .entry(key("query"))
            .or_insert_with(|| Value::Mapping(Mapping::new()));
        let query = match query {
            Value::Mapping(query) => query,
            _ => return Err("view query must be a mapping".into()),
        };
        if let Some(order) = order {
            query.insert(key("sort"), order);
        }
        if let Some(limit) = limit {
            query.insert(key("limit"), limit);
        }
    }
    if let Some(query) = view.get(key("query")) {
        if !matches!(query, Value::Mapping(_)) {
            return Err("view query must be a mapping".into());
        }
    }
    Ok(Value::Mapping(view))
}
