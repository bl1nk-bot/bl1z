//! ตรรกะของวิวแต่ละชนิด (table, cards, list, kanban, map) ที่ไม่ผูก GPUI
//!
//! ตัวเลือกเฉพาะวิวอ่านจากคีย์เสริมของ view ใน `.base`:
//! cards ใช้ `image:` (property ที่เป็นรูปหน้าการ์ด), kanban ใช้ `groupBy:`
//! map คือกราฟลิงก์ระหว่างโน้ตในวิว (issue 96) จัดตำแหน่งแบบวงกลมที่คงที่

use crate::Table;
use crate::dataset::{LIST_SEPARATOR, joined_matches};
use crate::obsidian::View;
use crate::project::{RowGroup, group_rows, note_property};
use std::collections::BTreeMap;
use std::path::Path;

/// ชนิดวิวที่แอปวาดได้
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewKind {
    Table,
    Cards,
    List,
    Kanban,
    Map,
}

/// error ของการเตรียมวิว
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LayoutError {
    #[error("coming soon: ยังไม่รองรับวิวชนิด `{0}` (รองรับ table, cards, list, kanban, map)")]
    Unsupported(String),
    #[error("วิว kanban `{0}` ต้องมี groupBy")]
    MissingGroupBy(String),
}

impl ViewKind {
    /// แปลง `type:` ของ view เป็นชนิดวิว
    ///
    /// # Arguments
    ///
    /// * `kind` - ค่า `type` ของ view
    ///
    /// # Returns
    ///
    /// ชนิดวิว หรือ [`LayoutError::Unsupported`]
    ///
    /// # Examples
    ///
    /// ```
    /// use base_view::layout::ViewKind;
    /// assert_eq!(ViewKind::parse("cards").unwrap(), ViewKind::Cards);
    /// assert!(ViewKind::parse("calendar").is_err());
    /// ```
    pub fn parse(kind: &str) -> Result<Self, LayoutError> {
        match kind {
            "table" => Ok(Self::Table),
            "cards" => Ok(Self::Cards),
            "list" => Ok(Self::List),
            "kanban" => Ok(Self::Kanban),
            "map" => Ok(Self::Map),
            other => Err(LayoutError::Unsupported(other.to_owned())),
        }
    }
}

/// เครื่องหมายแทนค่าว่าง (ช่องว่างในตาราง, กลุ่มที่ไม่มีค่า)
pub const EMPTY_VALUE: &str = "—";

/// ชื่อที่แสดงของแถว: ข้อความที่ตารางแสดงของคอลัมน์แรกถ้ามี ไม่มีก็ชื่อไฟล์ไม่รวมนามสกุล
///
/// # Arguments
///
/// * `first_column` - คอลัมน์แรกของวิว (`None` = วิวไม่มีคอลัมน์)
/// * `path` - path ของไฟล์ของแถว
/// * `cells` - ค่าในแถว
///
/// # Returns
///
/// ข้อความหัวการ์ด/รายการ/การ์ด kanban
///
/// # Examples
///
/// ```
/// use std::collections::BTreeMap;
/// let cells = BTreeMap::from([("title".to_string(), "Alpha".to_string())]);
/// assert_eq!(base_view::layout::row_title(Some("title"), "a.md", &cells), "Alpha");
/// assert_eq!(base_view::layout::row_title(None, "notes/b.md", &cells), "b");
/// ```
pub fn row_title(
    first_column: Option<&str>,
    path: &str,
    cells: &BTreeMap<String, String>,
) -> String {
    first_column
        .and_then(|column| {
            let value = cells.get(column).filter(|value| !value.is_empty())?;
            // ข้อความเดียวกับที่ตารางแสดง (ลิงก์ไม่มีวงเล็บ)
            Some(crate::display_text(column, value))
        })
        .unwrap_or_else(|| {
            Path::new(path)
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_owned())
        })
}

/// หัวกลุ่ม (ตาราง, คอลัมน์ kanban): ชื่อกลุ่มและจำนวน กลุ่มค่าว่างใช้ [`EMPTY_VALUE`]
///
/// # Arguments
///
/// * `key` - ค่าของกลุ่ม
/// * `count` - จำนวนแถวในกลุ่ม
///
/// # Returns
///
/// เช่น `todo (3)` หรือ `— (2)`
///
/// # Examples
///
/// ```
/// assert_eq!(base_view::layout::group_title("todo", 3), "todo (3)");
/// ```
pub fn group_title(key: &str, count: usize) -> String {
    let key = if key.is_empty() { EMPTY_VALUE } else { key };
    format!("{key} ({count})")
}

/// อ่านตัวเลือกเสริมของ view เป็นชื่อ property (ตัด `note.` ออก)
///
/// # Arguments
///
/// * `view` - view จาก `.base`
/// * `key` - ชื่อคีย์เสริม เช่น `image`, `coordinates`
///
/// # Returns
///
/// ชื่อ property หรือ `None` เมื่อไม่มีคีย์หรือค่าไม่ใช่ข้อความ
///
/// # Examples
///
/// ```
/// let base = base_view::BaseFile::parse("views:\n  - type: cards\n    name: C\n    image: note.cover\n").unwrap();
/// assert_eq!(base_view::layout::view_option(&base.views[0], "image").as_deref(), Some("cover"));
/// ```
pub fn view_option(view: &View, key: &str) -> Option<String> {
    let value = view.extra.get(key)?.as_str()?.trim();
    let value = note_property(value);
    (!value.is_empty()).then(|| value.to_owned())
}

/// คอลัมน์ของ kanban = กลุ่มตาม `groupBy` ของ view
///
/// # Arguments
///
/// * `table` - ตารางหลัง filter/sort/limit
/// * `view` - view ชนิด kanban
///
/// # Returns
///
/// คอลัมน์ตามลำดับ หรือ [`LayoutError::MissingGroupBy`]
///
/// # Examples
///
/// ```
/// let base = base_view::BaseFile::parse("views:\n  - type: kanban\n    name: K\n").unwrap();
/// let table = base_view::Table::default();
/// assert!(base_view::layout::kanban_columns(&table, &base.views[0]).is_err());
/// ```
pub fn kanban_columns(table: &Table, view: &View) -> Result<Vec<RowGroup>, LayoutError> {
    let group_by = view
        .group_by
        .as_ref()
        .ok_or_else(|| LayoutError::MissingGroupBy(view.name.clone()))?;
    Ok(group_rows(table, group_by, view.group_order.as_deref()))
}

/// คอลัมน์ kanban `max` คอลัมน์แรกตามลำดับเดิม พร้อมจำนวนแถวในคอลัมน์ที่ไม่ได้เก็บ
///
/// ผู้วาดแต่ละที่ (ภาพย่อ, แอป) วางคอลัมน์ได้จำกัด จึงตัดที่นี่ที่เดียว และบอกจำนวนที่ซ่อนเสมอ
///
/// # Arguments
///
/// * `groups` - คอลัมน์จาก [`kanban_columns`]
/// * `max` - จำนวนคอลัมน์สูงสุดที่วาด
///
/// # Returns
///
/// (คอลัมน์ที่เก็บ, จำนวนแถวในคอลัมน์ที่ตัดออก)
///
/// # Examples
///
/// ```
/// use base_view::{dataset::Row, RowGroup};
/// let row = Row { path: "a.md".into(), cells: Default::default() };
/// let group = |key: &str| RowGroup { key: key.into(), rows: vec![row.clone()] };
/// let (kept, hidden) = base_view::layout::first_columns(vec![group("a"), group("b")], 1);
/// assert_eq!((kept.len(), hidden), (1, 1));
/// ```
pub fn first_columns(mut groups: Vec<RowGroup>, max: usize) -> (Vec<RowGroup>, usize) {
    let hidden = groups.iter().skip(max).map(|group| group.rows.len()).sum();
    groups.truncate(max);
    (groups, hidden)
}

/// โน้ตหนึ่งจุดบนวิว map ตำแหน่ง `x`, `y` อยู่ในช่วง 0..=1
#[derive(Debug, Clone, PartialEq)]
pub struct MapNode {
    pub path: String,
    pub label: String,
    pub x: f32,
    pub y: f32,
}

/// กราฟลิงก์ของวิว map
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MapGraph {
    pub nodes: Vec<MapNode>,
    /// (ต้นทาง, ปลายทาง) เป็น index ใน `nodes`
    pub edges: Vec<(usize, usize)>,
    /// จำนวนโน้ตที่ไม่ได้วาดเพราะเกิน cap
    pub hidden: usize,
}

/// สร้างกราฟลิงก์จากโน้ตในวิว: จุด = แถว, เส้น = ลิงก์จาก `file.inlinks`
///
/// # Arguments
///
/// * `table` - ตารางหลัง filter/sort/limit (`file.inlinks` เป็น path สัมพัทธ์กับ vault)
/// * `root` - vault ใช้แปลง path ของแถวเป็น path สัมพัทธ์
/// * `max_nodes` - จำนวนจุดสูงสุด เกินแล้วเก็บแถวแรกตามลำดับวิว
///
/// # Returns
///
/// กราฟที่ตำแหน่งคงที่ทุกครั้ง (เรียงจุดเป็นวงกลมตามลำดับวิว)
///
/// # Examples
///
/// ```
/// use base_view::{dataset::Row, Table};
/// let table = Table { columns: vec![], rows: vec![
///     Row { path: "/v/a.md".into(), cells: Default::default() },
///     Row { path: "/v/b.md".into(), cells: [("file.inlinks".into(), "a.md".into())].into_iter().collect() },
/// ] };
/// let graph = base_view::layout::map_graph(&table, std::path::Path::new("/v"), 10);
/// assert_eq!(graph.edges, vec![(0, 1)]);
/// ```
pub fn map_graph(table: &Table, root: &Path, max_nodes: usize) -> MapGraph {
    // ตัวโหลดตารางคิด file.inlinks จาก path จริงของ vault: ชื่อจุดต้องคิดจาก path จริงเดียวกัน
    // (vault ที่เปิดผ่าน symlink หรือ path สัมพัทธ์ไม่อย่างนั้นได้แค่ชื่อไฟล์ และเส้นลิงก์หาย)
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let root = root.as_path();
    let shown = table.rows.len().min(max_nodes);
    let rows = &table.rows[..shown];
    let keys: Vec<String> = rows
        .iter()
        .map(|row| crate::dataset::row_key(root, &row.path))
        .collect();
    let index: BTreeMap<&str, usize> = keys
        .iter()
        .enumerate()
        .map(|(i, key)| (key.as_str(), i))
        .collect();

    let count = rows.len() as f32;
    let nodes = rows
        .iter()
        .zip(&keys)
        .enumerate()
        .map(|(i, (row, key))| {
            // จุดเดียววางกลาง; หลายจุดวางบนวงกลมรัศมี 0.4 เริ่มที่ด้านบน
            let (x, y) = if rows.len() == 1 {
                (0.5, 0.5)
            } else {
                let angle = std::f32::consts::TAU * i as f32 / count - std::f32::consts::FRAC_PI_2;
                (0.5 + 0.4 * angle.cos(), 0.5 + 0.4 * angle.sin())
            };
            MapNode {
                path: row.path.clone(),
                label: row
                    .cells
                    .get("file.basename")
                    .filter(|name| !name.is_empty())
                    .cloned()
                    .unwrap_or_else(|| key.clone()),
                x,
                y,
            }
        })
        .collect();

    let mut edges = Vec::new();
    for (target, row) in rows.iter().enumerate() {
        let Some(sources) = row.cells.get("file.inlinks") else {
            continue;
        };
        // ชื่อโน้ตเองมี ", " ได้ จึงจับคู่กับชื่อโน้ตในวิวแบบรวมส่วน ไม่ตัดทุก ","
        let parts: Vec<&str> = sources.split(LIST_SEPARATOR).collect();
        edges.extend(
            joined_matches(&parts, |name| index.get(name).copied()).map(|from| (from, target)),
        );
    }
    edges.sort_unstable();
    edges.dedup();

    MapGraph {
        nodes,
        edges,
        hidden: table.rows.len() - shown,
    }
}

#[cfg(test)]
mod row_title_tests {
    use std::collections::BTreeMap;

    /// แถวที่คอลัมน์แรกเป็นลิงก์: ชื่อแถวต้องเป็นข้อความเดียวกับที่ตารางแสดง ไม่ใช่วงเล็บดิบ
    #[test]
    fn link_title_shows_what_the_table_shows() {
        let cells = BTreeMap::from([("related".to_string(), "[[notes/a|A]]".to_string())]);
        assert_eq!(
            super::row_title(Some("related"), "x.md", &cells),
            crate::display_text("related", "[[notes/a|A]]")
        );
    }
}
