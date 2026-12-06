use crate::expr::{compile, CompiledFilter};
use crate::{dataset::Row, Table};
use serde_yaml::Value;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FilterError {
    #[error("E201: โครงสร้าง filter ไม่ถูกต้อง")]
    Invalid,
    #[error("E502: ยังประเมิน expression ไม่ได้: {0}")]
    Unsupported(String),
}

/// ประเมินโครงสร้าง filter แบบ recursive โดยใช้ callback กับ expression leaf
///
/// # Arguments
///
/// * `filters` - YAML value ที่เป็น expression หรือกลุ่ม `and`, `or`, `not`
/// * `eval` - callback สำหรับประเมิน expression leaf
///
/// # Returns
///
/// ผล boolean หรือ `FilterError::Invalid` เมื่อโครงสร้างไม่ตรง contract
pub fn matches(filters: &Value, eval: &mut dyn FnMut(&str) -> bool) -> Result<bool, FilterError> {
    if let Some(expression) = filters.as_str() {
        return Ok(eval(expression));
    }

    let mapping = filters.as_mapping().ok_or(FilterError::Invalid)?;
    if mapping.len() != 1 {
        return Err(FilterError::Invalid);
    }
    let (key, value) = mapping.iter().next().ok_or(FilterError::Invalid)?;
    let group = key.as_str().ok_or(FilterError::Invalid)?;
    let items = value.as_sequence().ok_or(FilterError::Invalid)?;

    match group {
        "and" => {
            for item in items {
                if !matches(item, eval)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        "or" => {
            for item in items {
                if matches(item, eval)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        "not" if !items.is_empty() => {
            for item in items {
                if matches(item, eval)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        _ => Err(FilterError::Invalid),
    }
}

fn validate(
    filters: &Value,
    cache: &mut HashMap<String, Result<CompiledFilter, String>>,
    empty_row: &Row,
) -> Result<(), FilterError> {
    if let Some(expression) = filters.as_str() {
        let compiled = cache
            .entry(expression.to_owned())
            .or_insert_with(|| compile(expression).map_err(|error| error.to_string()));
        let compiled = compiled
            .as_ref()
            .map_err(|error| FilterError::Unsupported(error.clone()))?;
        match compiled.eval(empty_row) {
            Ok(_) => {}
            Err(crate::expr::ExprError::Formula(error))
                if matches!(error.code.as_str(), "E401" | "E501") =>
            {
                // Type compatibility can depend on a real row (for example,
                // len(status) when status is absent from the validation row).
                // Defer those errors to per-row evaluation.
            }
            Err(error) => return Err(FilterError::Unsupported(error.to_string())),
        }
        return Ok(());
    }

    let mapping = filters.as_mapping().ok_or(FilterError::Invalid)?;
    if mapping.len() != 1 {
        return Err(FilterError::Invalid);
    }
    let (key, value) = mapping.iter().next().ok_or(FilterError::Invalid)?;
    let group = key.as_str().ok_or(FilterError::Invalid)?;
    let items = value.as_sequence().ok_or(FilterError::Invalid)?;
    if group == "not" && items.is_empty() {
        return Err(FilterError::Invalid);
    }
    if !matches!(group, "and" | "or" | "not") {
        return Err(FilterError::Invalid);
    }
    for item in items {
        validate(item, cache, empty_row)?;
    }
    Ok(())
}

/// กรองแถวในตาราง
///
/// - expression ถูก compile ครั้งเดียวต่อข้อความ (cache) แล้ว eval ต่อแถว
/// - โครงสร้าง filter ผิด หรือ expression ที่ประเมินไม่ได้ (เช่น ฟังก์ชันของ
///   Obsidian ที่ยังไม่รองรับ) → คืน `Err` **โดยไม่แก้ตาราง** ให้ผู้เรียกตัดสินใจ
///
/// # Arguments
///
/// * `table` - ตารางที่จะแก้ไขเมื่อการประเมินทุกแถวสำเร็จ
/// * `filters` - YAML filter tree
///
/// # Returns
///
/// `Ok(())` เมื่อกรองสำเร็จ หรือ `FilterError` โดยตารางจะยังไม่ถูกแก้เมื่อ
/// validation/evaluation ล้มเหลว
pub fn apply(table: &mut Table, filters: &Value) -> Result<(), FilterError> {
    let mut cache: HashMap<String, Result<CompiledFilter, String>> = HashMap::new();
    let empty_row = Row {
        path: String::new(),
        cells: BTreeMap::new(),
    };
    validate(filters, &mut cache, &empty_row)?;
    let mut keep = Vec::with_capacity(table.rows.len());

    for row in &table.rows {
        let mut eval_error: Option<String> = None;
        let decision = matches(filters, &mut |expression| {
            let compiled = cache
                .entry(expression.to_owned())
                .or_insert_with(|| compile(expression).map_err(|error| error.to_string()));
            match compiled {
                Ok(compiled) => match compiled.eval(row) {
                    Ok(value) => value,
                    Err(error) => {
                        eval_error = Some(error.to_string());
                        false
                    }
                },
                Err(error) => {
                    eval_error = Some(error.clone());
                    false
                }
            }
        })?;

        if let Some(error) = eval_error {
            return Err(FilterError::Unsupported(error));
        }
        keep.push(decision);
    }

    let mut index = 0;
    table.rows.retain(|_| {
        let decision = keep[index];
        index += 1;
        decision
    });
    Ok(())
}
