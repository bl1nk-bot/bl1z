//! สรุปท้ายคอลัมน์ตาม `summaries:` ของ view (ชื่อ built-in ของ Obsidian หรือสูตรที่นิยามเอง)
//!
//! สูตรที่นิยามเองอยู่ใน `summaries:` ระดับไฟล์ และได้ตัวแปร `values` เป็น list ของค่า
//! ที่ไม่ว่างในคอลัมน์นั้น เช่น `max(values)`

use crate::formula::value_to_cell;
use crate::Table;
use bl1z::{evaluate, parse, tokenize, Context, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SummaryError {
    #[error("ไม่รู้จัก summary `{0}`")]
    Unknown(String),
    #[error("summary `{name}` คำนวณไม่ได้: {message}")]
    Formula { name: String, message: String },
}

/// คำนวณ summary ของแต่ละคอลัมน์ใน `view_summaries` (คอลัมน์ → ชื่อ summary)
///
/// # Arguments
///
/// * `table` - ตารางหลัง filter/sort/limit
/// * `view_summaries` - คอลัมน์ → ชื่อ summary จาก `summaries:` ของ view
/// * `custom` - ชื่อ → สูตร จาก `summaries:` ระดับไฟล์ (ใช้ตัวแปร `values`)
///
/// # Returns
///
/// คอลัมน์ → ข้อความสรุป หรือ [`SummaryError`] เมื่อไม่รู้จักชื่อหรือสูตรคำนวณไม่ได้
///
/// # Examples
///
/// ```
/// use base_view::{dataset::Row, summary, Table};
/// use std::collections::BTreeMap;
/// let row = |p: &str| Row { path: "a.md".into(), cells: BTreeMap::from([("price".into(), p.into())]) };
/// let table = Table { columns: vec!["price".into()], rows: vec![row("2"), row("3")] };
/// let view = BTreeMap::from([("price".to_string(), "Sum".to_string())]);
/// let out = summary::compute(&table, &view, &BTreeMap::new()).unwrap();
/// assert_eq!(out["price"], "5");
/// ```
pub fn compute(
    table: &Table,
    view_summaries: &BTreeMap<String, String>,
    custom: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, SummaryError> {
    let mut out = BTreeMap::new();
    for (column, name) in view_summaries {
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
            Some(expression) => custom_summary(name, expression, &values)?,
            None => builtin(name, &values).ok_or_else(|| SummaryError::Unknown(name.clone()))?,
        };
        out.insert(column.clone(), result);
    }
    Ok(out)
}

fn builtin(name: &str, values: &[&str]) -> Option<String> {
    let filled: Vec<&str> = values.iter().copied().filter(|v| !v.is_empty()).collect();
    let numbers: Vec<f64> = filled.iter().filter_map(|v| v.parse().ok()).collect();
    let count = |n: usize| Some(n.to_string());
    let number = |n: Option<f64>| Some(n.map(format_number).unwrap_or_default());
    match name {
        "Sum" => number(Some(numbers.iter().sum())),
        "Average" => number((!numbers.is_empty()).then(|| mean(&numbers))),
        "Min" => number(numbers.iter().copied().reduce(f64::min)),
        "Max" => number(numbers.iter().copied().reduce(f64::max)),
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
        // วันที่แบบ ISO เทียบด้วยข้อความได้ตรงลำดับเวลา
        "Earliest" => Some(
            filled
                .iter()
                .min()
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        "Latest" => Some(
            filled
                .iter()
                .max()
                .map(|v| v.to_string())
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

fn custom_summary(name: &str, expression: &str, values: &[&str]) -> Result<String, SummaryError> {
    let fail = |message: String| SummaryError::Formula {
        name: name.to_owned(),
        message,
    };
    let ast = tokenize(expression)
        .and_then(|tokens| parse(&tokens))
        .map_err(|error| fail(error.to_string()))?;
    let mut context = Context::new();
    context.set(
        "values",
        Value::Array(
            values
                .iter()
                .filter(|v| !v.is_empty())
                .map(|v| crate::expr::typed(Some(v)))
                .collect(),
        ),
    );
    let value = evaluate(&ast, &context, &crate::expr::registry())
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
