use crate::Table;
use serde_yaml::Value;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("invalid filter")]
pub struct FilterError;

pub fn matches(filters: &Value, eval: &mut dyn FnMut(&str) -> bool) -> Result<bool, FilterError> {
    if let Some(expression) = filters.as_str() {
        return Ok(eval(expression));
    }

    let mapping = filters.as_mapping().ok_or(FilterError)?;
    if mapping.len() != 1 {
        return Err(FilterError);
    }
    let (key, value) = mapping.iter().next().ok_or(FilterError)?;
    let group = key.as_str().ok_or(FilterError)?;
    let items = value.as_sequence().ok_or(FilterError)?;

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
        _ => Err(FilterError),
    }
}

/// กรองแถวในตาราง: expression ที่ error ถือว่าไม่ผ่าน (แถวนั้นถูกตัดออก)
pub fn apply(table: &mut Table, filters: &Value) -> Result<(), FilterError> {
    table.rows.retain(|row| {
        matches(filters, &mut |expression| {
            crate::expr::eval_bool(expression, row).unwrap_or(false)
        })
        .unwrap_or(false)
    });
    Ok(())
}
