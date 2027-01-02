use base_view::dataset::Row;
use base_view::expr::{compile, eval_bool};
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

fn row_with(cells: &[(&str, &str)]) -> Row {
    Row {
        path: "notes/b.md".into(),
        cells: cells
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
    }
}

#[test]
fn unknown_dotted_reference_compares_as_null() {
    // formula.* / note.* ที่ไม่มีใน row = null → เทียบได้ false ไม่ใช่ error
    assert!(!eval_bool("formula.missing == 1", &row()).unwrap());
    assert!(!eval_bool("note.absent == 2", &row()).unwrap());
    assert!(eval_bool("formula.missing == null", &row()).unwrap());
}

#[test]
fn note_prefix_reads_frontmatter_property() {
    let row = row_with(&[("status", "done")]);
    assert!(eval_bool(r#"note.status == "done""#, &row).unwrap());
}

#[test]
fn string_literal_text_is_not_rewritten() {
    // ข้อความใน "..." ต้องคงเดิม แม้ตรงกับชื่อ property
    assert!(eval_bool(r#"len("file.ext") == 8"#, &row()).unwrap());
    assert!(eval_bool(r#"len("note.status") == 11 && file.ext == "md""#, &row()).unwrap());
}

#[test]
fn longer_name_containing_property_is_not_rewritten() {
    // file.extension / file.ext.x / myfile.ext ไม่ใช่ file.ext
    let row = row_with(&[("file", "x"), ("file.ext", "md")]);
    assert!(eval_bool("file.extension == null", &row).unwrap());
    assert!(eval_bool("file.ext.x == null", &row).unwrap());
    assert!(eval_bool("myfile.ext == null", &row).unwrap());
    assert!(eval_bool("filex == null", &row).unwrap());
}

#[test]
fn generated_alias_does_not_shadow_identifier_in_expression() {
    // p0 ใน expression คือ property ที่ไม่มี (null) ห้ามถูก alias ของ file.name ทับ
    let row = row_with(&[("file.name", "a"), ("file.ext", "md")]);
    assert!(eval_bool(r#"file.name == "a" && p0 == null"#, &row).unwrap());
}

#[test]
fn generated_alias_does_not_shadow_row_property_name() {
    // row มี property ชื่อ p0 อยู่แล้ว ห้ามถูก alias ทับ
    let row = row_with(&[("p0", "x"), ("file.ext", "md")]);
    assert!(eval_bool(r#"file.ext == "md" && p0 == "x""#, &row).unwrap());
}

#[test]
fn generated_alias_skips_name_used_in_expression() {
    // __bl1z_k0 ถูกใช้ใน expression แล้ว alias ต้องเลี่ยงชื่อนี้
    let row = row_with(&[("file.ext", "md"), ("__bl1z_k0", "x")]);
    assert!(eval_bool(r#"file.ext == "md" && __bl1z_k0 == "x""#, &row).unwrap());
}

#[test]
fn generated_aliases_stay_unique_when_skipping() {
    // property หลายตัวพร้อมชื่อที่เลี่ยงไว้: alias ต้องไม่ซ้ำกัน
    let row = row_with(&[("file.ext", "md"), ("file.name", "a"), ("__bl1z_k0", "x")]);
    assert!(
        eval_bool(
            r#"file.ext == "md" && file.name == "a" && __bl1z_k0 == "x""#,
            &row
        )
        .unwrap()
    );
}

#[test]
fn compiled_filter_evaluates_each_row_separately() {
    // compile ครั้งเดียว แล้วประเมินหลายแถว ผลต้องตามค่าในแถวนั้น
    let filter = compile(r#"status == "done""#).unwrap();
    assert!(filter.eval(&row_with(&[("status", "done")])).unwrap());
    assert!(!filter.eval(&row_with(&[("status", "todo")])).unwrap());
}

#[test]
fn invalid_expression_fails_at_compile_time() {
    assert!(compile("status ==").is_err());
}

#[test]
fn bracket_reference_reads_property_with_dash() {
    let mut r = row();
    r.cells.insert("cost-usd".to_string(), "3".to_string());
    assert!(eval_bool(r#"note["cost-usd"] == 3"#, &r).unwrap());
}

#[test]
fn bracket_reference_reads_property_with_space() {
    let mut r = row();
    r.cells.insert("due date".to_string(), "x".to_string());
    assert!(eval_bool(r#"note["due date"] == "x""#, &r).unwrap());
}

#[test]
fn bracket_reference_preserves_escaped_backslash_and_quote() {
    let mut r = row();
    r.cells.insert("cost\\usd".to_string(), "3".to_string());
    r.cells.insert("owner\"name".to_string(), "x".to_string());
    assert!(
        eval_bool(
            r#"note["cost\\usd"] == 3 && note["owner\"name"] == "x""#,
            &r
        )
        .unwrap()
    );
}

#[test]
fn unknown_bracket_reference_is_null() {
    assert!(!eval_bool(r#"note["absent"] == "x""#, &row()).unwrap());
}

#[test]
fn bare_bracket_array_literal_is_not_rewritten_as_a_property() {
    assert!(eval_bool(r#"len(["x"]) == 1"#, &row()).unwrap());
}

#[test]
fn bases_functions_are_available_in_filters() {
    assert!(eval_bool(r#"number("5") > 3"#, &row()).unwrap());
    assert!(eval_bool("list(1) == list(list(1))", &row()).unwrap());
}
