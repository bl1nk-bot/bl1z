use base_view::dataset::Row;
use base_view::filter::{apply, FilterError};
use base_view::Table;
use std::collections::BTreeMap;

fn table(statuses: &[&str]) -> Table {
    Table {
        columns: vec!["status".into()],
        rows: statuses
            .iter()
            .enumerate()
            .map(|(index, status)| Row {
                path: format!("n{index}.md"),
                cells: BTreeMap::from([("status".to_string(), (*status).to_string())]),
            })
            .collect(),
    }
}

fn statuses(table: &Table) -> Vec<&str> {
    table
        .rows
        .iter()
        .map(|row| row.cells.get("status").map(String::as_str).unwrap_or(""))
        .collect()
}

#[test]
fn keeps_rows_matching_expression() {
    let mut t = table(&["done", "todo", "done"]);
    let filters = serde_yaml::from_str(r#"and: ['status == "done"']"#).unwrap();
    apply(&mut t, &filters).unwrap();
    assert_eq!(statuses(&t), ["done", "done"]);
}

#[test]
fn row_dependent_type_checks_are_deferred_until_real_rows() {
    let mut t = table(&["done"]);
    let filters = serde_yaml::from_str(r#"len(status) > 0"#).unwrap();
    apply(&mut t, &filters).unwrap();
    assert_eq!(statuses(&t), ["done"]);
}

#[test]
fn invalid_expression_leaves_the_table_untouched() {
    let mut t = table(&["done"]);
    let filters = serde_yaml::from_str("and: ['status ==']").unwrap();
    let error = apply(&mut t, &filters).unwrap_err();
    assert!(matches!(error, FilterError::Unsupported(_)), "{error:?}");
    assert_eq!(statuses(&t), ["done"]);
}

#[test]
fn unsupported_function_leaves_the_table_untouched() {
    let mut t = table(&["done"]);
    // ฟังก์ชันที่ไม่มีใน registry → ต้อง error ไม่ใช่ตัดแถวทิ้ง
    let filters = serde_yaml::from_str(r#"and: ['file.noSuchFunction("x")']"#).unwrap();
    assert!(apply(&mut t, &filters).is_err());
    assert_eq!(statuses(&t), ["done"]);
}

#[test]
fn malformed_filter_structure_is_an_error() {
    let mut t = table(&["done"]);
    let filters = serde_yaml::from_str("nope: [x]").unwrap();
    assert_eq!(apply(&mut t, &filters), Err(FilterError::Invalid));
    assert_eq!(statuses(&t), ["done"]);
}

#[test]
fn validates_short_circuited_unsupported_branch() {
    let mut t = table(&["done"]);
    let filters =
        serde_yaml::from_str(r#"and: [{or: ['true', 'file.noSuchFunction("x")']}, 'true']"#)
            .unwrap();
    assert!(matches!(
        apply(&mut t, &filters),
        Err(FilterError::Unsupported(_))
    ));
    assert_eq!(statuses(&t), ["done"]);
}

#[test]
fn validates_unsupported_filter_on_empty_table() {
    let mut t = table(&[]);
    let filters = serde_yaml::from_str(r#"file.noSuchFunction("x")"#).unwrap();
    assert!(matches!(
        apply(&mut t, &filters),
        Err(FilterError::Unsupported(_))
    ));
}
