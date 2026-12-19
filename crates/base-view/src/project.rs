//! Projection operations: เรียงลำดับ จำกัดจำนวนแถว และจัดกลุ่มตาม
//! `views[].sort` / `limit` / `groupBy` / `groupOrder`
//!
//! ค่าว่าง/ไม่มี property อยู่ท้ายเสมอ ไม่ว่า direction จะเป็นอะไร

use crate::dataset::Row;
use crate::obsidian::{GroupBy, Sort};
use crate::Table;
use std::cmp::Ordering;

/// เรียงแถวตาม `sort` หลายคีย์ (คีย์แรกเป็นหลัก) โดยค่าว่างอยู่ท้ายเสมอ
/// และเปรียบเทียบตัวเลขก่อนข้อความเมื่อทั้งสองค่ามีชนิดเดียวกัน
pub fn apply_sort(table: &mut Table, sort: &[Sort]) {
    if sort.is_empty() {
        return;
    }
    table.rows.sort_by(|left, right| {
        for spec in sort {
            let descending = spec
                .direction
                .as_deref()
                .is_some_and(|direction| direction.eq_ignore_ascii_case("desc"));
            let ordering = compare(
                left.cells.get(&spec.property).map(String::as_str),
                right.cells.get(&spec.property).map(String::as_str),
                descending,
            );
            if ordering != Ordering::Equal {
                return ordering;
            }
        }
        Ordering::Equal
    });
}

/// เก็บแถวแรกสุดไม่เกิน `limit` แถว; เมื่อไม่มี limit จะไม่ตัดแถว
pub fn apply_limit(table: &mut Table, limit: Option<usize>) {
    if let Some(limit) = limit {
        table.rows.truncate(limit);
    }
}

/// กลุ่มแถวที่มีค่า property ของ `groupBy` เท่ากัน (key ว่าง = ไม่มีค่า)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowGroup {
    pub key: String,
    pub rows: Vec<Row>,
}

/// จัดกลุ่มแถวตาม `groupBy`; ค่าที่อยู่ใน `group_order` มาก่อนตามลำดับนั้น
/// ที่เหลือเรียงตาม direction (ค่าเริ่มต้น asc) และกลุ่มค่าว่างอยู่ท้ายเสมอ
/// แถวในกลุ่มคงลำดับเดิม (หลัง sort ของ view)
///
/// # Arguments
///
/// * `table` - ตารางหลัง filter/sort/limit
/// * `group_by` - property และ direction จาก `groupBy:` ของ view
/// * `group_order` - ค่าจาก `groupOrder:` ที่ต้องมาก่อน
///
/// # Returns
///
/// กลุ่มตามลำดับที่ต้องแสดง
///
/// # Examples
///
/// ```
/// use base_view::{dataset::Row, group_rows, GroupBy, Table};
/// use std::collections::BTreeMap;
/// let row = |s: &str| Row { path: s.into(), cells: BTreeMap::from([("status".into(), s.into())]) };
/// let table = Table { columns: vec![], rows: vec![row("todo"), row("done")] };
/// let by = GroupBy { property: "status".into(), direction: None };
/// let keys: Vec<_> = group_rows(&table, &by, None).into_iter().map(|g| g.key).collect();
/// assert_eq!(keys, ["done", "todo"]);
/// ```
pub fn group_rows(
    table: &Table,
    group_by: &GroupBy,
    group_order: Option<&[serde_yaml::Value]>,
) -> Vec<RowGroup> {
    let mut groups: Vec<RowGroup> = Vec::new();
    for row in &table.rows {
        let key = row
            .cells
            .get(&group_by.property)
            .map(|value| value.trim().to_owned())
            .unwrap_or_default();
        match groups.iter_mut().find(|group| group.key == key) {
            Some(group) => group.rows.push(row.clone()),
            None => groups.push(RowGroup {
                key,
                rows: vec![row.clone()],
            }),
        }
    }

    let pinned: Vec<String> = group_order
        .unwrap_or_default()
        .iter()
        .filter_map(|value| match value {
            serde_yaml::Value::String(text) => Some(text.clone()),
            serde_yaml::Value::Number(number) => Some(number.to_string()),
            serde_yaml::Value::Bool(flag) => Some(flag.to_string()),
            _ => None,
        })
        .collect();
    let descending = group_by
        .direction
        .as_deref()
        .is_some_and(|direction| direction.eq_ignore_ascii_case("desc"));
    groups.sort_by(|left, right| {
        let rank = |key: &str| pinned.iter().position(|value| value == key);
        match (rank(&left.key), rank(&right.key)) {
            (Some(l), Some(r)) => l.cmp(&r),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => compare(Some(&left.key), Some(&right.key), descending),
        }
    });
    groups
}

fn compare(left: Option<&str>, right: Option<&str>, descending: bool) -> Ordering {
    let left = left.unwrap_or_default().trim();
    let right = right.unwrap_or_default().trim();

    match (left.is_empty(), right.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            let ordering = compare_values(left, right);
            if descending {
                ordering.reverse()
            } else {
                ordering
            }
        }
    }
}

fn compare_values(left: &str, right: &str) -> Ordering {
    // จัดตัวเลขก่อนข้อความ และวาง NaN ไว้ท้าย
    #[derive(Clone, Copy)]
    enum Value<'a> {
        Number(f64),
        Text(&'a str),
        Nan,
    }

    fn classify(value: &str) -> Value<'_> {
        match value.parse::<f64>() {
            Ok(number) if number.is_nan() => Value::Nan,
            Ok(number) => Value::Number(number),
            Err(_) => Value::Text(value),
        }
    }

    let left = classify(left);
    let right = classify(right);
    let rank = |value: Value<'_>| match value {
        Value::Number(_) => 0,
        Value::Text(_) => 1,
        Value::Nan => 2,
    };

    match rank(left).cmp(&rank(right)) {
        Ordering::Equal => match (left, right) {
            (Value::Number(left), Value::Number(right)) => {
                left.partial_cmp(&right).unwrap_or(Ordering::Equal)
            }
            (Value::Text(left), Value::Text(right)) => {
                left.to_lowercase().cmp(&right.to_lowercase())
            }
            (Value::Nan, Value::Nan) => Ordering::Equal,
            _ => unreachable!("equal ranks have matching value classes"),
        },
        ordering => ordering,
    }
}
