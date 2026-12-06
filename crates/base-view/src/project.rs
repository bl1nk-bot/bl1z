//! Projection operations: เรียงลำดับและจำกัดจำนวนแถวตาม `views[].sort`/`limit`
//!
//! ค่าว่าง/ไม่มี property อยู่ท้ายเสมอ ไม่ว่า direction จะเป็นอะไร

use crate::obsidian::Sort;
use crate::Table;
use std::cmp::Ordering;

/// เรียงแถวตาม `sort` หลายคีย์ (คีย์แรกเป็นหลัก)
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

/// เก็บแถวแรกสุด `limit` แถว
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
    if let (Ok(left), Ok(right)) = (left.parse::<f64>(), right.parse::<f64>()) {
        return left.partial_cmp(&right).unwrap_or(Ordering::Equal);
    }
    left.to_lowercase().cmp(&right.to_lowercase())
}
