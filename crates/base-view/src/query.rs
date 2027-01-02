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
    run_on(&read_vault(root)?, base, view, budget)
}

/// โน้ตทั้ง vault ที่อ่านแล้ว ใช้คำนวณได้หลายตารางโดยไม่อ่านดิสก์ซ้ำ
#[derive(Debug, Clone)]
pub struct VaultRows {
    table: Table,
    skipped: Vec<String>,
}

/// อ่านโน้ตทุกไฟล์ใน vault; ไฟล์ที่อ่านส่วนหัวไม่ได้ถูกข้ามและจดชื่อไว้
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
///
/// # Returns
///
/// แถวของโน้ตที่อ่านได้ หรือ [`QueryError`] เมื่ออ่าน vault ไม่ได้
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// assert!(base_view::query::read_vault(dir.path()).is_ok());
/// ```
pub fn read_vault(root: &Path) -> Result<VaultRows, QueryError> {
    let files = dataset::collect_markdown(root).map_err(QueryError::Vault)?;
    let mut skipped = Vec::new();
    let table =
        dataset::load_into(root, &files, &[], Some(&mut skipped)).map_err(QueryError::Dataset)?;
    Ok(VaultRows { table, skipped })
}

/// คำนวณวิวหนึ่งจาก vault ที่อ่านไว้แล้ว
///
/// # Arguments
///
/// * `vault` - ผลของ [`read_vault`]
/// * `base` - ไฟล์ `.base` ที่ parse แล้ว
/// * `view` - วิวใน `base`
/// * `budget` - งบเวลาของการคำนวณสูตร
///
/// # Returns
///
/// ตารางและรายงาน (รวมชื่อไฟล์ที่ถูกข้าม)
///
/// # Examples
///
/// ```
/// use base_view::formula::{TABLE_EVAL_LIMIT, TableBudget};
/// let dir = tempfile::tempdir().unwrap();
/// let vault = base_view::query::read_vault(dir.path()).unwrap();
/// let base = base_view::BaseFile::parse("views:\n  - type: table\n    name: t\n").unwrap();
/// let budget = TableBudget::new(TABLE_EVAL_LIMIT);
/// let (table, _) = base_view::query::run_on(&vault, &base, &base.views[0], &budget).unwrap();
/// assert!(table.rows.is_empty());
/// ```
pub fn run_on(
    vault: &VaultRows,
    base: &BaseFile,
    view: &View,
    budget: &TableBudget,
) -> Result<(Table, FormulaReport), QueryError> {
    let mut table = vault.table.clone();
    if !view.order.is_empty() {
        table.columns = dataset::resolve_order(&view.order, &table.columns);
    }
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
    report.skipped = vault.skipped.clone();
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
