//! contract: ตัวกรองแบบ method ของ Obsidian (`x.contains()`, `file.hasTag()`) ใช้ได้จริง
//! และกรองเฉพาะแถวที่ตรง ไม่ใช่ error แล้วแสดงทั้งชุด

use base_view::dataset::Row;
use base_view::expr::eval_bool;
use base_view::{filter, Table};
use std::collections::BTreeMap;

fn row(path: &str, status: &str, tags: &str, folder: &str, links: &str) -> Row {
    Row {
        path: path.into(),
        cells: BTreeMap::from([
            ("status".to_string(), status.to_string()),
            ("file.tags".to_string(), tags.to_string()),
            ("file.folder".to_string(), folder.to_string()),
            ("file.outlinks".to_string(), links.to_string()),
        ]),
    }
}

fn table() -> Table {
    Table {
        columns: vec!["status".into()],
        rows: vec![
            row("a.md", "done", "#work, #urgent", "projects/x", "b"),
            row("b.md", "open", "#home", "inbox", ""),
            row("c.md", "doing", "#work/meeting", "projects", "a, b"),
        ],
    }
}

fn paths(table: &Table) -> Vec<&str> {
    table.rows.iter().map(|row| row.path.as_str()).collect()
}

fn filtered(expression: &str) -> Vec<String> {
    let mut table = table();
    let filters: serde_yaml::Value =
        serde_yaml::from_str(&format!("and:\n  - '{}'", expression.replace('\'', "''")))
            .expect("filter yaml");
    filter::apply(&mut table, &filters).expect("filter must evaluate");
    paths(&table).into_iter().map(str::to_owned).collect()
}

#[test]
fn string_contains_method_filters_matching_rows() {
    assert_eq!(filtered(r#"status.contains("do")"#), vec!["a.md", "c.md"]);
}

#[test]
fn has_tag_matches_tag_with_or_without_hash_and_nested_tags() {
    assert_eq!(filtered(r#"file.hasTag("work")"#), vec!["a.md", "c.md"]);
    assert_eq!(filtered(r##"file.hasTag("#home")"##), vec!["b.md"]);
    assert_eq!(filtered(r#"file.hasTag("urgent")"#), vec!["a.md"]);
}

#[test]
fn in_folder_and_has_link_methods() {
    assert_eq!(
        filtered(r#"file.inFolder("projects")"#),
        vec!["a.md", "c.md"]
    );
    assert_eq!(filtered(r#"file.hasLink("a")"#), vec!["c.md"]);
}

#[test]
fn method_on_missing_property_is_false_not_error() {
    assert!(!eval_bool(r#"missing.contains("x")"#, &table().rows[0]).unwrap());
}

#[test]
fn dotted_property_reference_still_resolves() {
    assert!(eval_bool(r#"file.folder == "inbox""#, &table().rows[1]).unwrap());
}

fn one(cells: &[(&str, &str)]) -> Row {
    Row {
        path: "x.md".into(),
        cells: cells
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    }
}

// hasTag รับหลาย tag: จริงเมื่อมี tag ใดก็ได้ (รวม tag ย่อย) ตามสเปก Obsidian
#[test]
fn has_tag_accepts_several_tags() {
    assert_eq!(filtered(r#"file.hasTag("home", "nope")"#), vec!["b.md"]);
    assert_eq!(
        filtered(r#"file.hasTag("nope", "work")"#),
        vec!["a.md", "c.md"]
    );
}

// inFolder: โฟลเดอร์ชื่อเป็นตัวเลข (2024) ยังเทียบเป็นข้อความ,
// "" และ "/" คือ root ซึ่งครอบทุกไฟล์, ไม่มี file/folder = false
#[test]
fn in_folder_handles_numeric_root_and_missing() {
    let numeric = one(&[("file.folder", "2024")]);
    assert!(eval_bool(r#"file.inFolder("2024")"#, &numeric).unwrap());
    let nested = one(&[("file.folder", "projects/x")]);
    assert!(eval_bool(r#"file.inFolder("")"#, &nested).unwrap());
    assert!(eval_bool(r#"file.inFolder("/")"#, &nested).unwrap());
    let missing = one(&[("status", "x")]);
    assert!(!eval_bool(r#"missing.inFolder("")"#, &missing).unwrap());
    assert!(!eval_bool(r#"file.inFolder("")"#, &missing).unwrap());
}

// file.tags เป็น list: contains เทียบทั้ง tag ไม่ใช่ข้อความย่อย
#[test]
fn file_list_fields_are_lists_for_methods() {
    let row = one(&[("file.tags", "#work, #home")]);
    assert!(eval_bool(r##"file.tags.contains("#work")"##, &row).unwrap());
    assert!(!eval_bool(r##"file.tags.contains("#wor")"##, &row).unwrap());
}

// hasTag ตรวจชนิดทุกอาร์กิวเมนต์ก่อนค้น: ผลต้องไม่ขึ้นกับข้อมูลของแถว
// แถวที่มี #work กับแถวที่ไม่มี ต้อง error เหมือนกันเมื่ออาร์กิวเมนต์หลังเป็นตัวเลข
// และเรียกโดยไม่ส่ง tag เลยต้องได้รหัส E503 (จำนวนอาร์กิวเมนต์ผิด) ไม่ใช่ E502 (ไม่มีฟังก์ชัน)
#[test]
fn has_tag_checks_every_argument_and_arity_code() {
    let with_tag = one(&[("file.tags", "#work")]);
    let without_tag = one(&[("file.tags", "#home")]);
    assert!(eval_bool(r#"file.hasTag("work", 1)"#, &with_tag).is_err());
    assert!(eval_bool(r#"file.hasTag("work", 1)"#, &without_tag).is_err());
    match eval_bool(r#"file.hasTag()"#, &with_tag) {
        Err(base_view::expr::ExprError::Formula(error)) => assert_eq!(error.code, "E503"),
        other => panic!("expected E503, got {other:?}"),
    }
}

// note ที่มี property ชื่อ `file` เอง: `file.hasTag()` ยังต้องหมายถึงไฟล์ (สเปก Obsidian)
// ส่วนค่าของผู้ใช้เข้าถึงผ่าน `note.file`
#[test]
fn note_property_named_file_does_not_hide_the_file() {
    let row = Row {
        path: "a.md".into(),
        cells: BTreeMap::from([
            ("file".to_string(), "reference".to_string()),
            ("file.tags".to_string(), "#work".to_string()),
        ]),
    };
    assert!(eval_bool(r#"file.hasTag("work")"#, &row).unwrap());
    assert!(eval_bool(r#"note.file == "reference""#, &row).unwrap());
}
