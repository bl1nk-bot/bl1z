use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use thiserror::Error;

pub mod editor;
pub mod obsidian;

pub type Properties = BTreeMap<String, Value>;
pub type Result<T> = std::result::Result<T, BaseViewError>;

#[derive(Debug, Error)]
pub enum BaseViewError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("YAML error: {0}")]
    Yaml(#[from] serde_yaml::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),
    #[error("view not found: {0}")]
    ViewNotFound(String),
    #[error("invalid relative path: {0}")]
    InvalidPath(String),
    #[error("operation is only available for table views")]
    NotTableView,
}

/// ประเภทของ view ที่รองรับ
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewKind {
    Table,
    List,
    Card,
    #[serde(rename = "kanban")]
    Kanban,
    Dashboard,
    Feed,
}

/// คำจำกัดความของ view
///
/// `name` เป็นชื่อที่แสดงใน UI และไม่จำเป็นต้องตรงกับชื่อไฟล์ Base
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct View {
    pub name: String,
    pub kind: ViewKind,

    #[serde(default)]
    pub columns: Vec<String>,

    /// ใช้จัดกลุ่มสำหรับ Kanban และ Dashboard
    #[serde(default)]
    pub group_by: Option<String>,

    /// property ที่ใช้เป็นหัวข้อของรายการหรือการ์ด
    #[serde(default)]
    pub title_property: Option<String>,
}

/// ไฟล์ Base เก็บรายชื่อไฟล์และ views
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseConfig {
    #[serde(default)]
    pub files: Vec<String>,

    #[serde(default)]
    pub views: Vec<View>,
}

/// ข้อมูล Markdown หนึ่งไฟล์ที่อ่านจาก disk
#[derive(Debug, Clone)]
pub struct Record {
    pub path: String,
    pub properties: Properties,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TableRow {
    pub path: String,
    pub cells: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Card {
    pub path: String,
    pub title: String,
    pub properties: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FeedEntry {
    pub path: String,
    pub title: String,
    pub content: String,
    pub properties: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListItem {
    pub path: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Dashboard {
    pub total: usize,
    pub counts_by_value: BTreeMap<String, usize>,
}

/// ผลลัพธ์ที่ได้จากการ render view
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", content = "data", rename_all = "lowercase")]
pub enum RenderedView {
    Table {
        columns: Vec<String>,
        rows: Vec<TableRow>,
    },
    List {
        items: Vec<ListItem>,
    },
    Card {
        cards: Vec<Card>,
    },
    Kanban {
        group_by: String,
        columns: BTreeMap<String, Vec<Card>>,
    },
    Dashboard(Dashboard),
    Feed {
        entries: Vec<FeedEntry>,
    },
}

/// จัดการไฟล์ Base และเขียนการแก้ไขกลับไปยังไฟล์ Markdown จริง
pub struct BaseView {
    root: PathBuf,
    config_path: PathBuf,
    config: BaseConfig,
}

impl BaseView {
    /// เปิด Base โดยระบุโฟลเดอร์ vault และ path ของไฟล์ config
    ///
    /// `config_file` เป็น path สัมพัทธ์จาก `root` และไม่จำเป็นต้องตรงกับชื่อ view
    pub fn open(root: impl AsRef<Path>, config_file: impl AsRef<Path>) -> Result<Self> {
        let root = fs::canonicalize(root)?;
        let config_relative = config_file.as_ref();
        validate_relative_path(config_relative)?;

        let config_path = safe_path(&root, &config_relative.to_string_lossy())?;
        let config = if config_path.exists() {
            serde_json::from_slice(&fs::read(&config_path)?)?
        } else {
            BaseConfig::default()
        };

        Ok(Self {
            root,
            config_path,
            config,
        })
    }

    pub fn config(&self) -> &BaseConfig {
        &self.config
    }

    /// เพิ่มหรือแทนที่ view แล้วบันทึก config ลง disk
    pub fn set_view(&mut self, view: View) -> Result<()> {
        if let Some(existing) = self.config.views.iter_mut().find(|v| v.name == view.name) {
            *existing = view;
        } else {
            self.config.views.push(view);
        }
        self.save_config()
    }

    /// ตั้งรายการไฟล์ Markdown ของ Base แล้วบันทึก config
    pub fn set_files<I, S>(&mut self, files: I) -> Result<()>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let files: Vec<String> = files.into_iter().map(Into::into).collect();
        for path in &files {
            validate_relative_path(Path::new(path))?;
        }
        self.config.files = files;
        self.save_config()
    }

    pub fn save_config(&self) -> Result<()> {
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let bytes = serde_json::to_vec_pretty(&self.config)?;
        atomic_write(&self.config_path, &bytes)
    }

    /// อ่านไฟล์จาก disk ใหม่ทุกครั้ง เพื่อให้เห็นการแก้ไขจาก Base หรือภายนอก
    pub fn load_records(&self) -> Result<Vec<Record>> {
        self.config
            .files
            .iter()
            .map(|path| self.read_record(path))
            .collect()
    }

    /// อ่านไฟล์ Markdown หนึ่งไฟล์ รวม YAML frontmatter และเนื้อหา
    pub fn read_record(&self, relative_path: &str) -> Result<Record> {
        let path = safe_path(&self.root, relative_path)?;
        let source = fs::read_to_string(path)?;
        parse_markdown(relative_path.to_owned(), &source)
    }

    /// เปลี่ยน property และเขียน frontmatter กลับไปยังไฟล์จริงทันที
    pub fn set_property(&self, relative_path: &str, property: &str, value: Value) -> Result<()> {
        let mut record = self.read_record(relative_path)?;
        record.properties.insert(property.to_owned(), value);
        self.write_record(&record)
    }

    /// ลบ property จาก frontmatter ของไฟล์จริง
    pub fn remove_property(&self, relative_path: &str, property: &str) -> Result<()> {
        let mut record = self.read_record(relative_path)?;
        record.properties.remove(property);
        self.write_record(&record)
    }

    /// แก้เนื้อหา Markdown และเขียนกลับไปยังไฟล์จริงทันที
    pub fn set_content(&self, relative_path: &str, content: impl Into<String>) -> Result<()> {
        let mut record = self.read_record(relative_path)?;
        record.content = content.into();
        self.write_record(&record)
    }

    fn write_record(&self, record: &Record) -> Result<()> {
        let path = safe_path(&self.root, &record.path)?;
        let mut mapping = Mapping::new();

        for (key, value) in &record.properties {
            mapping.insert(Value::String(key.clone()), value.clone());
        }

        let yaml = serde_yaml::to_string(&Value::Mapping(mapping))?;
        let output = format!("---\n{}---\n{}", yaml, record.content);

        atomic_write(&path, output.as_bytes())?;
        Ok(())
    }

    /// Render view โดยอ่านข้อมูลล่าสุดจากไฟล์ต้นทาง
    pub fn render(&self, view_name: &str) -> Result<RenderedView> {
        let view = self
            .config
            .views
            .iter()
            .find(|view| view.name == view_name)
            .ok_or_else(|| BaseViewError::ViewNotFound(view_name.to_owned()))?;

        let records = self.load_records()?;
        let columns = resolve_columns(view, &records);

        match view.kind {
            ViewKind::Table => {
                let rows = records
                    .iter()
                    .map(|record| TableRow {
                        path: record.path.clone(),
                        cells: columns
                            .iter()
                            .map(|column| {
                                let value = record
                                    .properties
                                    .get(column)
                                    .map(value_to_string)
                                    .unwrap_or_default();
                                (column.clone(), value)
                            })
                            .collect(),
                    })
                    .collect();

                Ok(RenderedView::Table { columns, rows })
            }

            ViewKind::List => {
                let items = records
                    .iter()
                    .map(|record| ListItem {
                        path: record.path.clone(),
                        title: record_title(record, view),
                    })
                    .collect();

                Ok(RenderedView::List { items })
            }

            ViewKind::Card => {
                let cards = records
                    .iter()
                    .map(|record| make_card(record, view, &columns))
                    .collect();

                Ok(RenderedView::Card { cards })
            }

            ViewKind::Kanban => {
                let group_by = view.group_by.clone().unwrap_or_else(|| "status".to_owned());
                let mut groups: BTreeMap<String, Vec<Card>> = BTreeMap::new();

                for record in &records {
                    let key = record
                        .properties
                        .get(&group_by)
                        .map(value_to_string)
                        .filter(|value| !value.is_empty())
                        .unwrap_or_else(|| "ไม่ระบุ".to_owned());

                    groups
                        .entry(key)
                        .or_default()
                        .push(make_card(record, view, &columns));
                }

                Ok(RenderedView::Kanban {
                    group_by,
                    columns: groups,
                })
            }

            ViewKind::Dashboard => {
                let mut counts = BTreeMap::new();

                if let Some(property) = &view.group_by {
                    for record in &records {
                        let value = record
                            .properties
                            .get(property)
                            .map(value_to_string)
                            .filter(|value| !value.is_empty())
                            .unwrap_or_else(|| "ไม่ระบุ".to_owned());

                        *counts.entry(value).or_insert(0) += 1;
                    }
                }

                Ok(RenderedView::Dashboard(Dashboard {
                    total: records.len(),
                    counts_by_value: counts,
                }))
            }

            ViewKind::Feed => {
                let entries = records
                    .iter()
                    .map(|record| FeedEntry {
                        path: record.path.clone(),
                        title: record_title(record, view),
                        content: record.content.clone(),
                        properties: record
                            .properties
                            .iter()
                            .map(|(key, value)| (key.clone(), value_to_string(value)))
                            .collect(),
                    })
                    .collect();

                Ok(RenderedView::Feed { entries })
            }
        }
    }

    /// Export table view เป็น CSV โดยใช้ crate `csv` จัดการ quoting/escaping
    pub fn export_table_csv(&self, view_name: &str) -> Result<String> {
        let RenderedView::Table { columns, rows } = self.render(view_name)? else {
            return Err(BaseViewError::NotTableView);
        };

        let mut writer = csv::Writer::from_writer(Vec::new());

        let mut header = vec!["path".to_owned()];
        header.extend(columns.iter().cloned());
        writer.write_record(header.iter().map(|value| csv_safe(value)))?;

        for row in rows {
            let mut values = vec![row.path];
            values.extend(
                columns
                    .iter()
                    .map(|column| row.cells.get(column).cloned().unwrap_or_default()),
            );
            writer.write_record(values.iter().map(|value| csv_safe(value)))?;
        }

        let bytes = writer
            .into_inner()
            .map_err(|error| BaseViewError::Io(error.into_error()))?;

        String::from_utf8(bytes).map_err(|error| BaseViewError::InvalidPath(error.to_string()))
    }
}

fn parse_markdown(path: String, source: &str) -> Result<Record> {
    let rest = source
        .strip_prefix("---\n")
        .or_else(|| source.strip_prefix("---\r\n"));
    if let Some(rest) = rest {
        // A closing delimiter may sit at offset zero (empty frontmatter).
        let at_start = ["---\n", "---\r\n"]
            .iter()
            .find(|delimiter| rest.starts_with(**delimiter))
            .map(|delimiter| (0, *delimiter))
            .or_else(|| (rest == "---").then_some((0, "---")));
        let mut closing = at_start.or_else(|| {
            ["\n---\n", "\n---\r\n"]
                .iter()
                .filter_map(|delimiter| rest.find(delimiter).map(|index| (index, *delimiter)))
                .min_by_key(|(index, _)| *index)
        });
        if closing.is_none() && rest.ends_with("\n---") {
            closing = Some((rest.len() - 4, "\n---"));
        }
        if let Some((index, delimiter)) = closing {
            let yaml = &rest[..index];
            let body = &rest[index + delimiter.len()..];
            let parsed: Value = serde_yaml::from_str(yaml)?;
            let properties = match parsed {
                Value::Mapping(mapping) => {
                    let mut properties = Properties::new();
                    for (key, value) in mapping {
                        let Value::String(key) = key else {
                            return Err(BaseViewError::InvalidPath(
                                "frontmatter keys ต้องเป็น string".to_owned(),
                            ));
                        };
                        properties.insert(key, value);
                    }
                    properties
                }
                Value::Null => Properties::new(),
                _ => {
                    return Err(BaseViewError::InvalidPath(
                        "frontmatter ต้องเป็น YAML mapping".to_owned(),
                    ))
                }
            };

            return Ok(Record {
                path,
                properties,
                content: body.to_owned(),
            });
        }
    }

    Ok(Record {
        path,
        properties: Properties::new(),
        content: source.to_owned(),
    })
}

fn resolve_columns(view: &View, records: &[Record]) -> Vec<String> {
    if !view.columns.is_empty() {
        return view.columns.clone();
    }

    let mut columns = BTreeSet::new();
    for record in records {
        columns.extend(record.properties.keys().cloned());
    }
    columns.into_iter().collect()
}

fn make_card(record: &Record, view: &View, columns: &[String]) -> Card {
    let properties = columns
        .iter()
        .filter_map(|column| {
            record
                .properties
                .get(column)
                .map(|value| (column.clone(), value_to_string(value)))
        })
        .collect();

    Card {
        path: record.path.clone(),
        title: record_title(record, view),
        properties,
    }
}

fn record_title(record: &Record, view: &View) -> String {
    if let Some(property) = &view.title_property {
        if let Some(value) = record.properties.get(property) {
            let title = value_to_string(value);
            if !title.is_empty() {
                return title;
            }
        }
    }

    Path::new(&record.path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(&record.path)
        .to_owned()
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(value) => value.clone(),
        _ => serde_yaml::to_string(value)
            .unwrap_or_default()
            .trim()
            .to_owned(),
    }
}

fn validate_relative_path(path: &Path) -> Result<()> {
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_) | Component::CurDir))
    {
        return Err(BaseViewError::InvalidPath(path.display().to_string()));
    }
    Ok(())
}

fn safe_path(root: &Path, relative_path: &str) -> Result<PathBuf> {
    let relative = Path::new(relative_path);
    validate_relative_path(relative)?;
    let canonical_root = fs::canonicalize(root)?;
    let candidate = canonical_root.join(relative);
    let invalid = || BaseViewError::InvalidPath(relative_path.to_owned());
    // `symlink_metadata` does not follow links, so a dangling symlink is seen
    // as present and then rejected when it cannot be canonicalized.
    let resolved = match fs::symlink_metadata(&candidate) {
        Ok(_) => fs::canonicalize(&candidate).map_err(|_| invalid())?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            // Resolve the nearest existing ancestor, then re-append the
            // components that do not exist yet.
            let mut existing = candidate.as_path();
            let mut missing = Vec::new();
            loop {
                if fs::symlink_metadata(existing).is_ok() {
                    break;
                }
                missing.push(existing.file_name().ok_or_else(invalid)?);
                existing = existing.parent().ok_or_else(invalid)?;
            }
            let mut resolved = fs::canonicalize(existing).map_err(|_| invalid())?;
            resolved.extend(missing.iter().rev());
            resolved
        }
        Err(error) => return Err(error.into()),
    };
    if !resolved.starts_with(&canonical_root) {
        return Err(BaseViewError::InvalidPath(relative_path.to_owned()));
    }
    Ok(resolved)
}

fn csv_safe(value: &str) -> String {
    if matches!(value.as_bytes().first(), Some(b'=' | b'+' | b'-' | b'@')) {
        format!("'{}", value)
    } else {
        value.to_owned()
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| BaseViewError::InvalidPath(path.display().to_string()))?;
    fs::create_dir_all(parent)?;
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let name = path
        .file_name()
        .ok_or_else(|| BaseViewError::InvalidPath(path.display().to_string()))?
        .to_string_lossy();
    let temporary = parent.join(format!(".{name}.tmp-{suffix}"));
    if let Err(error) = write_new_private(&temporary, bytes) {
        let _ = fs::remove_file(&temporary);
        return Err(error.into());
    }
    let permissions = match fs::metadata(path) {
        Ok(metadata) => Some(metadata.permissions()),
        Err(_) => default_file_permissions(),
    };
    if let Some(permissions) = permissions {
        if let Err(error) = fs::set_permissions(&temporary, permissions) {
            let _ = fs::remove_file(&temporary);
            return Err(error.into());
        }
    }
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(error.into());
    }
    Ok(())
}

/// Exclusively create `path` with owner-only permissions, then write `bytes`.
fn write_new_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;

    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Permissions for newly created files (the previous `fs::write` default).
fn default_file_permissions() -> Option<fs::Permissions> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Some(fs::Permissions::from_mode(0o644))
    }
    #[cfg(not(unix))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frontmatter_and_body() {
        let record = parse_markdown(
            "notes/task.md".into(),
            "---\ntitle: Example\nstatus: Todo\n---\nSome content\n",
        )
        .unwrap();

        assert_eq!(
            record.properties.get("title"),
            Some(&Value::String("Example".into()))
        );
        assert_eq!(record.content, "Some content\n");
    }

    #[test]
    fn parses_empty_frontmatter() {
        for source in ["---\n---\nBody\n", "---\r\n---\r\nBody\n"] {
            let record = parse_markdown("a.md".into(), source).unwrap();
            assert!(record.properties.is_empty());
            assert_eq!(record.content, "Body\n");
        }
        let record = parse_markdown("a.md".into(), "---\n---").unwrap();
        assert!(record.properties.is_empty());
        assert_eq!(record.content, "");
    }

    #[test]
    fn set_property_keeps_body_for_empty_frontmatter() {
        for (name, source) in [
            ("lf.md", "---\n---\nBody\n"),
            ("crlf.md", "---\r\n---\r\nBody\n"),
            ("eof.md", "---\n---"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            fs::write(dir.path().join(name), source).unwrap();
            let base = BaseView::open(dir.path(), "base.json").unwrap();
            base.set_property(name, "status", Value::String("Todo".into()))
                .unwrap();
            let record = base.read_record(name).unwrap();
            let expected = source
                .trim_start_matches("---\r\n")
                .trim_start_matches("---\n")
                .trim_start_matches("---\r\n")
                .trim_start_matches("---\n")
                .trim_start_matches("---");
            assert_eq!(record.content, expected);
            assert_eq!(
                record.properties.get("status"),
                Some(&Value::String("Todo".into()))
            );
        }
    }

    #[test]
    fn resolves_config_under_missing_directory() {
        let dir = tempfile::tempdir().unwrap();
        let mut base = BaseView::open(dir.path(), "views/project.base.json").unwrap();
        base.set_files(Vec::<String>::new()).unwrap();
        assert!(dir.path().join("views/project.base.json").exists());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_dangling_and_escaping_symlinks() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path().join("nope"), dir.path().join("dangling"))
            .unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("escape")).unwrap();
        assert!(safe_path(dir.path(), "dangling").is_err());
        assert!(safe_path(dir.path(), "escape/new.md").is_err());
    }

    #[test]
    fn rejects_parent_path() {
        assert!(validate_relative_path(Path::new("../secret.md")).is_err());
    }
}
