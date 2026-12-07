//! ล็อก semantics ของ `date_diff` ให้เท่าเดิมหลัง migrate jiff 0.2 → 1.1
//!
//! - หน่วยคงที่ (days/hours/minutes) = ผลต่างจริงเป็นทศนิยม ไม่ปัดเป็นจำนวนเต็ม
//! - หน่วยปฏิทิน (months/years) = คิดตามปฏิทินจริง ไม่ใช่ 30/365 วัน
//! - ค่าติดลบต้องได้ค่าติดลบ (ทิศทาง dt1 → dt2)

use bl1z::builtins::date::date_diff;
use bl1z::{FunctionRegistry, Value};

fn diff(a: &str, b: &str, unit: &str) -> f64 {
    let args = vec![
        Value::String(a.to_string()),
        Value::String(b.to_string()),
        Value::String(unit.to_string()),
    ];
    let registry = FunctionRegistry::new();
    match (date_diff().call)(&args, &registry).expect("date_diff") {
        Value::Number(value) => value,
        other => panic!("expected number, got {other:?}"),
    }
}

#[test]
fn fixed_units_keep_fractional_precision() {
    assert_eq!(
        diff("2023-01-01T00:00:00Z", "2023-01-02T12:00:00Z", "days"),
        1.5
    );
    assert_eq!(
        diff("2023-01-01T00:00:00Z", "2023-01-01T06:30:00Z", "hours"),
        6.5
    );
    assert_eq!(
        diff("2023-01-01T00:00:00Z", "2023-01-01T00:45:00Z", "minutes"),
        45.0
    );
}

#[test]
fn negative_direction_is_preserved() {
    assert_eq!(diff("2023-01-05", "2023-01-01", "days"), -4.0);
}

#[test]
fn months_follow_the_calendar() {
    assert_eq!(diff("2024-01-15", "2024-03-15", "months"), 2.0);
}

#[test]
fn years_follow_the_calendar_including_leap_years() {
    // 29 ก.พ. 2020 → 28 ก.พ. 2021 = 1 ปีเต็ม
    assert_eq!(diff("2020-02-29", "2021-02-28", "years"), 1.0);
    assert_eq!(diff("2020-01-01", "2022-01-01", "years"), 2.0);
}
