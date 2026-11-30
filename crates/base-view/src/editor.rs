use serde::{Deserialize, Serialize};
use serde_yaml::Value;
use std::collections::BTreeMap;
use thiserror::Error;

pub type Properties = BTreeMap<String, Value>;

#[derive(Debug, Error)]
pub enum ViewError {
    #[error("เกิดข้อผิดพลาดใน backend ของ editor: {0}")]
    Backend(String),

    #[error("view `{0}` มีชนิดไม่ถูกต้อง")]
    WrongViewType(&'static str),

    #[error("ไฟล์ `{0}` ไม่ได้อยู่ใน view นี้")]
    FileNotInView(String),

    #[error("เกิดข้อผิดพลาด CSV: {0}")]
    Csv(#[from] csv::Error),

    #[error("ผลลัพธ์ CSV ไม่ใช่ UTF-8 ที่ถูกต้อง")]
    CsvUtf8,
}

pub type Result<T> = std::result::Result<T, ViewError>;

/// ชนิด view ที่ base-view สร้างข้อมูลสำหรับแสดงผลให้ editor
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewKind {
    Table,
    List,
    Card,
    Kanban,
    Dashboard,
    Feed,
}

/// `base_file` และ `name` เป็นคนละค่า:
/// ชื่อไฟล์ Base ไม่จำเป็นต้องเป็นชื่อ view
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewDefinition {
    pub base_file: String,
    pub name: String,
    pub kind: ViewKind,

    #[serde(default)]
    pub files: Vec<String>,

    #[serde(default)]
    pub columns: Vec<String>,

    #[serde(default)]
    pub title_property: Option<String>,

    #[serde(default)]
    pub group_by: Option<String>,
}

/// Snapshot ที่อ่านจาก editor/file model ปัจจุบัน
#[derive(Debug, Clone)]
pub struct Document {
    pub path: String,
    pub properties: Properties,
    pub content: String,
}

/// Adapter ระหว่าง base-view กับ editor ที่เป็นเจ้าของข้อมูลจริง
///
/// `write_property` และ `write_content` ต้องแก้ source of truth ของ editor
/// เช่น document model ที่ editor ใช้อยู่ หรือไฟล์จริงตามพฤติกรรมของ editor
pub trait EditorBackend {
    fn read_document(&self, path: &str) -> std::result::Result<Document, String>;

    fn write_property(
        &mut self,
        path: &str,
        property: &str,
        value: Value,
    ) -> std::result::Result<(), String>;

    fn write_content(&mut self, path: &str, content: String) -> std::result::Result<(), String>;
}

#[derive(Debug, Clone)]
pub struct TableRow {
    pub path: String,
    pub cells: BTreeMap<String, Value>,
}

#[derive(Debug, Clone)]
pub struct TableView {
    pub name: String,
    pub columns: Vec<String>,
    pub rows: Vec<TableRow>,
}

#[derive(Debug, Clone)]
pub struct ListItem {
    pub path: String,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct ListView {
    pub name: String,
    pub items: Vec<ListItem>,
}

#[derive(Debug, Clone)]
pub struct Card {
    pub path: String,
    pub title: String,
    pub properties: BTreeMap<String, Value>,
}

#[derive(Debug, Clone)]
pub struct CardView {
    pub name: String,
    pub cards: Vec<Card>,
}

#[derive(Debug, Clone)]
pub struct KanbanColumn {
    pub value: String,
    pub cards: Vec<Card>,
}

#[derive(Debug, Clone)]
pub struct KanbanView {
    pub name: String,
    pub group_by: String,
    pub columns: Vec<KanbanColumn>,
}

#[derive(Debug, Clone)]
pub struct DashboardView {
    pub name: String,
    pub total: usize,
    pub group_by: Option<String>,
    pub counts: BTreeMap<String, usize>,
}

#[derive(Debug, Clone)]
pub struct FeedEntry {
    pub path: String,
    pub title: String,
    pub properties: Properties,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct FeedView {
    pub name: String,
    pub entries: Vec<FeedEntry>,
}

/// ฟังก์ชันของ view ใช้ backend ของ editor ไม่สร้างแอปหรือหน้าต่างเอง
pub struct BaseView<B> {
    backend: B,
    definition: ViewDefinition,
}

impl<B: EditorBackend> BaseView<B> {
    pub fn new(backend: B, definition: ViewDefinition) -> Self {
        Self {
            backend,
            definition,
        }
    }

    pub fn definition(&self) -> &ViewDefinition {
        &self.definition
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// อ่านข้อมูลใหม่จาก editor ทุกครั้งที่ render
    fn documents(&self) -> Result<Vec<Document>> {
        self.definition
            .files
            .iter()
            .map(|path| self.backend.read_document(path).map_err(ViewError::Backend))
            .collect()
    }

    fn require_kind(&self, kind: ViewKind, name: &'static str) -> Result<()> {
        if self.definition.kind == kind {
            Ok(())
        } else {
            Err(ViewError::WrongViewType(name))
        }
    }

    fn ensure_in_view(&self, path: &str) -> Result<()> {
        if self.definition.files.iter().any(|file| file == path) {
            Ok(())
        } else {
            Err(ViewError::FileNotInView(path.to_owned()))
        }
    }

    /// แก้ property ผ่าน editor backend ทันที
    pub fn edit_property(&mut self, path: &str, property: &str, value: Value) -> Result<()> {
        self.ensure_in_view(path)?;
        self.backend
            .write_property(path, property, value)
            .map_err(ViewError::Backend)
    }

    /// แก้เนื้อหาผ่าน editor backend ทันที เช่น เนื้อหาใน Feed
    pub fn edit_content(&mut self, path: &str, content: String) -> Result<()> {
        self.ensure_in_view(path)?;
        self.backend
            .write_content(path, content)
            .map_err(ViewError::Backend)
    }

    /// สร้างข้อมูล Table สำหรับ UI ของ editor
    pub fn table(&self) -> Result<TableView> {
        self.require_kind(ViewKind::Table, "table")?;

        let documents = self.documents()?;
        let columns = resolve_columns(&self.definition, &documents);

        let rows = documents
            .iter()
            .map(|document| TableRow {
                path: document.path.clone(),
                cells: columns
                    .iter()
                    .map(|column| {
                        let value = document
                            .properties
                            .get(column)
                            .cloned()
                            .unwrap_or(Value::Null);
                        (column.clone(), value)
                    })
                    .collect(),
            })
            .collect();

        Ok(TableView {
            name: self.definition.name.clone(),
            columns,
            rows,
        })
    }

    /// คืน CSV ของ Table view ให้ editor นำไปคัดลอกลง clipboard
    pub fn table_csv(&self) -> Result<String> {
        let table = self.table()?;
        let mut writer = csv::Writer::from_writer(Vec::new());

        let mut header = vec!["file".to_owned()];
        header.extend(table.columns.iter().cloned());
        writer.write_record(header.iter().map(|value| csv_safe(value)))?;

        for row in table.rows {
            let mut values = vec![row.path];
            values.extend(table.columns.iter().map(|column| {
                row.cells
                    .get(column)
                    .map(value_to_string)
                    .unwrap_or_default()
            }));
            writer.write_record(values.iter().map(|value| csv_safe(value)))?;
        }

        let bytes = writer
            .into_inner()
            .map_err(|error| ViewError::Backend(error.into_error().to_string()))?;

        String::from_utf8(bytes).map_err(|_| ViewError::CsvUtf8)
    }

    /// สร้างข้อมูล List view
    pub fn list(&self) -> Result<ListView> {
        self.require_kind(ViewKind::List, "list")?;

        let items = self
            .documents()?
            .iter()
            .map(|document| ListItem {
                path: document.path.clone(),
                title: title(document, &self.definition),
            })
            .collect();

        Ok(ListView {
            name: self.definition.name.clone(),
            items,
        })
    }

    /// สร้างข้อมูล Card view
    pub fn cards(&self) -> Result<CardView> {
        self.require_kind(ViewKind::Card, "card")?;

        let documents = self.documents()?;
        let columns = resolve_columns(&self.definition, &documents);

        let cards = documents
            .iter()
            .map(|document| make_card(document, &self.definition, &columns))
            .collect();

        Ok(CardView {
            name: self.definition.name.clone(),
            cards,
        })
    }

    /// สร้างข้อมูล Kanban แยกการ์ดตาม property ที่กำหนดใน `group_by`
    pub fn kanban(&self) -> Result<KanbanView> {
        self.require_kind(ViewKind::Kanban, "kanban")?;

        let documents = self.documents()?;
        let group_by = self
            .definition
            .group_by
            .clone()
            .unwrap_or_else(|| "status".to_owned());
        let columns = resolve_columns(&self.definition, &documents);

        let mut groups: BTreeMap<String, Vec<Card>> = BTreeMap::new();

        for document in &documents {
            let group = document
                .properties
                .get(&group_by)
                .map(value_to_string)
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "ไม่ระบุ".to_owned());

            groups
                .entry(group)
                .or_default()
                .push(make_card(document, &self.definition, &columns));
        }

        Ok(KanbanView {
            name: self.definition.name.clone(),
            group_by,
            columns: groups
                .into_iter()
                .map(|(value, cards)| KanbanColumn { value, cards })
                .collect(),
        })
    }

    /// สร้างตัวเลขสรุป Dashboard
    pub fn dashboard(&self) -> Result<DashboardView> {
        self.require_kind(ViewKind::Dashboard, "dashboard")?;

        let documents = self.documents()?;
        let mut counts = BTreeMap::new();

        if let Some(group_by) = &self.definition.group_by {
            for document in &documents {
                let value = document
                    .properties
                    .get(group_by)
                    .map(value_to_string)
                    .filter(|value| !value.is_empty())
                    .unwrap_or_else(|| "ไม่ระบุ".to_owned());

                *counts.entry(value).or_insert(0) += 1;
            }
        }

        Ok(DashboardView {
            name: self.definition.name.clone(),
            total: documents.len(),
            group_by: self.definition.group_by.clone(),
            counts,
        })
    }

    /// สร้าง Feed ที่มีทั้ง property และเนื้อหาไฟล์
    pub fn feed(&self) -> Result<FeedView> {
        self.require_kind(ViewKind::Feed, "feed")?;

        let entries = self
            .documents()?
            .into_iter()
            .map(|document| FeedEntry {
                title: title(&document, &self.definition),
                path: document.path,
                properties: document.properties,
                content: document.content,
            })
            .collect();

        Ok(FeedView {
            name: self.definition.name.clone(),
            entries,
        })
    }
}

fn resolve_columns(definition: &ViewDefinition, documents: &[Document]) -> Vec<String> {
    if !definition.columns.is_empty() {
        return definition.columns.clone();
    }

    let mut columns = std::collections::BTreeSet::new();
    for document in documents {
        columns.extend(document.properties.keys().cloned());
    }
    columns.into_iter().collect()
}

fn make_card(document: &Document, definition: &ViewDefinition, columns: &[String]) -> Card {
    let properties = columns
        .iter()
        .filter_map(|column| {
            document
                .properties
                .get(column)
                .cloned()
                .map(|value| (column.clone(), value))
        })
        .collect();

    Card {
        path: document.path.clone(),
        title: title(document, definition),
        properties,
    }
}

fn title(document: &Document, definition: &ViewDefinition) -> String {
    if let Some(property) = &definition.title_property {
        if let Some(value) = document.properties.get(property) {
            let text = value_to_string(value);
            if !text.is_empty() {
                return text;
            }
        }
    }

    std::path::Path::new(&document.path)
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or(&document.path)
        .to_owned()
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => serde_yaml::to_string(other)
            .unwrap_or_default()
            .trim()
            .to_owned(),
    }
}

fn csv_safe(value: &str) -> String {
    if matches!(value.as_bytes().first(), Some(b'=' | b'+' | b'-' | b'@')) {
        format!("'{}", value)
    } else {
        value.to_owned()
    }
}
