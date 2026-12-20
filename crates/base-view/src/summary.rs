//! สรุปท้ายคอลัมน์ตาม `summaries:` ของ view (ชื่อ built-in ของ Obsidian หรือสูตรที่นิยามเอง)
//!
//! สูตรที่นิยามเองอยู่ใน `summaries:` ระดับไฟล์ และได้ตัวแปร `values` เป็น list ของทุกค่า
//! ในคอลัมน์นั้น (ค่าว่างเป็น null ตามสเปก Obsidian) เช่น `max(values)`

use crate::formula::{value_to_cell, TableBudget, TypedCells};
use crate::Table;
use bl1z::builtins::date::parse_timestamp;
use bl1z::{evaluate_with_config, parse_formula_with_config, Context, Value};
use std::collections::{BTreeMap, BTreeSet};

/// error ของ summary ระดับตาราง
///
/// # Arguments
///
/// * `Unknown(name)` - ชื่อ summary ที่ไม่รู้จัก
/// * `name` / `message` - ชื่อ summary และสาเหตุที่คำนวณไม่ได้
///
/// # Returns
///
/// ค่า error ที่ [`compute`] ใช้รายงานรายคอลัมน์
///
/// # Examples
///
/// ```
/// use base_view::summary::SummaryError;
/// let err = SummaryError::Unknown("median".into());
/// assert!(err.to_string().contains("median"));
/// ```
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum SummaryError {
    #[error("ไม่รู้จัก summary `{0}`")]
    Unknown(String),
    #[error("summary `{name}` คำนวณไม่ได้: {message}")]
    Formula { name: String, message: String },
    #[error("summary ทั้งตารางใช้เวลาเกิน {limit_ms}ms คอลัมน์นี้จึงไม่ได้คำนวณ")]
    Timeout { name: String, limit_ms: u64 },
    #[error("คอลัมน์ `{column}` มี summary มากกว่าหนึ่งอัน (เขียนทั้งชื่อเปล่าและชื่อที่มี `note.`)")]
    Duplicate { column: String },
}

/// คำนวณ summary ของแต่ละคอลัมน์ใน `view_summaries` (คอลัมน์ → ชื่อ summary)
///
/// # Arguments
///
/// * `table` - ตารางหลัง filter/sort/limit
/// * `view_summaries` - คอลัมน์ → ชื่อ summary จาก `summaries:` ของ view
/// * `custom` - ชื่อ → สูตร จาก `summaries:` ระดับไฟล์ (ใช้ตัวแปร `values`)
/// * `typed` - ค่าที่มีชนิดของคอลัมน์สูตรจาก [`crate::formula::FormulaReport::values`]
///   (list ของสูตรเข้าถึง `values` เป็น list ไม่ใช่ข้อความ)
/// * `budget` - งบเวลาของรอบเดียวกับที่ส่งให้ [`crate::formula::apply`]
///
/// # Returns
///
/// คอลัมน์ → ข้อความสรุป หรือ [`SummaryError`] ของคอลัมน์นั้นเมื่อไม่รู้จักชื่อหรือสูตรคำนวณไม่ได้
/// (คอลัมน์ที่เสียไม่ทำให้คอลัมน์อื่นหาย); ทุก summary ใช้ `budget` ก้อนเดียวกับสูตร
/// ที่นิยามเองถูกตัดเมื่องบหมด คอลัมน์ที่ถูกตัดหรือถึงคิวหลังงบหมดได้ [`SummaryError::Timeout`]
///
/// # Examples
///
/// ```
/// use base_view::{dataset::Row, summary, Table};
/// use std::collections::BTreeMap;
/// let row = |p: &str| Row { path: "a.md".into(), cells: BTreeMap::from([("price".into(), p.into())]) };
/// let table = Table { columns: vec!["price".into()], rows: vec![row("2"), row("3")] };
/// let view = BTreeMap::from([("price".to_string(), "Sum".to_string())]);
/// let budget = base_view::formula::TableBudget::new(base_view::formula::TABLE_EVAL_LIMIT);
/// let out = summary::compute(&table, &view, &BTreeMap::new(), &BTreeMap::new(), &budget);
/// assert_eq!(out["price"], Ok("5".to_string()));
/// ```
pub fn compute(
    table: &Table,
    view_summaries: &BTreeMap<String, String>,
    custom: &BTreeMap<String, String>,
    typed: &TypedCells,
    budget: &TableBudget,
) -> BTreeMap<String, Result<String, SummaryError>> {
    let mut out = BTreeMap::new();
    // สูตรที่นิยามเองแปลครั้งเดียวต่อชื่อ แม้หลายคอลัมน์จะใช้สูตรเดียวกัน
    let mut compiled: BTreeMap<&str, Result<bl1z::ast::SpannedExpr, String>> = BTreeMap::new();
    // `note.price` แบบ Obsidian คือคอลัมน์ `price`: คอลัมน์ที่ถูกเขียนสองชื่อแจ้งว่าซ้ำ ไม่เลือกเอง
    let mut written_names: BTreeMap<&str, usize> = BTreeMap::new();
    for written in view_summaries.keys() {
        *written_names
            .entry(crate::project::note_property(written))
            .or_default() += 1;
    }
    for (written, name) in view_summaries {
        let column = crate::project::note_property(written);
        if written_names.get(column).is_some_and(|count| *count > 1) {
            out.insert(
                column.to_owned(),
                Err(SummaryError::Duplicate {
                    column: column.to_owned(),
                }),
            );
            continue;
        }
        // งบหมดแล้ว = ไม่ไล่แถวต่อ ทั้ง built-in และที่นิยามเอง (.base ใส่ summary ได้ไม่จำกัด)
        if budget.exceeded() {
            out.insert(
                column.to_owned(),
                Err(SummaryError::Timeout {
                    name: name.clone(),
                    limit_ms: budget.limit_ms(),
                }),
            );
            continue;
        }
        let values: Vec<&str> = table
            .rows
            .iter()
            .map(|row| {
                row.cells
                    .get(column)
                    .map(String::as_str)
                    .unwrap_or("")
                    .trim()
            })
            .collect();
        let result = match custom.get(name) {
            Some(expression) => {
                // ตรวจความยาวก่อนแปล (สูตรยาวเกินเพดานของ engine ไม่ถูกแปลเลย)
                let ast = compiled.entry(name.as_str()).or_insert_with(|| {
                    parse_formula_with_config(expression, &crate::expr::eval_config())
                        .map_err(|error| error.to_string())
                });
                // ช่องสูตรใช้ค่าที่มีชนิดจากตอนคำนวณ (list ยังเป็น list); ช่องอื่นแปลงจากข้อความ
                let typed_values = table
                    .rows
                    .iter()
                    .zip(&values)
                    .map(|(row, raw)| {
                        match typed.get(&row.path).and_then(|cells| cells.get(column)) {
                            Some(value) => value.clone(),
                            None if raw.is_empty() => Value::Null,
                            None => crate::expr::cell_value(column, Some(raw)),
                        }
                    })
                    .collect();
                // ใช้ได้ไม่เกินเวลาที่ยังเหลือ: ถ้าถูกตัดเพราะงบหมดคือหมดเวลาของตาราง
                match custom_summary(name, ast, typed_values, budget.remaining()) {
                    Err(_) if budget.exceeded() => Err(SummaryError::Timeout {
                        name: name.clone(),
                        limit_ms: budget.limit_ms(),
                    }),
                    result => result,
                }
            }
            None => builtin(name, &values).ok_or_else(|| SummaryError::Unknown(name.clone())),
        };
        out.insert(column.to_owned(), result);
    }
    out
}

fn builtin(name: &str, values: &[&str]) -> Option<String> {
    let filled: Vec<&str> = values.iter().copied().filter(|v| !v.is_empty()).collect();
    // ค่าที่ไม่ใช่ตัวเลขจริง (NaN, inf) ถูกข้ามเงียบ ๆ เหมือน Excel/Notion
    let numbers: Vec<f64> = filled
        .iter()
        .filter_map(|v| v.parse::<f64>().ok())
        .filter(|n| n.is_finite())
        .collect();
    // ข้อความวันที่ parse เฉพาะเมื่อสรุปที่ขอใช้ (Range/Earliest/Latest) ไม่ต้องเสียเวลาทุกคอลัมน์
    let dates = || -> Vec<(jiff::Timestamp, &str)> {
        filled
            .iter()
            .filter_map(|v| parse_timestamp(v).ok().map(|at| (at, *v)))
            .collect()
    };
    let count = |n: usize| Some(n.to_string());
    let number = |n: Option<f64>| Some(n.map(format_number).unwrap_or_default());
    match name {
        "Sum" => number(Some(numbers.iter().sum())),
        "Average" => number((!numbers.is_empty()).then(|| mean(&numbers))),
        "Min" => number(numbers.iter().copied().reduce(f64::min)),
        "Max" => number(numbers.iter().copied().reduce(f64::max)),
        // ตัวเลขใช้ max − min; คอลัมน์วันที่ใช้ Latest − Earliest ตามสเปก Obsidian
        "Range" if numbers.is_empty() && !dates().is_empty() => Some(date_range(&dates())),
        "Range" => number(
            numbers
                .iter()
                .copied()
                .reduce(f64::max)
                .zip(numbers.iter().copied().reduce(f64::min))
                .map(|(max, min)| max - min),
        ),
        "Median" => number(median(&numbers)),
        // ส่วนเบี่ยงเบนมาตรฐานของประชากร (หารด้วย n)
        "Stddev" => number((!numbers.is_empty()).then(|| {
            let m = mean(&numbers);
            (numbers.iter().map(|x| (x - m).powi(2)).sum::<f64>() / numbers.len() as f64).sqrt()
        })),
        // เทียบเป็นเวลา (offset ต่างกันก็ถูก) แล้วแสดงข้อความเดิมของค่านั้น
        "Earliest" => Some(
            dates()
                .iter()
                .min_by_key(|(at, _)| *at)
                .map(|(_, raw)| raw.to_string())
                .unwrap_or_default(),
        ),
        "Latest" => Some(
            dates()
                .iter()
                .max_by_key(|(at, _)| *at)
                .map(|(_, raw)| raw.to_string())
                .unwrap_or_default(),
        ),
        "Checked" => count(
            filled
                .iter()
                .filter(|v| v.eq_ignore_ascii_case("true"))
                .count(),
        ),
        "Unchecked" => count(
            filled
                .iter()
                .filter(|v| v.eq_ignore_ascii_case("false"))
                .count(),
        ),
        "Empty" => count(values.len() - filled.len()),
        "Filled" => count(filled.len()),
        "Unique" => count(filled.iter().collect::<BTreeSet<_>>().len()),
        _ => None,
    }
}

/// ระยะห่างระหว่างวันที่เก่าสุดกับใหม่สุด เช่น `2d 9h` (นับวันตามปฏิทิน UTC)
fn date_range(dates: &[(jiff::Timestamp, &str)]) -> String {
    let utc = |at: &jiff::Timestamp| at.to_zoned_datetime(jiff::tz::TimeZone::UTC);
    let earliest = dates.iter().map(|(at, _)| at).min().map(utc);
    let latest = dates.iter().map(|(at, _)| at).max().map(utc);
    match earliest.zip(latest) {
        Some((earliest, latest)) => latest
            .since((jiff::Unit::Day, &earliest))
            .map(|span| span.to_friendly())
            .unwrap_or_default(),
        None => String::new(),
    }
}

fn custom_summary(
    name: &str,
    ast: &Result<bl1z::ast::SpannedExpr, String>,
    values: Vec<Value>,
    max_time: std::time::Duration,
) -> Result<String, SummaryError> {
    let fail = |message: String| SummaryError::Formula {
        name: name.to_owned(),
        message,
    };
    let ast = ast.as_ref().map_err(|message| fail(message.clone()))?;
    let mut context = Context::new();
    context.set("values", Value::Array(values));
    let value = evaluate_with_config(
        ast,
        &context,
        &crate::expr::registry(),
        &crate::expr::eval_config_within(max_time),
    )
    .map_err(|error| fail(error.to_string()))?;
    Ok(value_to_cell(&value))
}

fn mean(numbers: &[f64]) -> f64 {
    numbers.iter().sum::<f64>() / numbers.len() as f64
}

fn median(numbers: &[f64]) -> Option<f64> {
    if numbers.is_empty() {
        return None;
    }
    let mut sorted = numbers.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = sorted.len() / 2;
    Some(if sorted.len().is_multiple_of(2) {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    } else {
        sorted[mid]
    })
}

fn format_number(number: f64) -> String {
    Value::Number(number).to_string()
}
