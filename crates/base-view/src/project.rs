//! Projection operations: เรียงลำดับและจำกัดจำนวนแถวตาม `views[].sort`/`limit`
//!
//! ค่าว่าง/ไม่มี property อยู่ท้ายเสมอ ไม่ว่า direction จะเป็นอะไร

use crate::obsidian::Sort;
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
