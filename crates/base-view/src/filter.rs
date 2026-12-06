use crate::expr::{compile, CompiledFilter};
use crate::Table;
use serde_yaml::Value;
use std::collections::HashMap;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FilterError {
    #[error("invalid filter structure")]
    Invalid,
    #[error("ยังประเมิน expression ไม่ได้: {0}")]
    Unsupported(String),
}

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
        "not" if items.len() == 1 => Ok(!matches(&items[0], eval)?),
        _ => Err(FilterError::Invalid),
    }
}

/// กรองแถวในตาราง
///
/// - expression ถูก compile ครั้งเดียวต่อข้อความ (cache) แล้ว eval ต่อแถว
/// - โครงสร้าง filter ผิด หรือ expression ที่ประเมินไม่ได้ (เช่น ฟังก์ชันของ
///   Obsidian ที่ยังไม่รองรับ) → คืน `Err` **โดยไม่แก้ตาราง** ให้ผู้เรียกตัดสินใจ
pub fn apply(table: &mut Table, filters: &Value) -> Result<(), FilterError> {
    let mut cache: HashMap<String, Result<CompiledFilter, String>> = HashMap::new();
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
