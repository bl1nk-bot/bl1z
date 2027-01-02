//! ทดสอบกับไฟล์จริง: vault ใน `fixtures/obsidian-vault` เขียนตามสกิล `obsidian-bases`
//!
//! เพิ่มความสามารถของ `.base` เมื่อไร ให้เพิ่มไฟล์ `.base` ใน vault นี้และคำตอบที่ถูกที่นี่
//! ข้อมูลในโน้ต: Alpha (10 x 2, done), Beta (30 x 1, reading), Gamma (5 x 4, to-read)

use base_view::formula::{TABLE_EVAL_LIMIT, TableBudget};
use base_view::{BaseFile, Table};
use std::path::Path;

fn query(file: &str, view: usize) -> (Table, usize) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/obsidian-vault");
    let source = std::fs::read_to_string(root.join(file)).expect(file);
    let base = BaseFile::parse(&source).expect(file);
    let budget = TableBudget::new(TABLE_EVAL_LIMIT);
    let (table, report) = base_view::query::run(&root, &base, &base.views[view], &budget)
        .unwrap_or_else(|error| panic!("{file}: {error}"));
    (table, report.cell_errors.len())
}

fn column(table: &Table, name: &str) -> Vec<String> {
    table
        .rows
        .iter()
        .map(|row| row.cells.get(name).cloned().unwrap_or_default())
        .collect()
}

#[track_caller]
fn assert_column(table: &Table, name: &str, expected: &[&str]) {
    assert_eq!(column(table, name), expected, "คอลัมน์ {name}");
}

#[test]
fn formulas_sort_and_tag_filter() {
    let (table, errors) = query("01-table.base", 0);
    assert_column(&table, "file.name", &["Beta.md", "Alpha.md"]);
    assert_column(&table, "formula.total", &["30", "20"]);
    assert_column(&table, "formula.label", &["high", "low"]);
    // โน้ตที่ถูกกรองออกไม่นับเป็นสูตรที่คำนวณไม่ได้
    assert_eq!(errors, 0);
}

#[test]
fn tags_match_with_or_without_hash() {
    let row = base_view::dataset::Row {
        path: "a.md".into(),
        cells: [("file.tags".into(), "#book, #fav".into())].into(),
    };
    for expression in [
        r#"file.tags.contains("fav")"#,
        r##"file.tags.contains("#fav")"##,
        r#"file.tags.containsAny("x", "book")"#,
    ] {
        assert!(
            base_view::expr::eval_bool(expression, &row).unwrap(),
            "{expression}"
        );
    }
}

#[test]
fn one_broken_note_does_not_break_the_table() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("good.md"), "ok").unwrap();
    std::fs::write(dir.path().join("bad.md"), "---\nx: [\n---\n").unwrap();
    let base = BaseFile::parse("views:\n  - type: table\n    name: t\n").unwrap();
    let budget = TableBudget::new(TABLE_EVAL_LIMIT);
    let (table, report) =
        base_view::query::run(dir.path(), &base, &base.views[0], &budget).unwrap();
    assert_column(&table, "file.name", &["good.md"]);
    assert_eq!(report.skipped, ["bad.md"]);
}

#[test]
fn nested_and_or_not_filters() {
    let (table, _) = query("02-logic.base", 0);
    assert_column(&table, "file.name", &["Beta.md", "Gamma.md"]);
}

#[test]
fn file_properties_include_obsidian_link_names() {
    let (table, _) = query("03-file-props.base", 0);
    assert_column(&table, "file.name", &["Alpha.md", "Beta.md"]);
    assert_column(&table, "file.folder", &["Books", "Books"]);
    assert_column(&table, "file.links", &["Beta", ""]);
    assert_column(
        &table,
        "file.backlinks",
        &["Books/Gamma.md", "Books/Alpha.md"],
    );
}

#[test]
fn date_methods_and_arithmetic() {
    let (table, errors) = query("04-dates.base", 0);
    assert_column(&table, "formula.fmt", &["2027/01/10", "2026/12/01"]);
    assert_column(
        &table,
        "formula.later",
        &["2027-01-17T00:00:00Z", "2026-12-08T00:00:00Z"],
    );
    assert_column(&table, "formula.year", &["2027", "2026"]);
    // จำนวนวันขึ้นกับวันที่รันเทส ตรวจแค่ว่าคำนวณได้และต่างกันตามวันครบกำหนด
    let left: Vec<i64> = column(&table, "formula.left")
        .iter()
        .map(|days| days.parse().expect("จำนวนวัน"))
        .collect();
    assert_eq!(left[0] - left[1], 40);
    assert!(
        column(&table, "formula.created")
            .iter()
            .all(|year| year.len() == 4)
    );
    assert_eq!(errors, 0);
}

#[test]
fn string_number_and_list_methods() {
    let (table, errors) = query("05-functions.base", 0);
    assert_column(&table, "formula.money", &["10.00 THB", "30.00 THB"]);
    assert_column(&table, "formula.upper", &["ANN", "BOB"]);
    assert_column(&table, "formula.title", &["Done", "Reading"]);
    assert_column(&table, "formula.emoji", &["✅", "📖"]);
    assert_column(&table, "formula.link", &["Ann", "Bob"]);
    assert_column(&table, "formula.dur", &["24", "24"]);
    assert_column(&table, "formula.lst", &["2,4,6", "2,4,6"]);
    assert_eq!(errors, 0);
}

#[test]
fn grouping_and_every_view_type_load() {
    assert_column(
        &query("07-group.base", 0).0,
        "file.name",
        &["Alpha.md", "Beta.md", "Gamma.md"],
    );
    for view in 0..3 {
        assert_eq!(query("08-cards-list-map.base", view).0.rows.len(), 3);
    }
}

#[test]
fn display_names_use_obsidian_note_prefix() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/obsidian-vault");
    let source = std::fs::read_to_string(root.join("01-table.base")).unwrap();
    let base = BaseFile::parse(&source).unwrap();
    let labels = base.columns(&base.views[0]);
    assert!(
        labels.contains(&("price".to_owned(), "Price".to_owned())),
        "{labels:?}"
    );
}
