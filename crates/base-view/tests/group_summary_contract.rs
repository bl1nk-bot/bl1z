//! contract: `groupBy`, `groupOrder` และ `summaries` ของ view ถูกใช้งานจริง

use base_view::dataset::Row;
use base_view::{group_rows, summary, GroupBy, Table};
use std::collections::BTreeMap;

fn table() -> Table {
    let row = |path: &str, status: &str, price: &str| Row {
        path: path.into(),
        cells: BTreeMap::from([
            ("status".to_string(), status.to_string()),
            ("price".to_string(), price.to_string()),
        ]),
    };
    Table {
        columns: vec!["status".into(), "price".into()],
        rows: vec![
            row("a.md", "todo", "10"),
            row("b.md", "done", "5"),
            row("c.md", "todo", "3"),
            row("d.md", "", "2"),
        ],
    }
}

fn group_by(direction: Option<&str>) -> GroupBy {
    GroupBy {
        property: "status".into(),
        direction: direction.map(str::to_owned),
    }
}

fn keys(groups: &[base_view::RowGroup]) -> Vec<&str> {
    groups.iter().map(|group| group.key.as_str()).collect()
}

#[test]
fn groups_rows_by_property_ascending_with_empty_last() {
    let groups = group_rows(&table(), &group_by(None), None);
    assert_eq!(keys(&groups), vec!["done", "todo", ""]);
    let todo: Vec<&str> = groups[1].rows.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(todo, vec!["a.md", "c.md"]);
}

#[test]
fn group_direction_desc_reverses_order() {
    let groups = group_rows(&table(), &group_by(Some("DESC")), None);
    assert_eq!(keys(&groups), vec!["todo", "done", ""]);
}

// groupOrder ตามสเปก Obsidian: แสดงเฉพาะกลุ่มที่ระบุ ตามลำดับที่ระบุ,
// list ว่าง = ซ่อนทุกกลุ่ม, null = กลุ่มของไฟล์ที่ไม่มีค่า, ค่าที่มีช่องว่างหัวท้ายยังตรงกลุ่ม
#[test]
fn group_order_shows_only_listed_groups_in_that_order() {
    let only_todo: Vec<serde_yaml::Value> = vec![" todo ".into()];
    assert_eq!(
        keys(&group_rows(&table(), &group_by(None), Some(&only_todo))),
        vec!["todo"]
    );
    let none: Vec<serde_yaml::Value> = vec![];
    assert!(group_rows(&table(), &group_by(None), Some(&none)).is_empty());
    let with_empty: Vec<serde_yaml::Value> = vec![serde_yaml::Value::Null, "done".into()];
    assert_eq!(
        keys(&group_rows(&table(), &group_by(None), Some(&with_empty))),
        vec!["", "done"]
    );
}

// groupBy.direction ที่ไม่ใช่ ASC/DESC ต้องเป็น error ตอนอ่าน .base ไม่ใช่กลายเป็น ASC เงียบ ๆ
#[test]
fn invalid_group_direction_is_rejected() {
    let bad = "views:\n  - type: table\n    name: T\n    groupBy:\n      property: status\n      direction: sideways\n";
    assert!(base_view::BaseFile::parse(bad).is_err());
    let ok = "views:\n  - type: table\n    name: T\n    groupBy:\n      property: status\n      direction: DESC\n";
    assert!(base_view::BaseFile::parse(ok).is_ok());
}

#[test]
fn builtin_summaries_per_column() {
    let view = BTreeMap::from([("price".to_string(), "Sum".to_string())]);
    let result = summary::compute(&table(), &view, &BTreeMap::new()).unwrap();
    assert_eq!(result.get("price").map(String::as_str), Some("20"));

    let view = BTreeMap::from([
        ("price".to_string(), "Average".to_string()),
        ("status".to_string(), "Empty".to_string()),
    ]);
    let result = summary::compute(&table(), &view, &BTreeMap::new()).unwrap();
    assert_eq!(result.get("price").map(String::as_str), Some("5"));
    assert_eq!(result.get("status").map(String::as_str), Some("1"));
}

#[test]
fn custom_summary_formula_receives_values() {
    let custom = BTreeMap::from([("Top".to_string(), "max(values)".to_string())]);
    let view = BTreeMap::from([("price".to_string(), "Top".to_string())]);
    let result = summary::compute(&table(), &view, &custom).unwrap();
    assert_eq!(result.get("price").map(String::as_str), Some("10"));
}

#[test]
fn unknown_summary_name_is_an_error() {
    let view = BTreeMap::from([("price".to_string(), "Nope".to_string())]);
    assert!(summary::compute(&table(), &view, &BTreeMap::new()).is_err());
}
