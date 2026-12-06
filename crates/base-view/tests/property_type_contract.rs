use base_view::{infer_property_type, PropertyType};

fn kind(column: &str, values: &[&str]) -> PropertyType {
    infer_property_type(column, values.iter().copied())
}

#[test]
fn infers_scalar_types() {
    assert_eq!(kind("status", &["todo", "done"]), PropertyType::Text);
    assert_eq!(kind("priority", &["1", "2.5"]), PropertyType::Number);
    assert_eq!(
        kind("due", &["2026-01-31", "2026-02-01"]),
        PropertyType::Date
    );
    assert_eq!(kind("url", &["https://x.dev"]), PropertyType::Link);
    assert_eq!(kind("email", &["a@b.co"]), PropertyType::Email);
}

#[test]
fn infers_container_and_named_types() {
    assert_eq!(kind("tags", &["a, b"]), PropertyType::MultiSelect);
    assert_eq!(kind("steps", &["- one\n- two"]), PropertyType::List);
    assert_eq!(kind("formula.total", &["3"]), PropertyType::Formula);
    assert_eq!(kind("file.name", &["a"]), PropertyType::File);
}

#[test]
fn empty_column_is_text() {
    assert_eq!(kind("x", &["", "  "]), PropertyType::Text);
}
