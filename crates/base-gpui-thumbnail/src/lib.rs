//! Base linked-data resolution and embedded thumbnail rendering.
//!
//! The resolver deliberately depends on `base-view` only. GPUI is an optional
//! adapter so the Base schema and dataset pipeline remain reusable and testable.

use base_view::dataset::DatasetError;
use base_view::layout::{self, ViewKind};
use base_view::{BaseFile, FilterError, Table, Vault, View, apply_limit, apply_sort};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A display column after applying the Base view's `order` and labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderColumn {
    pub key: String,
    pub label: String,
}

/// One deterministic row consumed by a thumbnail renderer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderRow {
    pub path: String,
    pub cells: BTreeMap<String, String>,
}

/// คอลัมน์หนึ่งของ kanban ในภาพย่อ
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KanbanColumn {
    pub key: String,
    /// แถวที่วาด (ไม่เกิน [`MAX_THUMBNAIL_ROWS`])
    pub rows: Vec<RenderRow>,
    /// จำนวนแถวจริงของคอลัมน์ก่อนตัดด้วย cap
    pub total: usize,
}

/// รูปแบบการวาดตามชนิดวิวของ `.base`
#[derive(Debug, Clone, PartialEq)]
pub enum PlanLayout {
    Table,
    /// `image` = property ที่เป็นรูปหน้าการ์ด (จาก `image:` ของ view)
    Cards {
        image: Option<String>,
    },
    List,
    Kanban {
        columns: Vec<KanbanColumn>,
        /// แถวที่ไม่ได้วาด รวมแถวของคอลัมน์ที่ไม่ได้วาดทั้งคอลัมน์
        hidden: usize,
    },
    Map {
        graph: base_view::layout::MapGraph,
    },
}

/// Fixed-layout input produced from a Base view and its linked files.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderPlan {
    pub view_name: String,
    pub columns: Vec<RenderColumn>,
    /// แถวที่วาด (ไม่เกิน [`MAX_THUMBNAIL_ROWS`])
    pub rows: Vec<RenderRow>,
    /// ช่องสูตรที่คำนวณไม่ได้ (ช่องนั้นว่าง) ให้ผู้เรียกแจ้งผู้ใช้
    pub cell_errors: Vec<base_view::formula::CellError>,
    /// จำนวนแถวหลัง filter/limit ก่อนตัดด้วย cap (มากกว่า `rows.len()` = มีแถวที่ไม่ได้วาด)
    pub total_rows: usize,
    /// โฟลเดอร์ vault สำหรับหาไฟล์รูปที่อ้างใน property
    pub asset_root: PathBuf,
    /// วาดเป็นตาราง การ์ด รายการ kanban หรือกราฟลิงก์
    pub layout: PlanLayout,
    /// สีที่ใช้วาด (ค่าเริ่มต้นเป็นธีมมืด; host ที่มีธีมส่งสีของตัวเองได้)
    pub palette: ThumbnailPalette,
}

/// สีทุกสีของภาพย่อ อยู่ที่นี่ที่เดียว (0xRRGGBB) แต่ละช่องบอกจุดที่ใช้ในภาพ
/// และคีย์ธีม Zed ที่ตรงกัน ให้ host ที่มีธีมเติมได้
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbnailPalette {
    /// พื้นหลังทั้งภาพ (Zed `background`)
    pub background: u32,
    /// ชื่อวิวบนสุด (Zed `text`)
    pub title: u32,
    /// ข้อความในช่อง การ์ด รายการ kanban และชื่อจุดบน map (Zed `text`)
    pub text: u32,
    /// หัวคอลัมน์, รายละเอียดรอง, หัวคอลัมน์ kanban, "+N more" (Zed `text.muted`)
    pub muted: u32,
    /// เส้นคั่นแถว, ขอบการ์ด/คอลัมน์ kanban, เส้นบน map (Zed `border`)
    pub line: u32,
    /// พื้นการ์ดและคอลัมน์ kanban (Zed `element.background`)
    pub surface: u32,
    /// จุดหน้ารายการและจุดบน map (Zed `text.accent`)
    pub accent: u32,
    /// ข้อความเตือนรูปที่ใช้ไม่ได้ (Zed `warning`)
    pub warning: u32,
}

impl Default for ThumbnailPalette {
    fn default() -> Self {
        Self {
            background: 0x20242b,
            title: 0xffffff,
            text: 0xd7dce5,
            muted: 0x8b93a1,
            line: 0x3a414d,
            surface: 0x2b313b,
            accent: 0x5fb3a1,
            warning: 0xe5a050,
        }
    }
}

/// จำนวนแถวสูงสุดที่ภาพย่อวาด: ภาพย่อเล็ก จึงไม่ต้องสร้าง element ตามขนาด vault
///
/// ใช้หลัง `limit` ของ view (ได้ค่าที่น้อยกว่า) และใช้เฉพาะเส้นทางภาพย่อ
/// loader ของ dataset เต็มไม่ถูกจำกัด
pub const MAX_THUMBNAIL_ROWS: usize = 20;

/// จำนวนคอลัมน์ kanban สูงสุดที่ภาพย่อวาด (groupBy ที่มีค่ามากไม่สร้าง element ตามจำนวนค่า)
pub const MAX_KANBAN_COLUMNS: usize = 6;

/// ความกว้าง/สูงสูงสุดของภาพย่อ (pixel)
pub const MAX_THUMBNAIL_SIDE: u32 = 4096;

/// ขนาดภาพย่อเป็น pixel
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbnailSize {
    pub width: u32,
    pub height: u32,
}

/// ขนาดภาพย่อที่ใช้ไม่ได้
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ThumbnailSizeError {
    #[error("thumbnail size {width}x{height} out of range: each side must be 1..={max}")]
    OutOfRange { width: u32, height: u32, max: u32 },
}

impl ThumbnailSize {
    /// สร้างขนาด (ยังไม่ตรวจ ใช้ [`ThumbnailSize::validate`])
    ///
    /// # Arguments
    ///
    /// * `width` - ความกว้าง pixel
    /// * `height` - ความสูง pixel
    ///
    /// # Returns
    ///
    /// ขนาดภาพย่อ
    ///
    /// # Examples
    ///
    /// ```
    /// let size = base_gpui_thumbnail::ThumbnailSize::new(640, 360);
    /// assert_eq!(size.width, 640);
    /// ```
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// ตรวจว่าทุกด้านอยู่ใน 1..=[`MAX_THUMBNAIL_SIDE`] ก่อนสร้างหน้าต่าง GPUI
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// `Ok(())` หรือ [`ThumbnailSizeError::OutOfRange`]
    ///
    /// # Examples
    ///
    /// ```
    /// use base_gpui_thumbnail::ThumbnailSize;
    /// assert!(ThumbnailSize::new(640, 360).validate().is_ok());
    /// assert!(ThumbnailSize::new(0, 360).validate().is_err());
    /// ```
    pub fn validate(self) -> Result<(), ThumbnailSizeError> {
        let ok = |side: u32| (1..=MAX_THUMBNAIL_SIDE).contains(&side);
        if ok(self.width) && ok(self.height) {
            Ok(())
        } else {
            Err(ThumbnailSizeError::OutOfRange {
                width: self.width,
                height: self.height,
                max: MAX_THUMBNAIL_SIDE,
            })
        }
    }
}

/// Errors crossing the Base-to-embed boundary.
#[derive(Debug, thiserror::Error)]
pub enum ThumbnailError {
    #[error("Base view not found: {0}")]
    ViewNotFound(String),
    #[error(
        "Base view `{view}` has type `{kind}`; thumbnails render table, cards, list, kanban, map"
    )]
    UnsupportedView { view: String, kind: String },
    #[error("dataset resolution failed: {0}")]
    Dataset(#[from] DatasetError),
    #[error("Base filter evaluation failed: {0}")]
    Filter(#[from] FilterError),
    #[error("Base formula failed: {0}")]
    Formula(#[from] base_view::formula::FormulaError),
    #[error("Base view layout failed: {0}")]
    Layout(#[from] base_view::layout::LayoutError),
}

/// ประกอบ view หนึ่งของ `.base` กับไฟล์ใน `Vault` เป็นตารางที่พร้อมวาด
///
/// คำนวณสูตร, ใช้ filter ของ `.base` และของ view, เลือกคอลัมน์ตาม order, เรียง และจำกัดจำนวน
/// วิวแต่ละชนิดได้ [`PlanLayout`] ของตัวเอง ชนิดที่ไม่รู้จักคืน
/// [`ThumbnailError::UnsupportedView`] แทนการ flattened เป็นตาราง
pub fn resolve_view(
    base: &BaseFile,
    view_name: &str,
    vault: &Vault,
    files: &[PathBuf],
) -> Result<RenderPlan, ThumbnailError> {
    let view = base
        .views
        .iter()
        .find(|view| view.name == view_name)
        .ok_or_else(|| ThumbnailError::ViewNotFound(view_name.to_owned()))?;
    let kind = ViewKind::parse(&view.kind).map_err(|_| ThumbnailError::UnsupportedView {
        view: view.name.clone(),
        kind: view.kind.clone(),
    })?;

    let (table, cell_errors) = resolve_table(vault, files, base, view)?;
    let total_rows = table.rows.len();
    let columns = resolve_columns(base, view, &table);
    let layout = match kind {
        ViewKind::Table => PlanLayout::Table,
        ViewKind::Cards => PlanLayout::Cards {
            image: layout::view_option(view, "image"),
        },
        ViewKind::List => PlanLayout::List,
        ViewKind::Kanban => kanban_layout(layout::kanban_columns(&table, view)?),
        ViewKind::Map => PlanLayout::Map {
            graph: layout::map_graph(&table, vault.root(), MAX_THUMBNAIL_ROWS),
        },
    };
    let rows = table
        .rows
        .into_iter()
        .take(MAX_THUMBNAIL_ROWS)
        .map(|row| RenderRow {
            path: row.path,
            cells: row.cells,
        })
        .collect();

    Ok(RenderPlan {
        view_name: view.name.clone(),
        columns,
        rows,
        cell_errors,
        total_rows,
        asset_root: vault.root().to_path_buf(),
        layout,
        palette: ThumbnailPalette::default(),
    })
}

fn resolve_table(
    vault: &Vault,
    files: &[PathBuf],
    base: &BaseFile,
    view: &View,
) -> Result<(Table, Vec<base_view::formula::CellError>), ThumbnailError> {
    let mut table = vault.load(files, &view.order)?;
    // สูตรก่อน filter เพราะ filter อ้าง `formula.*` ได้; error รายช่องคืนไปใน plan
    let budget = base_view::formula::TableBudget::new(base_view::formula::TABLE_EVAL_LIMIT);
    let report = base_view::formula::apply(&mut table, &base.formulas, &view.order, &budget)?;
    if let Some(filters) = &base.filters {
        base_view::filter::apply(&mut table, filters)?;
    }
    if let Some(filters) = &view.filters {
        base_view::filter::apply(&mut table, filters)?;
    }
    apply_sort(&mut table, &view.sort);
    apply_limit(&mut table, view.limit);
    Ok((table, report.cell_errors))
}

fn resolve_columns(base: &BaseFile, view: &View, table: &Table) -> Vec<RenderColumn> {
    let configured = base.columns(view);
    if configured.is_empty() {
        return table
            .columns
            .iter()
            .map(|key| RenderColumn {
                key: key.clone(),
                label: base
                    .properties
                    .get(key)
                    .and_then(|config| config.display_name.clone())
                    .unwrap_or_else(|| key.clone()),
            })
            .collect();
    }
    configured
        .into_iter()
        .map(|(key, label)| RenderColumn { key, label })
        .collect()
}

mod preview;
pub use preview::decode_preview;

#[cfg(feature = "gpui-render")]
mod gpui_renderer;

#[cfg(feature = "gpui-render")]
pub use gpui_renderer::{
    NO_ADAPTER, NO_RENDERER, is_renderer_unavailable, painted_pixels, render_thumbnail,
};

/// แบ่งเพดานแถวของภาพย่อให้คอลัมน์ kanban แบบวนทีละแถว (ทุกคอลัมน์ที่วาดได้อย่างน้อยหนึ่งแถว)
/// วาดไม่เกิน [`MAX_KANBAN_COLUMNS`] คอลัมน์ และนับแถวที่ไม่ได้วาดทั้งหมดไว้ใน `hidden`
fn kanban_layout(groups: Vec<base_view::RowGroup>) -> PlanLayout {
    let (groups, dropped) = layout::first_columns(groups, MAX_KANBAN_COLUMNS);
    let shown = &groups;
    let mut take = vec![0usize; shown.len()];
    let mut budget = MAX_THUMBNAIL_ROWS;
    while budget > 0 {
        let mut gave = false;
        for (count, group) in take.iter_mut().zip(shown) {
            if budget > 0 && *count < group.rows.len() {
                *count += 1;
                budget -= 1;
                gave = true;
            }
        }
        if !gave {
            break;
        }
    }
    let columns: Vec<KanbanColumn> = groups
        .into_iter()
        .zip(take)
        .map(|(group, count)| KanbanColumn {
            key: group.key,
            total: group.rows.len(),
            rows: group
                .rows
                .into_iter()
                .take(count)
                .map(|row| RenderRow {
                    path: row.path,
                    cells: row.cells,
                })
                .collect(),
        })
        .collect();
    let undrawn: usize = columns
        .iter()
        .map(|column| column.total - column.rows.len())
        .sum();
    PlanLayout::Kanban {
        columns,
        hidden: dropped + undrawn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    // โค้ดวาดภาพย่อต้องไม่มีสี hardcode: ทุกสีมาจาก ThumbnailPalette ที่เดียว
    #[test]
    fn renderer_has_no_hardcoded_colors() {
        let source = include_str!("gpui_renderer.rs");
        for (number, line) in source.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            assert!(
                !code.contains("rgb(0x") && !code.contains(": u32 = 0x"),
                "gpui_renderer.rs:{}: {line}",
                number + 1
            );
        }
    }

    #[test]
    fn resolves_base_view_into_fixed_render_plan() {
        let root = unique_temp_dir();
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("alpha.md"),
            "---\ntitle: Alpha\npriority: 2\n---\n",
        )
        .unwrap();
        fs::write(root.join("beta.md"), "---\ntitle: Beta\npriority: 1\n---\n").unwrap();

        let base = base_view::BaseFile::parse(
            "properties:\n  title: {displayName: Title}\n  priority: {displayName: Rank}\nviews:\n  - type: table\n    name: Thumbnail\n    filters: priority > 1\n    order: [title, priority]\n    sort:\n      - property: priority\n        direction: asc\n    limit: 1\n",
        )
        .unwrap();

        let plan = resolve_view(
            &base,
            "Thumbnail",
            &Vault::new(&root),
            &[PathBuf::from("alpha.md"), PathBuf::from("beta.md")],
        )
        .unwrap();

        assert_eq!(
            plan.columns,
            vec![
                RenderColumn {
                    key: "title".into(),
                    label: "Title".into()
                },
                RenderColumn {
                    key: "priority".into(),
                    label: "Rank".into()
                },
            ]
        );
        assert_eq!(plan.rows.len(), 1);
        assert_eq!(plan.rows[0].cells["title"], "Alpha");
        assert_eq!(plan.rows[0].cells["priority"], "2");

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn resolve_view_computes_formula_columns() {
        let root = unique_temp_dir();
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.md"), "---\nprice: 10\nqty: 3\n---\n").unwrap();
        let base = base_view::BaseFile::parse(
            "formulas:\n  total: price * qty\nviews:\n  - type: table\n    name: T\n    order: [price, qty, formula.total]\n",
        )
        .unwrap();
        let plan = resolve_view(&base, "T", &Vault::new(&root), &[PathBuf::from("a.md")]).unwrap();
        assert_eq!(
            plan.rows[0].cells.get("formula.total").map(String::as_str),
            Some("30")
        );
        fs::remove_dir_all(root).unwrap();
    }

    // สูตรที่คำนวณไม่ได้แค่บางแถว: แถวนั้นได้ช่องว่าง และมีรายการใน cell_errors
    #[test]
    fn formula_failing_on_one_row_is_reported_per_cell() {
        let root = unique_temp_dir();
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.md"), "---\nwhen: 2024-01-15\n---\n").unwrap();
        fs::write(root.join("b.md"), "---\nwhen: nope\n---\n").unwrap();
        let base = base_view::BaseFile::parse(
            "formulas:\n  y: year(when)\nviews:\n  - type: table\n    name: T\n    order: [file.name, formula.y]\n    sort:\n      - property: file.name\n        direction: ASC\n",
        )
        .unwrap();
        let files = [PathBuf::from("a.md"), PathBuf::from("b.md")];
        let plan = resolve_view(&base, "T", &Vault::new(&root), &files).unwrap();
        assert_eq!(plan.rows[0].cells["formula.y"], "2024");
        assert_eq!(plan.rows[1].cells["formula.y"], "");
        assert_eq!(plan.cell_errors.len(), 1);
        assert_eq!(plan.cell_errors[0].formula, "y");
        assert_eq!(plan.cell_errors[0].path, "b.md");
        fs::remove_dir_all(root).unwrap();
    }

    // สูตรที่ syntax ผิดทั้งสูตร = ThumbnailError::Formula ไม่ใช่ตารางที่ช่องว่างเงียบ ๆ
    #[test]
    fn formula_syntax_error_fails_the_view() {
        let root = unique_temp_dir();
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.md"), "---\nprice: 10\n---\n").unwrap();
        let base = base_view::BaseFile::parse(
            "formulas:\n  broken: price *\nviews:\n  - type: table\n    name: T\n",
        )
        .unwrap();
        let error =
            resolve_view(&base, "T", &Vault::new(&root), &[PathBuf::from("a.md")]).unwrap_err();
        assert!(matches!(error, ThumbnailError::Formula(_)), "{error}");
        fs::remove_dir_all(root).unwrap();
    }

    // วิว cards, list, kanban, map ไม่ถูกปฏิเสธและไม่ถูกลดเป็นตาราง: plan บอกชนิดของมัน
    // kanban แบ่งคอลัมน์ตาม groupBy, map มีเส้นจากลิงก์จริง, cards รู้ว่า property ไหนเป็นรูป
    #[test]
    fn non_table_views_resolve_with_their_own_layout() {
        let root = unique_temp_dir();
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("a.md"),
            "---\nstatus: todo\ncover: \"[[c.png]]\"\n---\nsee [[b]]\n",
        )
        .unwrap();
        fs::write(root.join("b.md"), "---\nstatus: done\n---\n").unwrap();
        let base = base_view::BaseFile::parse(
            "views:\n  - type: cards\n    name: C\n    image: note.cover\n  - type: list\n    name: L\n  - type: kanban\n    name: K\n    groupBy:\n      property: status\n  - type: map\n    name: M\n",
        )
        .unwrap();
        let files = [PathBuf::from("a.md"), PathBuf::from("b.md")];
        let vault = Vault::new(&root);
        let plan = |name: &str| resolve_view(&base, name, &vault, &files).unwrap().layout;

        assert_eq!(
            plan("C"),
            PlanLayout::Cards {
                image: Some("cover".into())
            }
        );
        assert_eq!(plan("L"), PlanLayout::List);
        let PlanLayout::Kanban { columns, .. } = plan("K") else {
            panic!("kanban view resolved to another layout");
        };
        assert_eq!(
            columns
                .iter()
                .map(|c| (c.key.as_str(), c.rows.len()))
                .collect::<Vec<_>>(),
            [("done", 1), ("todo", 1)]
        );
        let PlanLayout::Map { graph } = plan("M") else {
            panic!("map view resolved to another layout");
        };
        assert_eq!(graph.edges, vec![(0, 1)]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_unknown_view_kinds() {
        let base = base_view::BaseFile::parse(
            "views:\n  - type: calendar\n    name: Cal\n    order: [title]\n",
        )
        .unwrap();
        let root = unique_temp_dir();
        fs::create_dir_all(&root).unwrap();
        let error = resolve_view(&base, "Cal", &Vault::new(&root), &[]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Base view `Cal` has type `calendar`; thumbnails render table, cards, list, kanban, map"
        );
        assert!(matches!(
            error,
            ThumbnailError::UnsupportedView { ref view, ref kind }
                if view == "Cal" && kind == "calendar"
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unknown_view_is_reported_by_name() {
        let base = base_view::BaseFile::parse(
            "views:\n  - type: table\n    name: Table\n    order: [title]\n",
        )
        .unwrap();
        let root = unique_temp_dir();
        let error = resolve_view(&base, "Missing", &Vault::new(&root), &[]).unwrap_err();
        assert!(matches!(error, ThumbnailError::ViewNotFound(ref name) if name == "Missing"));
    }

    #[test]
    fn derived_columns_use_configured_display_name() {
        let root = unique_temp_dir();
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("alpha.md"), "---\ntitle: Alpha\n---\n").unwrap();
        let base = base_view::BaseFile::parse(
            "properties:\n  title: {displayName: Title}\nviews:\n  - type: table\n    name: Auto\n",
        )
        .unwrap();

        let plan = resolve_view(
            &base,
            "Auto",
            &Vault::new(&root),
            &[PathBuf::from("alpha.md")],
        )
        .unwrap();

        let title = plan.columns.iter().find(|c| c.key == "title").unwrap();
        assert_eq!(title.label, "Title");
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(feature = "gpui-render")]
    fn probe_plan(label: &str) -> RenderPlan {
        RenderPlan {
            view_name: "Thumbnail".into(),
            columns: vec![RenderColumn {
                key: "title".into(),
                label: label.into(),
            }],
            rows: vec![RenderRow {
                path: "probe.md".into(),
                cells: BTreeMap::from([("title".to_owned(), "Embedded Base".to_owned())]),
            }],
            cell_errors: Vec::new(),
            total_rows: 1,
            asset_root: PathBuf::new(),
            layout: PlanLayout::Table,
            palette: ThumbnailPalette::default(),
        }
    }

    // kanban ที่ groupBy มีค่าต่างกัน 30 ค่า (ค่าละ 3 แถว) ต้องวาดไม่เกินเพดานทั้งภาพ:
    // คอลัมน์ไม่เกิน MAX_KANBAN_COLUMNS, แถวรวมทุกคอลัมน์ไม่เกิน MAX_THUMBNAIL_ROWS,
    // ทุกคอลัมน์ที่วาดมีอย่างน้อยหนึ่งแถว และจำนวนที่ซ่อนบอกครบ (90 - ที่วาด)
    #[test]
    fn kanban_shares_one_row_budget_and_caps_columns() {
        let groups: Vec<base_view::RowGroup> = (0..30)
            .map(|g| base_view::RowGroup {
                key: format!("s{g:02}"),
                rows: (0..3)
                    .map(|r| base_view::Row {
                        path: format!("{g}-{r}.md"),
                        cells: BTreeMap::new(),
                    })
                    .collect(),
            })
            .collect();
        let PlanLayout::Kanban { columns, hidden } = kanban_layout(groups) else {
            panic!("kanban_layout must build a kanban layout");
        };
        let drawn: usize = columns.iter().map(|column| column.rows.len()).sum();
        assert!(
            columns.len() <= MAX_KANBAN_COLUMNS,
            "{} columns",
            columns.len()
        );
        assert!(drawn <= MAX_THUMBNAIL_ROWS, "{drawn} rows");
        assert!(columns.iter().all(|column| !column.rows.is_empty()));
        assert_eq!(hidden, 90 - drawn);
    }

    // แผนที่ที่เส้นชี้ไปจุดที่ไม่มี (RenderPlan สร้างจากภายนอกได้) ต้องข้ามเส้นนั้น ไม่ panic
    #[cfg(feature = "gpui-render")]
    #[test]
    fn map_edges_to_missing_nodes_are_skipped() {
        let positions = [(0.1, 0.1), (0.9, 0.9)];
        let segments = super::gpui_renderer::edge_segments(&positions, &[(0, 1), (0, 5), (7, 1)]);
        assert_eq!(segments, vec![((0.1, 0.1), (0.9, 0.9))]);
    }

    // จุดของโหนดในแผนที่ต้องอยู่บนปลายเส้นพอดี: สองโหนดที่ความสูงเดียวกันมีเส้นแนวนอน
    // แถว pixel ที่เส้นผ่านต้องตรงกับกึ่งกลางแนวตั้งของจุด (คลาดได้ไม่เกิน 1.5 pixel)
    #[cfg(feature = "gpui-render")]
    #[test]
    fn map_dots_sit_on_the_edge_line() {
        let mut plan = probe_plan("Title");
        plan.layout = PlanLayout::Map {
            graph: base_view::layout::MapGraph {
                nodes: vec![
                    base_view::layout::MapNode {
                        path: "a.md".into(),
                        label: "alpha".into(),
                        x: 0.2,
                        y: 0.5,
                    },
                    base_view::layout::MapNode {
                        path: "b.md".into(),
                        label: "beta".into(),
                        x: 0.8,
                        y: 0.5,
                    },
                ],
                edges: vec![(0, 1)],
                hidden: 0,
            },
        };
        let Some(image) = render_or_skip(&plan) else {
            return;
        };
        let (dot_y, line_y) = super::gpui_renderer::dot_and_line_rows(&image, &plan.palette);
        assert!(
            (dot_y - line_y).abs() <= 1.5,
            "dot centre at y={dot_y}, line at y={line_y}"
        );
    }

    #[cfg(feature = "gpui-render")]
    fn render_or_skip(plan: &RenderPlan) -> Option<image::RgbaImage> {
        match render_thumbnail(plan, ThumbnailSize::new(320, 180)) {
            Ok(image) => Some(image),
            // ข้ามเฉพาะกรณี host ไม่มี headless renderer หรือ GPU adapter; error อื่นต้อง fail
            Err(error) if super::is_renderer_unavailable(&error) => {
                eprintln!("skipping: headless renderer unavailable: {error:#}");
                None
            }
            Err(error) => panic!("render_thumbnail failed: {error:#}"),
        }
    }

    #[cfg(feature = "gpui-render")]
    #[test]
    fn gpui_render_produces_non_blank_image() {
        let Some(image) = render_or_skip(&probe_plan("Title")) else {
            return;
        };
        assert_eq!((image.width(), image.height()), (320, 180));
        let drawn = super::painted_pixels(&image, &ThumbnailPalette::default());
        assert!(drawn > 50, "expected painted text pixels, got {drawn}");
    }

    #[cfg(feature = "gpui-render")]
    #[test]
    fn gpui_render_paints_the_column_label() {
        let (Some(with_label), Some(other_label)) = (
            render_or_skip(&probe_plan("Title")),
            render_or_skip(&probe_plan("XXXXXXXXXXXX")),
        ) else {
            return;
        };
        assert!(
            with_label.pixels().ne(other_label.pixels()),
            "column label is not painted into the image"
        );
    }

    // ทุกชนิดวิววาดได้ภาพที่ไม่ว่าง และภาพไม่เหมือนตาราง (ไม่ได้ถูกลดเป็นตาราง)
    #[cfg(feature = "gpui-render")]
    #[test]
    fn gpui_render_draws_each_view_kind() {
        let mut plan = probe_plan("Title");
        plan.rows.push(RenderRow {
            path: "second.md".into(),
            cells: BTreeMap::from([("title".to_owned(), "Second".to_owned())]),
        });
        plan.total_rows = 2;
        let Some(table) = render_or_skip(&plan) else {
            return;
        };
        let graph = base_view::layout::MapGraph {
            nodes: vec![
                base_view::layout::MapNode {
                    path: "probe.md".into(),
                    label: "probe".into(),
                    x: 0.2,
                    y: 0.5,
                },
                base_view::layout::MapNode {
                    path: "second.md".into(),
                    label: "second".into(),
                    x: 0.8,
                    y: 0.5,
                },
            ],
            edges: vec![(0, 1)],
            hidden: 0,
        };
        let layouts = [
            PlanLayout::Cards { image: None },
            PlanLayout::List,
            PlanLayout::Kanban {
                columns: vec![KanbanColumn {
                    key: "todo".into(),
                    rows: plan.rows.clone(),
                    total: 2,
                }],
                hidden: 0,
            },
            PlanLayout::Map { graph },
        ];
        for layout in layouts {
            plan.layout = layout.clone();
            let image =
                render_or_skip(&plan).expect("renderer available for table but not for layout");
            let drawn = super::painted_pixels(&image, &ThumbnailPalette::default());
            assert!(
                drawn > 50,
                "{layout:?}: expected painted pixels, got {drawn}"
            );
            assert!(
                image.pixels().ne(table.pixels()),
                "{layout:?} rendered identical to table"
            );
        }
    }

    // ขนาดภาพต้องตรวจก่อนสร้างหน้าต่าง GPUI: ศูนย์หรือเกินขอบบนคืน error ที่อ่านได้
    #[test]
    fn thumbnail_size_rejects_zero_and_oversized_dimensions() {
        assert!(matches!(
            ThumbnailSize::new(0, 180).validate(),
            Err(ThumbnailSizeError::OutOfRange { .. })
        ));
        assert!(ThumbnailSize::new(320, 0).validate().is_err());
        assert!(
            ThumbnailSize::new(MAX_THUMBNAIL_SIDE + 1, 180)
                .validate()
                .is_err()
        );
        assert!(ThumbnailSize::new(640, 360).validate().is_ok());
    }

    fn vault_with_rows(count: usize) -> (PathBuf, Vec<PathBuf>) {
        let root = unique_temp_dir();
        fs::create_dir_all(&root).unwrap();
        let files = (0..count)
            .map(|index| {
                let name = format!("n{index:03}.md");
                fs::write(root.join(&name), format!("---\ntitle: T{index}\n---\n")).unwrap();
                PathBuf::from(name)
            })
            .collect();
        (root, files)
    }

    fn table_base() -> base_view::BaseFile {
        base_view::BaseFile::parse("views:\n  - type: table\n    name: T\n    order: [title]\n")
            .unwrap()
    }

    // ภาพย่อไม่ส่งแถวเกิน cap เข้า renderer แต่จำนวนจริงยังบอกได้; loader เต็มไม่ถูกจำกัด
    #[test]
    fn thumbnail_rows_are_capped_and_total_is_kept() {
        for (count, expected) in [
            (0, 0),
            (MAX_THUMBNAIL_ROWS, MAX_THUMBNAIL_ROWS),
            (MAX_THUMBNAIL_ROWS + 5, MAX_THUMBNAIL_ROWS),
        ] {
            let (root, files) = vault_with_rows(count);
            let plan = resolve_view(&table_base(), "T", &Vault::new(&root), &files).unwrap();
            assert_eq!(plan.rows.len(), expected, "count {count}");
            assert_eq!(plan.total_rows, count, "count {count}");
            assert_eq!(
                Vault::new(&root).load(&files, &[]).unwrap().rows.len(),
                count
            );
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn plan_carries_vault_root_for_images() {
        let (root, files) = vault_with_rows(1);
        let plan = resolve_view(&table_base(), "T", &Vault::new(&root), &files).unwrap();
        assert_eq!(plan.asset_root, root);
        fs::remove_dir_all(root).unwrap();
    }

    // แถวเต็ม cap ที่ 320x180 ต้องไม่ดัน "+N more" หลุดขอบภาพ: แถวว่าง (ไม่มีตัวอักษร)
    // จึงมีพิกเซลสว่างในแถบล่างได้จากข้อความ footer เท่านั้น
    #[cfg(feature = "gpui-render")]
    #[test]
    fn gpui_render_keeps_more_footer_visible() {
        let mut plan = probe_plan("Title");
        plan.rows = (0..MAX_THUMBNAIL_ROWS)
            .map(|index| RenderRow {
                path: format!("{index}.md"),
                cells: BTreeMap::new(),
            })
            .collect();
        plan.total_rows = MAX_THUMBNAIL_ROWS + 7;
        let Some(image) = render_or_skip(&plan) else {
            return;
        };
        let band = image.height() - 24;
        let lit = image
            .enumerate_pixels()
            .filter(|(_, y, p)| *y >= band && p.0[0] > 100 && p.0[1] > 100)
            .count();
        assert!(
            lit > 10,
            "footer text missing in bottom band ({lit} lit pixels)"
        );
    }

    #[cfg(feature = "gpui-render")]
    /// vault ชั่วคราวที่มีรูปแดงล้วน `red.png` และโน้ต `book.md` ที่ cover เป็นรูปนั้น
    fn red_vault() -> PathBuf {
        let root = unique_temp_dir();
        fs::create_dir_all(&root).unwrap();
        image::RgbaImage::from_pixel(32, 32, image::Rgba([255, 0, 0, 255]))
            .save(root.join("red.png"))
            .unwrap();
        fs::write(root.join("book.md"), "---\ncover: \"[[red.png]]\"\n---\n").unwrap();
        root
    }

    #[cfg(feature = "gpui-render")]
    /// จำนวนจุดสีแดงของภาพย่อ (`None` = host ไม่มี renderer) แล้วลบ vault ทิ้ง
    fn red_pixels(plan: &RenderPlan, root: PathBuf) -> Option<usize> {
        let rendered = render_or_skip(plan);
        // ลบโฟลเดอร์ก่อนตรวจผล: ทั้งกรณีข้าม (host ไม่มี renderer) และกรณี assert ล้ม
        fs::remove_dir_all(root).unwrap();
        let image = rendered?;
        Some(
            image
                .pixels()
                .filter(|p| p.0[0] > 200 && p.0[1] < 60 && p.0[2] < 60)
                .count(),
        )
    }

    // ตารางไม่วาดรูปในช่อง: ช่องที่อ้างรูปสีแดงล้วนแสดงชื่อไฟล์เป็นข้อความ ภาพย่อจึงไม่มีจุดแดงเลย
    #[cfg(feature = "gpui-render")]
    #[test]
    fn gpui_render_shows_image_cells_as_text() {
        let root = red_vault();
        let mut plan = probe_plan("Cover");
        plan.columns = vec![RenderColumn {
            key: "cover".into(),
            label: "Cover".into(),
        }];
        plan.rows[0].cells = BTreeMap::from([("cover".to_owned(), "[[red.png]]".to_owned())]);
        plan.asset_root = root.clone();
        if let Some(red) = red_pixels(&plan, root) {
            assert_eq!(red, 0, "image drawn in a table cell");
        }
    }

    // วิว cards ที่ cover ลิงก์ไปโน้ต book (ตารางอื่น) ซึ่ง cover เป็นรูปแดง: การ์ดวาดรูปของโน้ตนั้น
    // ภาพย่อจึงมีจุดแดง (รูปแสดงที่การ์ด ไม่ใช่ที่ตาราง)
    #[cfg(feature = "gpui-render")]
    #[test]
    fn gpui_render_draws_linked_card_images() {
        let root = red_vault();
        let mut plan = probe_plan("Books");
        plan.rows[0].cells = BTreeMap::from([
            ("title".to_owned(), "Dune".to_owned()),
            ("cover".to_owned(), "[[book]]".to_owned()),
        ]);
        plan.asset_root = root.clone();
        plan.layout = PlanLayout::Cards {
            image: Some("cover".into()),
        };
        if let Some(red) = red_pixels(&plan, root) {
            assert!(red > 50, "expected red card image pixels, got {red}");
        }
    }

    fn unique_temp_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("base-gpui-thumbnail-{nanos}"))
    }

    #[cfg(feature = "gpui-render")]
    #[test]
    fn only_missing_renderer_or_adapter_counts_as_unavailable() {
        assert!(super::is_renderer_unavailable(&anyhow::anyhow!(
            "{}",
            NO_RENDERER
        )));
        assert!(super::is_renderer_unavailable(&anyhow::anyhow!(
            "{}", NO_ADAPTER
        )));
        assert!(!super::is_renderer_unavailable(&anyhow::anyhow!(
            "surface not configured"
        )));
    }
}
