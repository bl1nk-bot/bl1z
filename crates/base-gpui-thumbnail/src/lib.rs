//! Base linked-data resolution and embedded thumbnail rendering.
//!
//! The resolver deliberately depends on `base-view` only. GPUI is an optional
//! adapter so the Base schema and dataset pipeline remain reusable and testable.

use base_view::dataset::DatasetError;
use base_view::{apply_limit, apply_sort, BaseFile, FilterError, Table, Vault, View};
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

/// Fixed-layout input produced from a Base view and its linked files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderPlan {
    pub view_name: String,
    pub columns: Vec<RenderColumn>,
    pub rows: Vec<RenderRow>,
    /// ช่องสูตรที่คำนวณไม่ได้ (ช่องนั้นว่าง) ให้ผู้เรียกแจ้งผู้ใช้
    pub cell_errors: Vec<base_view::formula::CellError>,
}

/// Errors crossing the Base-to-embed boundary.
#[derive(Debug, thiserror::Error)]
pub enum ThumbnailError {
    #[error("Base view not found: {0}")]
    ViewNotFound(String),
    #[error("Base view `{view}` has type `{kind}`; thumbnails render only `table` views")]
    UnsupportedView { view: String, kind: String },
    #[error("dataset resolution failed: {0}")]
    Dataset(#[from] DatasetError),
    #[error("Base filter evaluation failed: {0}")]
    Filter(#[from] FilterError),
    #[error("Base formula failed: {0}")]
    Formula(#[from] base_view::formula::FormulaError),
}

/// ประกอบ view หนึ่งของ `.base` กับไฟล์ใน `Vault` เป็นตารางที่พร้อมวาด
///
/// คำนวณสูตร, ใช้ filter ของ `.base` และของ view, เลือกคอลัมน์ตาม order, เรียง และจำกัดจำนวน
/// render เฉพาะ view ชนิด `table`; ชนิดอื่นคืน [`ThumbnailError::UnsupportedView`]
/// แทนการ flattened เป็นตาราง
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
    if view.kind != "table" {
        return Err(ThumbnailError::UnsupportedView {
            view: view.name.clone(),
            kind: view.kind.clone(),
        });
    }

    let (table, cell_errors) = resolve_table(vault, files, base, view)?;
    let columns = resolve_columns(base, view, &table);
    let rows = table
        .rows
        .into_iter()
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

#[cfg(feature = "gpui-render")]
mod gpui_renderer;

#[cfg(feature = "gpui-render")]
pub use gpui_renderer::{
    is_renderer_unavailable, render_thumbnail, ThumbnailSize, BACKGROUND, NO_ADAPTER, NO_RENDERER,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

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

    #[test]
    fn rejects_non_table_views() {
        let base = base_view::BaseFile::parse(
            "views:\n  - type: card\n    name: Cards\n    order: [title]\n",
        )
        .unwrap();
        let root = unique_temp_dir();
        fs::create_dir_all(&root).unwrap();
        let error = resolve_view(&base, "Cards", &Vault::new(&root), &[]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Base view `Cards` has type `card`; thumbnails render only `table` views"
        );
        assert!(matches!(
            error,
            ThumbnailError::UnsupportedView { ref view, ref kind }
                if view == "Cards" && kind == "card"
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
        }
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
        let drawn = super::gpui_renderer::non_background_pixels(&image);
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
