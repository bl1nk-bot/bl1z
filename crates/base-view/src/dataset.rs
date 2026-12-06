//! Dataset loader — สองรูปแบบแรก: Frontmatter ของ Markdown และ CSV/TSV
//!
//! loader คืนตารางกลาง (columns + rows) ให้ projection/renderer ใช้ต่อ
//! โดยไม่ผูกกับ GPUI และไม่รู้จัก `.base` schema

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
/// `order` คือคอลัมน์ที่ต้องการตามลำดับ (จาก `.base` view); คอลัมน์ที่เหลือ
/// ถูกต่อท้าย. `order` ว่าง = ใช้คอลัมน์ทั้งหมดตามลำดับที่พบจาก headers/frontmatter
pub fn load(root: &Path, files: &[PathBuf], order: &[String]) -> Result<Table> {
    let mut rows = Vec::new();
    // คอลัมน์จากไฟล์มาก่อน (เรียงตามลำดับจริง) แล้วค่อยเติมที่เหลือ
    let mut discovered: Vec<String> = Vec::new();

    let root = fs::canonicalize(root)?;
    for relative in files {
        let path = resolve_within_root(&root, relative)?;
        let Some(format) = Format::from_path(&path) else {
            return Err(DatasetError::UnsupportedExtension(
                path.display().to_string(),
            ));
        };
        let label = normalize(relative);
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

    Ok(Table {
        columns: resolve_order(order, &discovered),
        rows,
    })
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
    let mut columns = order.to_vec();
    for column in discovered {
        if !columns.contains(column) {
            columns.push(column.clone());
        }
    }
    columns
}

/// Markdown: YAML frontmatter เป็น property, เติม `file.*` ให้ด้วย
fn load_frontmatter(path: &Path, label: &str) -> Result<(Vec<String>, Vec<Row>)> {
    let source = fs::read_to_string(path)?;
    let mut cells = file_properties(label);

    if let Some(frontmatter) = extract_frontmatter(&source)? {
        for (key, value) in frontmatter {
            if !key.starts_with("file.") {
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
        let mut cells = file_properties(label);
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

/// file properties ขั้นต้นตามสเปก Obsidian
fn file_properties(label: &str) -> BTreeMap<String, String> {
    let path = Path::new(label);
    let mut cells = BTreeMap::new();
    cells.insert(
        "file.name".to_owned(),
        path.file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or(label)
            .to_owned(),
    );
    cells.insert(
        "file.basename".to_owned(),
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(label)
            .to_owned(),
    );
    cells.insert("file.path".to_owned(), label.to_owned());
    cells.insert(
        "file.ext".to_owned(),
        path.extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_owned(),
    );
    cells.insert(
        "file.folder".to_owned(),
        normalize(path.parent().unwrap_or(Path::new(""))),
    );
    cells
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
