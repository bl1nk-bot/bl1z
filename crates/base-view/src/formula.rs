//! คอลัมน์สูตรของ `.base` (`formulas:`) คำนวณด้วย bl1z ต่อแถว แล้วเก็บเป็น `formula.<ชื่อ>`
//!
//! สูตรอ้างสูตรอื่นได้ (`formula.total * 2`) โดยคำนวณตามลำดับการพึ่งพา
//! สูตรที่ syntax ผิดหรือวนอ้างกันคืน error ทั้งชุด; error รายแถวทำให้ช่องนั้นว่าง
//! และถูกรายงานใน [`FormulaReport`] ไม่กลืนเงียบ

use crate::expr::{compile, CompiledExpr};
use crate::Table;
use bl1z::Value;
use std::collections::{BTreeMap, BTreeSet};

/// เพดานเวลารวมของทุกสูตรทุกแถวในตารางเดียว (แต่ละครั้งที่ประเมินมีเพดานของตัวเองอยู่แล้ว
/// แต่ตารางหลายพันแถวที่ชนเพดานทุกแถวจะค้างนานเกินรับได้)
const MAX_TABLE_EVAL_MS: u64 = 2_000;

/// error ระดับสูตร (ทั้งคอลัมน์ใช้ไม่ได้)
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FormulaError {
    #[error("สูตร `{name}` ไม่ถูกต้อง: {message}")]
    Syntax { name: String, message: String },
    #[error("สูตรอ้างกันเป็นวง: {}", .0.join(", "))]
    Cycle(Vec<String>),
    #[error("สูตรทั้งตารางใช้เวลาเกิน {limit_ms}ms (หยุดที่สูตร `{name}`)")]
    Timeout { name: String, limit_ms: u64 },
}

/// error รายแถว: ช่องนั้นถูกปล่อยว่าง
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellError {
    pub formula: String,
    pub path: String,
    pub message: String,
}

/// ค่าที่มีชนิดของคอลัมน์สูตร: path ของแถว → คอลัมน์ `formula.<ชื่อ>` → ค่า
pub type TypedCells = BTreeMap<String, BTreeMap<String, Value>>;

/// ผลการคำนวณสูตรทั้งตาราง
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FormulaReport {
    pub cell_errors: Vec<CellError>,
    /// ค่าที่มีชนิดของทุกช่องสูตร (list ยังเป็น list) ให้ summary ที่นิยามเองใช้
    pub values: TypedCells,
}

/// คำนวณทุกสูตรใส่ทุกแถวของ `table` เป็นคอลัมน์ `formula.<ชื่อ>`
///
/// # Arguments
///
/// * `table` - ตารางที่จะเติมคอลัมน์สูตร
/// * `formulas` - ชื่อสูตร → expression จาก `formulas:` ของ `.base`
/// * `order` - `order:` ของ view: ว่าง = ต่อคอลัมน์สูตรท้าย `table.columns`;
///   มีค่า = คอลัมน์ตาม order อยู่แล้ว สูตรที่ไม่อยู่ใน order คำนวณไว้แต่ไม่แสดง
///
/// # Returns
///
/// รายงาน error รายช่อง หรือ [`FormulaError`] เมื่อสูตร syntax ผิด อ้างกันเป็นวง
/// หรือเวลารวมทั้งตารางเกินเพดาน
///
/// # Examples
///
/// ```
/// use base_view::{dataset::Row, formula, Table};
/// use std::collections::BTreeMap;
/// let mut table = Table {
///     columns: vec![],
///     rows: vec![Row {
///         path: "a.md".into(),
///         cells: BTreeMap::from([("price".into(), "10".into()), ("qty".into(), "3".into())]),
///     }],
/// };
/// let formulas = BTreeMap::from([("total".to_string(), "price * qty".to_string())]);
/// formula::apply(&mut table, &formulas, &[]).unwrap();
/// assert_eq!(table.rows[0].cells["formula.total"], "30");
/// ```
pub fn apply(
    table: &mut Table,
    formulas: &BTreeMap<String, String>,
    order: &[String],
) -> Result<FormulaReport, FormulaError> {
    let mut compiled: BTreeMap<&str, CompiledExpr> = BTreeMap::new();
    for (name, expression) in formulas {
        let expr = compile(expression).map_err(|error| FormulaError::Syntax {
            name: name.clone(),
            message: error.to_string(),
        })?;
        compiled.insert(name.as_str(), expr);
    }

    let mut report = FormulaReport::default();
    let started = std::time::Instant::now();
    let limit = std::time::Duration::from_millis(MAX_TABLE_EVAL_MS);
    // ค่าที่มีชนิดของสูตรก่อนหน้าแยกตามแถว ให้สูตรที่พึ่งกันเห็น list เป็น list
    let mut known: Vec<BTreeMap<String, Value>> = vec![BTreeMap::new(); table.rows.len()];
    for name in evaluation_order(&compiled)? {
        let expr = &compiled[name];
        let column = format!("formula.{name}");
        for (row, known) in table.rows.iter_mut().zip(known.iter_mut()) {
            let cell = match expr.eval_value_with(row, known) {
                Ok(value) => {
                    let cell = value_to_cell(&value);
                    known.insert(column.clone(), value);
                    cell
                }
                Err(error) => {
                    report.cell_errors.push(CellError {
                        formula: name.to_owned(),
                        path: row.path.clone(),
                        message: error.to_string(),
                    });
                    String::new()
                }
            };
            row.cells.insert(column.clone(), cell);
            if started.elapsed() > limit {
                return Err(FormulaError::Timeout {
                    name: name.to_owned(),
                    limit_ms: MAX_TABLE_EVAL_MS,
                });
            }
        }
        // view ที่ไม่ได้ระบุ order แสดงตาม table.columns จึงต้องมีคอลัมน์สูตรด้วย;
        // view ที่ระบุ order แสดงเฉพาะที่เลือก (สูตรที่ไม่ได้เลือกยังอยู่ในแถวให้ filter ใช้)
        if order.is_empty() && !table.columns.contains(&column) {
            table.columns.push(column);
        }
    }
    report.values = table
        .rows
        .iter()
        .map(|row| row.path.clone())
        .zip(known)
        .collect();
    Ok(report)
}

/// ลำดับคำนวณจากการอ้าง `formula.<ชื่อ>` (Kahn; ชื่อเรียงเพื่อผลคงที่)
fn evaluation_order<'a>(
    compiled: &BTreeMap<&'a str, CompiledExpr>,
) -> Result<Vec<&'a str>, FormulaError> {
    let deps: BTreeMap<&'a str, BTreeSet<&'a str>> = compiled
        .iter()
        .map(|(name, expr)| {
            let used = expr
                .dotted_refs()
                .filter_map(|property| property.strip_prefix("formula."))
                .filter_map(|other| compiled.get_key_value(other).map(|(key, _)| *key))
                .collect();
            (*name, used)
        })
        .collect();

    // Kahn แบบคิว: นับจำนวนสูตรที่แต่ละสูตรยังรอ แล้วปล่อยสูตรที่ไม่รอใครทีละตัว
    // (ชื่อน้อยสุดก่อนเพื่อผลคงที่) ทำงานเป็นเส้นตรงตามจำนวนสูตรและการอ้าง
    let mut waiting: BTreeMap<&str, usize> = deps
        .iter()
        .map(|(name, used)| (*name, used.len()))
        .collect();
    let mut users: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (name, used) in &deps {
        for dependency in used {
            users.entry(*dependency).or_default().push(*name);
        }
    }
    let mut ready: BTreeSet<&str> = waiting
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(name, _)| *name)
        .collect();
    let mut order = Vec::with_capacity(deps.len());
    while let Some(name) = ready.pop_first() {
        order.push(name);
        for user in users.get(name).into_iter().flatten() {
            let count = waiting.get_mut(user).expect("every formula is counted");
            *count -= 1;
            if *count == 0 {
                ready.insert(*user);
            }
        }
    }
    if order.len() < deps.len() {
        // รายงานเฉพาะสูตรที่อยู่บนวง (สูตรที่แค่พึ่งวงไม่นับ)
        let done: BTreeSet<&str> = order.iter().copied().collect();
        let on_cycle = deps
            .keys()
            .filter(|name| !done.contains(*name) && reaches(&deps, name, name))
            .map(|name| (*name).to_owned())
            .collect();
        return Err(FormulaError::Cycle(on_cycle));
    }
    Ok(order)
}

/// `from` อ้างถึง `target` ได้ผ่านการพึ่งพาหนึ่งขั้นขึ้นไปหรือไม่
fn reaches(deps: &BTreeMap<&str, BTreeSet<&str>>, from: &str, target: &str) -> bool {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut stack: Vec<&str> = deps.get(from).into_iter().flatten().copied().collect();
    while let Some(name) = stack.pop() {
        if name == target {
            return true;
        }
        if seen.insert(name) {
            stack.extend(deps.get(name).into_iter().flatten().copied());
        }
    }
    false
}

/// ค่าจาก bl1z → ข้อความในช่องตาราง (list คั่น ", " แบบเดียวกับ loader)
///
/// # Arguments
///
/// * `value` - ผลประเมินสูตร
///
/// # Returns
///
/// ข้อความสำหรับช่องตาราง; `null` เป็นข้อความว่าง
///
/// # Examples
///
/// ```
/// use base_view::formula::value_to_cell;
/// use bl1z::Value;
/// assert_eq!(value_to_cell(&Value::Number(30.0)), "30");
/// assert_eq!(value_to_cell(&Value::Null), "");
/// ```
pub fn value_to_cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Array(items) => {
            let cells: Vec<String> = items.iter().map(value_to_cell).collect();
            crate::dataset::join_values(&cells)
        }
        other => other.to_string(),
    }
}
