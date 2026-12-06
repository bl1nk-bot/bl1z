use base_view::dataset::Row;
use base_view::expr::eval_bool;
use std::collections::BTreeMap;

fn row() -> Row {
    Row {
        path: "notes/a.md".into(),
        cells: BTreeMap::from([
            ("status".to_string(), "done".to_string()),
            ("score".to_string(), "7".to_string()),
            ("file.ext".to_string(), "md".to_string()),
            ("file.name".to_string(), "a".to_string()),
        ]),
    }
}

#[test]
fn compares_string_property() {
    assert!(eval_bool(r#"status == "done""#, &row()).unwrap());
    assert!(!eval_bool(r#"status == "todo""#, &row()).unwrap());
}

#[test]
fn compares_number_property_numerically() {
    assert!(eval_bool("score > 5", &row()).unwrap());
    assert!(!eval_bool("score > 9", &row()).unwrap());
}

#[test]
fn reads_file_properties() {
    assert!(eval_bool(r#"file.ext == "md""#, &row()).unwrap());
}

#[test]
fn missing_property_compares_as_null() {
    // Obsidian: property ที่ไม่มี = null → เงื่อนไขเทียบจะ false ไม่ใช่ error
    assert!(!eval_bool(r#"missing == "x""#, &row()).unwrap());
}

#[test]
fn invalid_expression_is_an_error() {
    assert!(eval_bool("status ==", &row()).is_err());
}
