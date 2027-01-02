//! รันวิวของ `.base` เป็นตาราง: สูตร → ตัวกรอง → เรียง → จำกัดจำนวน
//!
//! เส้นทางเดียวที่ GUI และ CLI ใช้ร่วมกัน

use crate::dataset::{self, DatasetError, Table};
use crate::filter::{self, FilterError};
use crate::formula::{self, FormulaError, FormulaReport, TableBudget};
use crate::obsidian::{BaseFile, View};
use std::path::{Path, PathBuf};

/// ขั้นที่รันวิวไม่สำเร็จ
#[derive(Debug, thiserror::Error)]
pub enum QueryError {
    /// อ่านรายการไฟล์ใน vault ไม่ได้
    #[error("{0}")]
    Vault(DatasetError),
    /// อ่านข้อมูลจากไฟล์ไม่ได้
    #[error("{0}")]
    Dataset(DatasetError),
    /// สูตรใช้ไม่ได้
    #[error("{0}")]
    Formula(FormulaError),
    /// ตัวกรองใช้ไม่ได้
    #[error("{0}")]
    Filter(FilterError),
}

/// โหลดข้อมูลของ vault ตามวิว
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
/// * `base` - ไฟล์ `.base` ที่ parse แล้ว
/// * `view` - วิวที่จะรัน
/// * `budget` - งบเวลาประเมินสูตร
///
/// # Returns
///
/// ตารางและรายงานสูตร
///
/// # Examples
///
/// ```
/// use base_view::formula::{TableBudget, TABLE_EVAL_LIMIT};
/// let dir = tempfile::tempdir().unwrap();
/// std::fs::write(dir.path().join("a.md"), "---\nn: 2\n---\n").unwrap();
/// let base = base_view::BaseFile::parse("views:\n  - type: table\n    name: T\n").unwrap();
/// let budget = TableBudget::new(TABLE_EVAL_LIMIT);
/// let (table, _) = base_view::query::run(dir.path(), &base, &base.views[0], &budget).unwrap();
/// assert_eq!(table.rows.len(), 1);
/// ```
pub fn run(
    root: &Path,
    base: &BaseFile,
    view: &View,
    budget: &TableBudget,
) -> Result<(Table, FormulaReport), QueryError> {
    let files = dataset::collect_markdown(root).map_err(QueryError::Vault)?;
    let mut table = dataset::load(root, &files, &view.order).map_err(QueryError::Dataset)?;
    // คอลัมน์ชื่อตาม Obsidian (`file.links`) เติมจากช่องที่ loader เก็บ
    for name in &view.order {
        let source = crate::expr::cell_name(name);
        if source != name {
            for row in &mut table.rows {
                if let Some(value) = row.cells.get(source).cloned() {
                    row.cells.insert(name.clone(), value);
                }
            }
        }
    }
    // สูตรก่อน filter เพราะ filter อ้าง `formula.*` ได้
    let mut report = formula::apply(&mut table, &base.formulas, &view.order, budget)
        .map_err(QueryError::Formula)?;
    for filters in [base.filters.as_ref(), view.filters.as_ref()]
        .into_iter()
        .flatten()
    {
        filter::apply(&mut table, filters).map_err(QueryError::Filter)?;
    }
    // รายงานเฉพาะช่องของแถวที่ยังแสดง โน้ตที่ถูกกรองออกไม่นับเป็น error
    report
        .cell_errors
        .retain(|error| table.rows.iter().any(|row| row.path == error.path));
    crate::apply_sort(&mut table, &view.sort);
    crate::apply_limit(&mut table, view.limit);
    Ok((table, report))
}

/// ไฟล์ `.base` ทั้งหมดใต้ `root` (ข้ามโฟลเดอร์ที่ขึ้นต้นด้วย `.`)
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
///
/// # Returns
///
/// path สัมพัทธ์จาก `root` เรียงตามชื่อ
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// std::fs::write(dir.path().join("t.base"), "").unwrap();
/// assert_eq!(base_view::query::base_files(dir.path()).unwrap().len(), 1);
/// ```
pub fn base_files(root: &Path) -> Result<Vec<PathBuf>, DatasetError> {
    dataset::collect_files(root, |path| path.extension().is_some_and(|e| e == "base"))
}
