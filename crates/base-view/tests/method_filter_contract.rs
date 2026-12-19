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
