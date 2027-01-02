//! Dataset loader — สองรูปแบบแรก: Frontmatter ของ Markdown และ CSV/TSV
//!
//! loader คืนตารางกลาง (columns + rows) ให้ projection/renderer ใช้ต่อ
//! โดยไม่ผูกกับ GPUI และไม่รู้จัก `.base` schema

use chrono::{DateTime, Local};
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// ตัวคั่นของ list ที่ loader เก็บเป็นข้อความในช่องเดียว (ต้องตรงกับตอน split/join ทุกที่)
pub(crate) const LIST_SEPARATOR: &str = ", ";

/// จำนวนส่วนที่คั่นด้วย [`LIST_SEPARATOR`] ที่ยอมให้รวมกลับเป็นชื่อเดียว (ชื่อไฟล์ที่มี ", ")
const MAX_JOINED_PARTS: usize = 4;

/// ชื่อที่ `find` รู้จักในรายการ `parts` (ข้อความเดิมที่ตัดด้วย [`LIST_SEPARATOR`]) ตามลำดับ
///
/// ชื่อไฟล์เองมี ", " ได้ (`my, cover.png`) จึงลองรวมส่วนที่ติดกัน (ยาวสุดก่อน ไม่เกิน
/// [`MAX_JOINED_PARTS`] ส่วน) เป็นชื่อเดียวก่อนลองทีละส่วน ส่วนที่ใช้ไปแล้วไม่นับซ้ำ
/// เรียก `find` เท่าที่ผู้ใช้ดึงผลไปใช้
pub(crate) fn joined_matches<'a, T: 'a>(
    parts: &'a [&'a str],
    mut find: impl FnMut(&str) -> Option<T> + 'a,
) -> impl Iterator<Item = T> + 'a {
    let mut start = 0;
    std::iter::from_fn(move || {
        while start < parts.len() {
            let last = parts.len().min(start + MAX_JOINED_PARTS);
            for end in (start..last).rev() {
                if let Some(found) = find(parts[start..=end].join(LIST_SEPARATOR).trim()) {
                    start = end + 1;
                    return Some(found);
                }
            }
            start += 1;
        }
        None
    })
}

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

    /// โหลดไฟล์เดียวโดยใช้ vault root นี้ค้น backlink (`/path` และ `../` นับจาก root)
    pub fn load_single(&self, path: &Path) -> Result<Table> {
        // ตรวจนามสกุลก่อน canonicalize เพื่อให้ path ที่ไม่มีอยู่คืน UnsupportedExtension
        if Format::from_path(path).is_none() {
            return Err(DatasetError::UnsupportedExtension(
                path.to_string_lossy().into_owned(),
            ));
        }
        let root = fs::canonicalize(&self.root)?;
        let source = fs::canonicalize(path)?;
        if !source.starts_with(&root) {
            return Err(DatasetError::PathOutsideRoot(path.to_path_buf()));
        }
        // ใช้ path ของผู้เรียกเป็น label ของแถว; canonical ใช้เฉพาะตรวจขอบเขต root
        load_single_with_root(&root, path)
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
    load_into(root, files, order, None)
}

/// เหมือน [`load`] แต่ `skipped` มีค่า = ข้ามไฟล์ที่อ่านไม่ได้แล้วจดชื่อไว้ แทนการล้มทั้งตาราง
pub(crate) fn load_into(
    root: &Path,
    files: &[PathBuf],
    order: &[String],
    mut skipped: Option<&mut Vec<String>>,
) -> Result<Table> {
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
        let loaded = match format {
            Format::Frontmatter => load_frontmatter(&path, &label),
            Format::Csv => load_delimited(&path, &label, b','),
            Format::Tsv => load_delimited(&path, &label, b'\t'),
        };
        let (columns, loaded_rows) = match (loaded, skipped.as_deref_mut()) {
            (Ok(loaded), _) => loaded,
            (Err(_), Some(skipped)) => {
                skipped.push(label);
                continue;
            }
            (Err(error), None) => return Err(error),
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
///
/// ไม่มี vault root ที่รู้ล่วงหน้า จึงใช้โฟลเดอร์แม่ของไฟล์เป็น root สำหรับ inlink;
/// ใช้ [`Vault::load_single`] เมื่อรู้ root จริงเพื่อให้ `/path` และ `../` ถูกต้อง
pub fn load_single(path: &Path) -> Result<Table> {
    // ตรวจนามสกุลก่อน canonicalize เพื่อให้ path ที่ไม่มีอยู่คืน UnsupportedExtension
    if Format::from_path(path).is_none() {
        return Err(DatasetError::UnsupportedExtension(
            path.to_string_lossy().into_owned(),
        ));
    }
    let source_path = resolve_single_within_parent(path)?;
    let parent = source_path.parent().unwrap_or(Path::new("."));
    load_single_with_root(parent, path)
}

fn load_single_with_root(root: &Path, path: &Path) -> Result<Table> {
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
    let mut table = Table { columns, rows };
    enrich_inlinks(root, &mut table)?;
    Ok(table)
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

pub(crate) fn resolve_order(order: &[String], discovered: &[String]) -> Vec<String> {
    if order.is_empty() {
        return discovered.to_vec();
    }
    // `note.status` แบบ Obsidian คือคอลัมน์ `status`
    order
        .iter()
        .map(|name| crate::project::note_property(name).to_owned())
        .collect()
}

/// Markdown: YAML frontmatter เป็น property, เติม `file.*` ให้ด้วย
///
/// Tags = frontmatter `tags` รวมกับ #tags ในเนื้อหา (ไม่ซ้ำ) และ links/embeds
/// นับจากเนื้อหาเท่านั้น
fn load_frontmatter(path: &Path, label: &str) -> Result<(Vec<String>, Vec<Row>)> {
    let source = fs::read_to_string(path)?;
    let (yaml, body) = split_frontmatter(&source);
    let frontmatter = match yaml {
        Some(yaml) => parse_frontmatter(yaml)?,
        None => BTreeMap::new(),
    };
    let mut cells = file_properties(path, label, body);

    for (key, value) in &frontmatter {
        if key.starts_with("file.") {
            continue;
        }
        if key == "tags" {
            let (tags, _) = tags_from_value(value);
            merge_tags(&mut cells, &tags);
        }
        cells.insert(key.clone(), value_to_string(value));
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

fn parse_frontmatter(yaml: &str) -> Result<BTreeMap<String, Value>> {
    let parsed = bounded_yaml(yaml)?;
    let Value::Mapping(mapping) = parsed else {
        return Ok(BTreeMap::new());
    };
    let mut out = BTreeMap::new();
    for (key, value) in mapping {
        if let Value::String(key) = key {
            out.insert(key, value);
        }
    }
    Ok(out)
}

/// อ่าน YAML โดยจำกัดจำนวนค่าที่สร้างได้ไม่เกินความยาวข้อความ (บวกเผื่อเล็กน้อย)
///
/// YAML ที่ไม่มี alias สร้างค่าได้ไม่เกินจำนวนตัวอักษร แต่ alias (`*a`) เล่นค่าที่ตั้งชื่อไว้ซ้ำได้
/// ข้อความไม่กี่ KB จึงขยายเป็นค่านับล้านจนหน่วยความจำหมด (YAML bomb) การนับทุกค่าที่สร้าง
/// รวมที่มาจาก alias ทำให้หยุดทันทีที่เกิน ส่วน alias ที่ใช้ซ้ำนิดหน่อยยังอ่านได้ตามปกติ
fn bounded_yaml(yaml: &str) -> std::result::Result<Value, serde_yaml::Error> {
    use serde::de::DeserializeSeed;
    let budget = std::cell::Cell::new(
        yaml.len()
            .saturating_mul(YAML_MAX_GROWTH)
            .saturating_add(YAML_ALIAS_ALLOWANCE),
    );
    Budgeted(&budget).deserialize(serde_yaml::Deserializer::from_str(yaml))
}

/// จำนวนค่าที่ alias ขยายเพิ่มได้เกินความยาวข้อความ
const YAML_ALIAS_ALLOWANCE: usize = 10_000;

/// ค่าที่อ่านได้ยาวรวมกันได้กี่เท่าของข้อความ frontmatter
/// พอให้ใช้ alias ซ้ำข้อความยาวได้ไม่กี่ครั้ง แต่กัน alias ข้อความยาวซ้ำเป็นพันครั้ง
const YAML_MAX_GROWTH: usize = 4;

/// ตัวอ่านค่า YAML ที่หักงบตามขนาดของค่าที่สร้าง (ข้อความหักตามความยาว ค่าอื่นหักหนึ่งหน่วย)
/// หมดงบแล้วหยุดพร้อมเหตุผล
#[derive(Clone, Copy)]
struct Budgeted<'a>(&'a std::cell::Cell<usize>);

impl Budgeted<'_> {
    fn spend<E: serde::de::Error>(self) -> std::result::Result<(), E> {
        self.spend_units(1)
    }

    fn spend_units<E: serde::de::Error>(self, units: usize) -> std::result::Result<(), E> {
        let units = units.max(1);
        let left = self.0.get();
        if left < units {
            self.0.set(0);
            return Err(E::custom(
                "frontmatter ขยายเกินขนาดที่ยอม (alias ซ้อนกันมากเกินไป)",
            ));
        }
        self.0.set(left - units);
        Ok(())
    }
}

impl<'de> serde::de::DeserializeSeed<'de> for Budgeted<'_> {
    type Value = Value;

    fn deserialize<D: serde::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> std::result::Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> serde::de::Visitor<'de> for Budgeted<'_> {
    type Value = Value;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("ค่า YAML")
    }

    fn visit_bool<E: serde::de::Error>(self, value: bool) -> std::result::Result<Value, E> {
        self.spend()?;
        Ok(Value::Bool(value))
    }

    fn visit_i64<E: serde::de::Error>(self, value: i64) -> std::result::Result<Value, E> {
        self.spend()?;
        Ok(Value::Number(value.into()))
    }

    fn visit_u64<E: serde::de::Error>(self, value: u64) -> std::result::Result<Value, E> {
        self.spend()?;
        Ok(Value::Number(value.into()))
    }

    fn visit_f64<E: serde::de::Error>(self, value: f64) -> std::result::Result<Value, E> {
        self.spend()?;
        Ok(Value::Number(value.into()))
    }

    fn visit_str<E: serde::de::Error>(self, value: &str) -> std::result::Result<Value, E> {
        self.spend_units(value.len())?;
        Ok(Value::String(value.to_owned()))
    }

    fn visit_string<E: serde::de::Error>(self, value: String) -> std::result::Result<Value, E> {
        self.spend_units(value.len())?;
        Ok(Value::String(value))
    }

    fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<Value, E> {
        self.spend()?;
        Ok(Value::Null)
    }

    fn visit_none<E: serde::de::Error>(self) -> std::result::Result<Value, E> {
        self.visit_unit()
    }

    fn visit_some<D: serde::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> std::result::Result<Value, D::Error> {
        serde::de::DeserializeSeed::deserialize(self, deserializer)
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(
        self,
        mut items: A,
    ) -> std::result::Result<Value, A::Error> {
        self.spend()?;
        let mut out = Vec::new();
        while let Some(item) = items.next_element_seed(self)? {
            out.push(item);
        }
        Ok(Value::Sequence(out))
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(
        self,
        mut entries: A,
    ) -> std::result::Result<Value, A::Error> {
        self.spend()?;
        let mut out = serde_yaml::Mapping::new();
        while let Some(key) = entries.next_key_seed(self)? {
            let value = entries.next_value_seed(self)?;
            // คีย์ซ้ำเป็น YAML ที่ผิด (serde_yaml::from_str ก็ปฏิเสธ) ไม่เงียบเก็บค่าหลังสุด
            if out.insert(key, value).is_some() {
                return Err(serde::de::Error::custom("frontmatter มีคีย์ซ้ำ"));
            }
        }
        Ok(Value::Mapping(out))
    }

    fn visit_enum<A: serde::de::EnumAccess<'de>>(
        self,
        data: A,
    ) -> std::result::Result<Value, A::Error> {
        use serde::de::VariantAccess;
        // ค่าที่มี tag (`!name value`)
        self.spend()?;
        let (tag, contents): (String, _) = data.variant()?;
        let value = contents.newtype_variant_seed(self)?;
        Ok(Value::Tagged(Box::new(serde_yaml::value::TaggedValue {
            tag: serde_yaml::value::Tag::new(tag),
            value,
        })))
    }
}

/// Split a Markdown document into its YAML frontmatter (between the first two
/// `---` lines) and the remaining body.
fn split_frontmatter(source: &str) -> (Option<&str>, &str) {
    let mut position = 0;
    let mut yaml_start = None;
    for line in source.split_inclusive('\n') {
        if line.trim_end_matches(['\n', '\r']).trim_end() == "---" {
            match yaml_start {
                None => yaml_start = Some(position + line.len()),
                Some(start) => {
                    let body = &source[position + line.len()..];
                    let yaml = &source[start..position];
                    return match yaml.trim().is_empty() {
                        true => (None, body),
                        false => (Some(yaml), body),
                    };
                }
            }
        } else if yaml_start.is_none() {
            return (None, source);
        }
        position += line.len();
    }
    (None, source)
}

/// Merge frontmatter tags with the inline #tags already in `cells`.
fn merge_tags(cells: &mut BTreeMap<String, String>, frontmatter_tags: &[String]) {
    let mut tags: Vec<String> = Vec::new();
    for tag in frontmatter_tags {
        if !tags.contains(tag) {
            tags.push(tag.clone());
        }
    }
    let inline = cells.get("file.tags").cloned().unwrap_or_default();
    for tag in inline.split(LIST_SEPARATOR).filter(|tag| !tag.is_empty()) {
        if !tags.iter().any(|existing| existing == tag) {
            tags.push(tag.to_owned());
        }
    }
    let etags = tags
        .iter()
        .map(|tag| tag.trim_start_matches('#').to_owned())
        .collect::<Vec<_>>();
    cells.insert("file.tags".to_owned(), join_values(&tags));
    cells.insert("file.etags".to_owned(), join_values(&etags));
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
    cells.insert("file.tags".to_owned(), tags.join(LIST_SEPARATOR));
    cells.insert("file.etags".to_owned(), etags.join(LIST_SEPARATOR));
    let (outlinks, embeds) = extract_links(source);
    cells.insert("file.outlinks".to_owned(), outlinks.join(LIST_SEPARATOR));
    cells.insert("file.embeds".to_owned(), embeds.join(LIST_SEPARATOR));
    cells.insert("file.inlinks".to_owned(), String::new());
    cells
}

fn rfc3339_time(time: std::time::SystemTime) -> String {
    // เวลาของเครื่องแบบไม่ระบุ offset: สูตรของ Bases อ่านเป็นเวลานาฬิกาเดียวกับ `today()` และ `now()`
    DateTime::<Local>::from(time)
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string()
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

pub(crate) fn join_values(values: &[String]) -> String {
    values.join(LIST_SEPARATOR)
}

/// ค่า property `key` จาก frontmatter และลิงก์ในเนื้อหาของโน้ต (embed ก่อน แล้วค่อยลิงก์ธรรมดา)
///
/// ใช้อ่านโน้ตที่ property ของแถวอื่นลิงก์มา โดยไม่โหลดเป็นตาราง; frontmatter ที่อ่านไม่ได้ = ไม่มีค่า
pub(crate) fn note_property_and_links(source: &str, key: &str) -> (Option<String>, Vec<String>) {
    let (yaml, body) = split_frontmatter(source);
    let property = yaml
        .and_then(|yaml| parse_frontmatter(yaml).ok())
        .and_then(|frontmatter| frontmatter.get(key).map(value_to_string))
        .filter(|value| !value.trim().is_empty());
    let (links, embeds) = extract_links(body);
    (property, embeds.into_iter().chain(links).collect())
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

    let mut rest = source;
    while let Some(start) = rest.find("](") {
        let after = &rest[start + 2..];
        let Some((raw, consumed)) = scan_markdown_destination(after) else {
            // ปลายทางไม่ปิด: ข้ามทั้งบรรทัด (สแกนแบบเส้นตรง ไม่ทิ้ง link บรรทัดถัดไป)
            match after.find('\n') {
                Some(newline) => {
                    rest = &after[newline + 1..];
                    continue;
                }
                None => break,
            }
        };
        if let Some(opener) = rest[..start].rfind('[') {
            let is_embed = opener > 0 && rest.as_bytes()[opener - 1] == b'!';
            if let Some(dest) = markdown_destination(&raw) {
                let dest = strip_fragment(&dest);
                if !dest.is_empty() && !is_external_target(dest) {
                    let list = if is_embed { &mut embeds } else { &mut links };
                    let dest = dest.to_owned();
                    if !list.contains(&dest) {
                        list.push(dest);
                    }
                }
            }
        }
        rest = &after[consumed..];
    }
    (links, embeds)
}

/// อ่านปลายทางหลัง `](` พร้อมวงเล็บสมดุล (`file (1).png`) หรือ `<...>`
/// คืน (ข้อความปลายทาง, จำนวนไบต์ที่กินรวม `)`) หรือ None ถ้าไม่ปิดวงเล็บ
fn scan_markdown_destination(after: &str) -> Option<(String, usize)> {
    if let Some(angled) = after.strip_prefix('<') {
        let end = angled.find('>')?;
        let close = after[end + 1..].find(')')?;
        return Some((angled[..end].to_owned(), end + 1 + close + 1));
    }
    scan_destination(after)
}

/// สแกนปลายทางแบบวงเล็บสมดุล; `(...)` ใน `"title"` ถูกข้าม
fn scan_destination(after: &str) -> Option<(String, usize)> {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut previous = ' ';
    let mut escaped = false;
    for (index, character) in after.char_indices() {
        if escaped {
            escaped = false;
            previous = character;
            continue;
        }
        match quote {
            // ใน title: `\\"` ไม่ปิด quote; วงเล็บทั้งหมดถูกข้าม
            Some(open) => {
                if character == '\\' {
                    escaped = true;
                } else if character == open {
                    quote = None;
                }
            }
            None if index > 0
                && depth == 0
                && matches!(character, '"' | '\'')
                && previous.is_whitespace() =>
            {
                quote = Some(character);
            }
            None => match character {
                '(' => depth += 1,
                ')' if depth == 0 => return Some((after[..index].to_owned(), index + 1)),
                ')' => depth -= 1,
                _ => {}
            },
        }
        previous = character;
    }
    None
}

/// ตัด `#heading` ท้ายปลายทางแบบ wikilink ทำ
fn strip_fragment(dest: &str) -> &str {
    dest.split('#').next().unwrap_or_default().trim()
}

/// ปลายทางของ `[label](dest)` / `![alt](dest)`; title นับเฉพาะเมื่อนำหน้าด้วยช่องว่าง
fn markdown_destination(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let dest = match raw.strip_prefix('<') {
        Some(angled) => angled.split('>').next().unwrap_or_default(),
        None => match title_start(raw) {
            Some(index) => &raw[..index],
            None => raw,
        },
    }
    // quote ที่ไม่ได้เปิด title (เช่น `[a]('a.md)`) ไม่ใช่ส่วนของปลายทาง
    .trim_start_matches(['\'', '"'])
    .trim();
    (!dest.is_empty() && !dest.starts_with('#')).then(|| dest.to_owned())
}

/// ตำแหน่งเครื่องหมายคำพูดแรกที่ตามหลังช่องว่าง (จุดเริ่ม title) เช่น `notes/a.md "Title"`
fn title_start(raw: &str) -> Option<usize> {
    raw.char_indices()
        .find(|(index, character)| {
            matches!(character, '"' | '\'')
                && *index > 0
                && raw[..*index].ends_with(char::is_whitespace)
        })
        .map(|(index, _)| index)
}

fn is_external_target(target: &str) -> bool {
    // scheme URI ใด ๆ (`https:`, `ftp:`, `mailto:`, `obsidian:`), `//host` และ `www.`
    let lower = target.to_ascii_lowercase();
    if lower.starts_with("//") || lower.starts_with("www.") {
        return true;
    }
    match target.find(':') {
        Some(colon) if colon > 1 => {
            let scheme = &target[..colon];
            scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        }
        _ => false,
    }
}

/// ทำดัชนีลิงก์ในคลังแล้วเติม `file.inlinks` และ `file.outlink_paths`
///
/// ปลายทางลิงก์นับจากโฟลเดอร์ของโน้ตต้นทาง (`./`, `../`) รับ path แบบ `/` จาก root ของคลัง
/// ลิงก์ที่ไม่มีนามสกุลหา `.md` หรือ `.markdown` และใช้ชื่อเปล่าเมื่อมีโน้ตชื่อนั้นไฟล์เดียว
/// โน้ตที่อ่านไม่ได้ถูกข้าม ไม่ทำให้การโหลดทั้งหมดล้ม
fn enrich_inlinks(root: &Path, table: &mut Table) -> Result<()> {
    let sources = collect_files(root, |path| Format::from_path(path).is_some())?;
    let known: BTreeSet<String> = sources.iter().map(|source| normalize(source)).collect();
    let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for source in &sources {
        if let Some(name) = source.file_stem().and_then(|name| name.to_str()) {
            by_name
                .entry(name.to_owned())
                .or_default()
                .push(normalize(source));
        }
    }

    let mut index: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // path ในคลังที่ลิงก์ของแต่ละไฟล์ชี้ไปจริง ให้ `file.hasLink()` เทียบได้
    let mut outlink_paths: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for source in &sources {
        if Format::from_path(source) != Some(Format::Frontmatter) {
            continue;
        }
        let Ok(contents) = fs::read_to_string(root.join(source)) else {
            continue;
        };
        // link ใน frontmatter ไม่ใช่ link ในเนื้อหา จึงไม่สร้าง backlink
        let (_, body) = split_frontmatter(&contents);
        let (links, _) = extract_links(body);
        let directory = source.parent().unwrap_or(Path::new(""));
        let source = normalize(source);
        for target in links {
            let Some(target) = resolve_link_target(&target, directory, &known, &by_name) else {
                continue;
            };
            let targets = outlink_paths.entry(source.clone()).or_default();
            if !targets.contains(&target) {
                targets.push(target.clone());
            }
            let entry = index.entry(target).or_default();
            if !entry.contains(&source) {
                entry.push(source.clone());
            }
        }
    }

    for row in &mut table.rows {
        let key = row_key(root, &row.path);
        if let Some(sources) = index.get(&key) {
            row.cells
                .insert("file.inlinks".to_owned(), sources.join(LIST_SEPARATOR));
        }
        // ใส่ทุกแถวแม้ไม่มีลิงก์ ให้ค่าเป็น list ว่าง ไม่ใช่ไม่มีค่า (ชนิดเดียวกันทุกแถว)
        row.cells.insert(
            "file.outlink_paths".to_owned(),
            outlink_paths
                .get(&key)
                .map(|targets| targets.join(LIST_SEPARATOR))
                .unwrap_or_default(),
        );
    }
    Ok(())
}

/// Vault-relative path of a row, independent of how the row path was supplied.
/// เป็นรูปเดียวกับค่าใน `file.inlinks` (ใช้ร่วมกับกราฟของ map view)
pub(crate) fn row_key(root: &Path, row_path: &str) -> String {
    let file_part = row_path.split('#').next().unwrap_or(row_path);
    let path = Path::new(file_part);
    if let Ok(relative) = path.strip_prefix(root)
        && !relative.as_os_str().is_empty()
    {
        return normalize(relative);
    }
    // `Path::join` keeps an absolute `row_path`, so this covers both rows
    // labeled relative to the root and rows labeled with a host path.
    if let Ok(canonical) = fs::canonicalize(root.join(path))
        && let Ok(relative) = canonical.strip_prefix(root)
    {
        return normalize(relative);
    }
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Resolve a link the way Obsidian does: vault-root relative first, then
/// relative to the linking note's folder.
fn resolve_link_target(
    target: &str,
    directory: &Path,
    known: &BTreeSet<String>,
    by_name: &BTreeMap<String, Vec<String>>,
) -> Option<String> {
    let target = target.trim().replace('\\', "/");
    let relative = target.trim_start_matches('/');
    if relative.is_empty() {
        return None;
    }
    // `./x` และ `../x` ชี้จากโฟลเดอร์ต้นทางเสมอ; link อื่นลองจาก root ก่อน
    if relative.starts_with("./")
        || relative.starts_with("../")
        || relative == "."
        || relative == ".."
    {
        return resolve_from_root(relative, directory, known, by_name);
    }
    resolve_from_root(relative, Path::new(""), known, by_name)
        .or_else(|| resolve_from_root(relative, directory, known, by_name))
}

fn resolve_from_root(
    relative: &str,
    directory: &Path,
    known: &BTreeSet<String>,
    by_name: &BTreeMap<String, Vec<String>>,
) -> Option<String> {
    let mut resolved = PathBuf::new();
    for component in directory
        .components()
        .chain(Path::new(relative).components())
    {
        match component {
            std::path::Component::Normal(part) => resolved.push(part),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if !resolved.pop() {
                    return None;
                }
            }
            _ => return None,
        }
    }

    let candidate = normalize(&resolved);
    if known.contains(&candidate) {
        return Some(candidate);
    }
    if !has_known_extension(&candidate) {
        for extension in ["md", "markdown"] {
            let with_extension = format!("{candidate}.{extension}");
            if known.contains(&with_extension) {
                return Some(with_extension);
            }
        }
        if !relative.contains('/')
            && let Some([only]) = by_name.get(&candidate).map(Vec::as_slice)
        {
            return Some(only.clone());
        }
    }
    None
}

/// นามสกุลไฟล์ที่ไม่ใช่นาม .md ของ note; link ที่ไม่มีนามสกุลเหล่านี้ยังค้น note ได้
const KNOWN_EXTENSIONS: &[&str] = &[
    "md", "markdown", "csv", "tsv", "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif",
    "heic", "pdf", "mp4", "webm", "mov", "mp3", "wav", "ogg", "m4a", "flac", "json", "yaml", "yml",
    "txt", "canvas", "base",
];

fn has_known_extension(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            KNOWN_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
        })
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
    collect_files(root, |path| {
        Format::from_path(path) == Some(Format::Frontmatter)
    })
}

/// หาไฟล์ตามชื่อทั่วทั้ง vault แบบลิงก์ `[[...]]` (เจอหลายไฟล์ใช้ path แรกตามลำดับตัวอักษร)
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
/// * `name` - ชื่อไฟล์พร้อมนามสกุล ไม่สนตัวพิมพ์
///
/// # Returns
///
/// path เทียบกับ `root` หรือ None เมื่อไม่มี
///
/// # Examples
///
/// ```
/// let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
/// assert!(base_view::dataset::find_file(here, "cargo.toml").is_some());
/// ```
pub fn find_file(root: &Path, name: &str) -> Option<PathBuf> {
    let wanted = name.to_lowercase();
    collect_files(root, |path| {
        path.file_name()
            .is_some_and(|file| file.to_string_lossy().to_lowercase() == wanted)
    })
    .ok()?
    .into_iter()
    .next()
}

/// เก็บไฟล์ที่ `accept` ยอมรับ; โฟลเดอร์หรือ entry ที่อ่านไม่ได้จะถูกข้าม
pub(crate) fn collect_files(root: &Path, accept: impl Fn(&Path) -> bool) -> Result<Vec<PathBuf>> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<PathBuf>, accept: &impl Fn(&Path) -> bool) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                if !name.starts_with('.') {
                    walk(&path, base, out, accept);
                }
            } else if !file_type.is_symlink()
                && accept(&path)
                && let Ok(relative) = path.strip_prefix(base)
            {
                out.push(relative.to_path_buf());
            }
        }
    }

    let mut out = Vec::new();
    walk(root, root, &mut out, &accept);
    out.sort();
    Ok(out)
}
