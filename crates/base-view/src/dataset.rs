//! Dataset loader — สองรูปแบบแรก: Frontmatter ของ Markdown และ CSV/TSV
//!
//! loader คืนตารางกลาง (columns + rows) ให้ projection/renderer ใช้ต่อ
//! โดยไม่ผูกกับ GPUI และไม่รู้จัก `.base` schema

use chrono::{DateTime, SecondsFormat, Utc};
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum DatasetError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("YAML error: {0}")]
    Yaml(#[from] serde_yaml::Error),
    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),
    #[error("CSV record has more fields than headers: expected {expected}, got {actual}")]
    CsvMoreFields { expected: usize, actual: usize },
    #[error("CSV has duplicate header: {0}")]
    CsvDuplicateHeader(String),
    #[error("unsupported extension: {0}")]
    UnsupportedExtension(String),
    #[error("dataset path escapes dataset root: {0}")]
    PathOutsideRoot(PathBuf),
}

pub type Result<T> = std::result::Result<T, DatasetError>;

/// แถวหนึ่งของตาราง: path ต้นทาง + ค่าต่อคอลัมน์ (string สำหรับแสดงผล)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub path: String,
    pub cells: BTreeMap<String, String>,
}

/// ตารางกลางที่ renderer ใช้ได้ทันที
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
}

/// A filesystem-backed vault whose internal references are relative paths.
#[derive(Debug, Clone)]
pub struct Vault {
    root: PathBuf,
}

impl Vault {
    /// Create a vault rooted at a host-provided directory.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Return the host path supplied when the vault was created.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Load files referenced by relative vault paths.
    pub fn load(&self, files: &[PathBuf], order: &[String]) -> Result<Table> {
        let files = files
            .iter()
            .map(|path| normalize_relative_path(path))
            .collect::<Result<Vec<_>>>()?;
        load(&self.root, &files, order)
    }
}

/// รูปแบบข้อมูลที่ loader รองรับตอนนี้
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Frontmatter,
    Csv,
    Tsv,
}

impl Format {
    pub fn from_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "md" | "markdown" => Some(Self::Frontmatter),
            "csv" => Some(Self::Csv),
            "tsv" => Some(Self::Tsv),
            _ => None,
        }
    }
}

/// โหลด dataset จากหลายไฟล์แล้วรวมเป็นตารางเดียว
///
/// `order` คือคอลัมน์ที่ต้องการแสดงตามลำดับ (จาก `.base` view).
/// `order` ว่าง = ใช้คอลัมน์ทั้งหมดตามลำดับที่พบจาก headers/frontmatter
pub fn load(root: &Path, files: &[PathBuf], order: &[String]) -> Result<Table> {
    let mut rows = Vec::new();
    // คอลัมน์จากไฟล์ถูกเก็บตามลำดับที่พบ เพื่อใช้เมื่อ order ว่าง
    let mut discovered: Vec<String> = Vec::new();

    let root = fs::canonicalize(root)?;
    for relative in files {
        let relative = normalize_relative_path(relative)?;
        let path = resolve_within_root(&root, &relative)?;
        let Some(format) = Format::from_path(&path) else {
            return Err(DatasetError::UnsupportedExtension(
                path.display().to_string(),
            ));
        };
        let label = normalize(&relative);
        let (columns, loaded_rows) = match format {
            Format::Frontmatter => load_frontmatter(&path, &label)?,
            Format::Csv => load_delimited(&path, &label, b',')?,
            Format::Tsv => load_delimited(&path, &label, b'\t')?,
        };
        for column in columns {
            if !discovered.contains(&column) {
                discovered.push(column);
            }
        }
        rows.extend(loaded_rows);
    }

    let mut table = Table {
        columns: resolve_order(order, &discovered),
        rows,
    };
    enrich_inlinks(&root, &mut table)?;
    Ok(table)
}

/// อ่านไฟล์เดียวเป็นตาราง (เปิด `.csv`/`.tsv` ตรง ๆ)
pub fn load_single(path: &Path) -> Result<Table> {
    let label = path.to_string_lossy().replace('\\', "/");
    let Some(format) = Format::from_path(path) else {
        return Err(DatasetError::UnsupportedExtension(label));
    };
    let source_path = resolve_single_within_parent(path)?;
    let (columns, rows) = match format {
        Format::Frontmatter => load_frontmatter(&source_path, &label)?,
        Format::Csv => load_delimited(&source_path, &label, b',')?,
        Format::Tsv => load_delimited(&source_path, &label, b'\t')?,
    };
    Ok(Table { columns, rows })
}

fn resolve_within_root(root: &Path, relative: &Path) -> Result<PathBuf> {
    if relative.is_absolute()
        || relative
            .components()
            .any(|component| component == std::path::Component::ParentDir)
    {
        return Err(DatasetError::PathOutsideRoot(relative.to_path_buf()));
    }

    let path = root.join(relative);
    let canonical = fs::canonicalize(&path)?;
    if !canonical.starts_with(root) {
        return Err(DatasetError::PathOutsideRoot(relative.to_path_buf()));
    }
    Ok(canonical)
}

fn normalize_relative_path(relative: &Path) -> Result<PathBuf> {
    let normalized = relative.to_string_lossy().replace('\\', "/");
    let bytes = normalized.as_bytes();
    let windows_drive = bytes.len() >= 2 && bytes[1] == b':';
    if normalized.starts_with('/') || windows_drive {
        return Err(DatasetError::PathOutsideRoot(PathBuf::from(normalized)));
    }

    let path = PathBuf::from(&normalized);
    if path
        .components()
        .any(|component| component == std::path::Component::ParentDir)
    {
        return Err(DatasetError::PathOutsideRoot(path));
    }
    Ok(path)
}

fn resolve_single_within_parent(path: &Path) -> Result<PathBuf> {
    if path.is_relative()
        && path
            .components()
            .any(|component| component == std::path::Component::ParentDir)
    {
        return Err(DatasetError::PathOutsideRoot(path.to_path_buf()));
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let root = fs::canonicalize(parent)?;
    let canonical = fs::canonicalize(path)?;
    if !canonical.starts_with(root) {
        return Err(DatasetError::PathOutsideRoot(path.to_path_buf()));
    }
    Ok(canonical)
}

fn resolve_order(order: &[String], discovered: &[String]) -> Vec<String> {
    if order.is_empty() {
        return discovered.to_vec();
    }
    order.to_vec()
}

/// Markdown: YAML frontmatter เป็น property, เติม `file.*` ให้ด้วย
fn load_frontmatter(path: &Path, label: &str) -> Result<(Vec<String>, Vec<Row>)> {
    let source = fs::read_to_string(path)?;
    let mut cells = file_properties(path, label, &source);

    if let Some(frontmatter) = extract_frontmatter(&source)? {
        for (key, value) in frontmatter {
            if !key.starts_with("file.") {
                if key == "tags" {
                    let (tags, etags) = tags_from_value(&value);
                    cells.insert("file.tags".to_owned(), join_values(&tags));
                    cells.insert("file.etags".to_owned(), join_values(&etags));
                }
                cells.insert(key, value_to_string(&value));
            }
        }
    }

    let mut columns: Vec<String> = cells.keys().cloned().collect();
    columns.sort();
    Ok((
        columns,
        vec![Row {
            path: label.to_owned(),
            cells,
        }],
    ))
}

/// frontmatter อยู่ระหว่างบรรทัด `---` คู่แรก; ไม่มี = ไม่มี property
fn extract_frontmatter(source: &str) -> Result<Option<BTreeMap<String, Value>>> {
    let mut lines = source.lines();
    if !lines.next().is_some_and(|line| line.trim_end() == "---") {
        return Ok(None);
    }

    let mut yaml = String::new();
    for line in lines {
        if line.trim_end() == "---" {
            if yaml.trim().is_empty() {
                return Ok(None);
            }
            let parsed: Value = serde_yaml::from_str(&yaml)?;
            let Value::Mapping(mapping) = parsed else {
                return Ok(None);
            };
            let mut out = BTreeMap::new();
            for (key, value) in mapping {
                if let Value::String(key) = key {
                    out.insert(key, value);
                }
            }
            return Ok(Some(out));
        }
        yaml.push_str(line);
        yaml.push('\n');
    }
    Ok(None)
}

/// CSV/TSV: header เป็นชื่อคอลัมน์, ทุกแถวเป็น string
fn load_delimited(path: &Path, label: &str, delimiter: u8) -> Result<(Vec<String>, Vec<Row>)> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .from_path(path)?;
    let headers: Vec<String> = reader.headers()?.iter().map(str::to_owned).collect();
    let mut seen_headers = BTreeSet::new();
    for header in &headers {
        if !seen_headers.insert(header) {
            return Err(DatasetError::CsvDuplicateHeader(header.clone()));
        }
    }

    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() > headers.len() {
            return Err(DatasetError::CsvMoreFields {
                expected: headers.len(),
                actual: record.len(),
            });
        }
        let mut cells = file_properties(path, label, "");
        for (column, value) in headers.iter().zip(record.iter()) {
            cells.insert(column.clone(), value.to_owned());
        }
        rows.push(Row {
            path: format!("{label}#{}", index + 1),
            cells,
        });
    }

    Ok((headers, rows))
}

/// Automatic file properties ที่คำนวณจาก path, filesystem metadata และเนื้อหาไฟล์
fn file_properties(path: &Path, label: &str, source: &str) -> BTreeMap<String, String> {
    let label_path = Path::new(label);
    let mut cells = BTreeMap::new();
    cells.insert(
        "file.name".to_owned(),
        label_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(label)
            .to_owned(),
    );
    cells.insert(
        "file.basename".to_owned(),
        label_path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or(label)
            .to_owned(),
    );
    cells.insert("file.path".to_owned(), label.to_owned());
    cells.insert(
        "file.ext".to_owned(),
        label_path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_owned(),
    );
    cells.insert(
        "file.folder".to_owned(),
        normalize(label_path.parent().unwrap_or(Path::new(""))),
    );
    let metadata = fs::metadata(path).ok();
    cells.insert(
        "file.size".to_owned(),
        metadata
            .as_ref()
            .map(|metadata| metadata.len().to_string())
            .unwrap_or_default(),
    );
    cells.insert(
        "file.ctime".to_owned(),
        metadata
            .as_ref()
            .and_then(|metadata| metadata.created().ok())
            .map(rfc3339_time)
            .unwrap_or_default(),
    );
    cells.insert(
        "file.mtime".to_owned(),
        metadata
            .as_ref()
            .and_then(|metadata| metadata.modified().ok())
            .map(rfc3339_time)
            .unwrap_or_default(),
    );
    cells.insert("file.day".to_owned(), file_day(label_path));

    let (tags, etags) = extract_tags(source);
    cells.insert("file.tags".to_owned(), tags.join(", "));
    cells.insert("file.etags".to_owned(), etags.join(", "));
    let (outlinks, embeds) = extract_links(source);
    cells.insert("file.outlinks".to_owned(), outlinks.join(", "));
    cells.insert("file.embeds".to_owned(), embeds.join(", "));
    cells.insert("file.inlinks".to_owned(), String::new());
    cells
}

fn rfc3339_time(time: std::time::SystemTime) -> String {
    DateTime::<Utc>::from(time).to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn file_day(path: &Path) -> String {
    let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
        return String::new();
    };
    let bytes = stem.as_bytes();
    if bytes.len() >= 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        stem[..10].to_owned()
    } else {
        String::new()
    }
}

fn extract_tags(source: &str) -> (Vec<String>, Vec<String>) {
    let mut tags = Vec::new();
    let source = strip_wikilinks(source);
    for word in source.split_whitespace() {
        let Some(start) = word.find('#') else {
            continue;
        };
        let tag = word[start..]
            .trim_matches(|character: char| {
                !character.is_ascii_alphanumeric()
                    && character != '#'
                    && character != '_'
                    && character != '-'
            })
            .to_owned();
        if tag.len() > 1
            && tag[1..].chars().all(|character| {
                character.is_alphanumeric()
                    || character == '_'
                    || character == '-'
                    || character == '/'
            })
            && !tags.contains(&tag)
        {
            tags.push(tag);
        }
    }
    let etags = tags.iter().map(|tag| tag[1..].to_owned()).collect();
    (tags, etags)
}

fn strip_wikilinks(source: &str) -> String {
    let mut result = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = rest.find("[[") {
        result.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else {
            result.push_str(rest);
            return result;
        };
        result.push_str("  ");
        rest = &after[end + 2..];
    }
    result.push_str(rest);
    result
}

fn tags_from_value(value: &Value) -> (Vec<String>, Vec<String>) {
    let values = match value {
        Value::Sequence(values) => values.iter().map(value_to_string).collect(),
        Value::String(value) => vec![value.clone()],
        _ => vec![value_to_string(value)],
    };
    let tags = values
        .into_iter()
        .map(|value| {
            if value.starts_with('#') {
                value
            } else {
                format!("#{value}")
            }
        })
        .filter(|value| value.len() > 1)
        .collect::<Vec<_>>();
    let etags = tags.iter().map(|tag| tag[1..].to_owned()).collect();
    (tags, etags)
}

fn join_values(values: &[String]) -> String {
    values.join(", ")
}

fn extract_links(source: &str) -> (Vec<String>, Vec<String>) {
    let mut links = Vec::new();
    let mut embeds = Vec::new();
    let mut rest = source;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else { break };
        let target = after[..end]
            .split('|')
            .next()
            .unwrap_or_default()
            .split('#')
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned();
        if !target.is_empty() {
            if start > 0 && rest.as_bytes()[start - 1] == b'!' {
                if !embeds.contains(&target) {
                    embeds.push(target);
                }
            } else if !links.contains(&target) {
                links.push(target);
            }
        }
        rest = &after[end + 2..];
    }
    (links, embeds)
}

fn enrich_inlinks(root: &Path, table: &mut Table) -> Result<()> {
    let mut index: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let sources = collect_markdown(root)?;
    for source in sources {
        let source_path = root.join(&source);
        let contents = fs::read_to_string(&source_path)?;
        let (links, _) = extract_links(&contents);
        for target in links {
            let target = normalize_link_target(&target);
            let entry = index.entry(target).or_default();
            let source = normalize(&source);
            if !entry.contains(&source) {
                entry.push(source);
            }
        }
    }
    for row in &mut table.rows {
        let row_path = row.path.split('#').next().unwrap_or(&row.path);
        let target = normalize_link_target(row_path);
        let sources = index.get(&target).cloned().or_else(|| {
            Path::new(row_path)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(|stem| index.get(&normalize_link_target(stem)).cloned())
        });
        if let Some(sources) = sources {
            row.cells
                .insert("file.inlinks".to_owned(), sources.join(", "));
        }
    }
    Ok(())
}

fn normalize_link_target(target: &str) -> String {
    let target = target.replace('\\', "/");
    let path = Path::new(&target);
    if path.extension().is_none() {
        format!("{target}.md")
    } else {
        target
    }
}

fn normalize(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(value) => value.clone(),
        Value::Bool(value) => value.to_string(),
        Value::Number(number) => number.to_string(),
        other => serde_yaml::to_string(other)
            .unwrap_or_default()
            .trim()
            .to_owned(),
    }
}

/// เก็บไฟล์ Markdown ทั้งหมดใต้ `root` (ข้ามโฟลเดอร์ที่ขึ้นต้นด้วย `.`)
pub fn collect_markdown(root: &Path) -> Result<Vec<PathBuf>> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let file_type = entry.file_type()?;
            if file_type.is_dir() {
                if !name.starts_with('.') {
                    walk(&path, base, out)?;
                }
            } else if !file_type.is_symlink()
                && Format::from_path(&path) == Some(Format::Frontmatter)
            {
                if let Ok(relative) = path.strip_prefix(base) {
                    out.push(relative.to_path_buf());
                }
            }
        }
        Ok(())
    }

    let mut out = Vec::new();
    walk(root, root, &mut out)?;
    out.sort();
    Ok(out)
}
