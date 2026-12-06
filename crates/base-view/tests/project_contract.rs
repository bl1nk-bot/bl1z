use base_view::dataset::Row;
use base_view::obsidian::Sort;
use base_view::project::{apply_limit, apply_sort};
use base_view::Table;
use std::collections::BTreeMap;

fn table(rows: &[(&str, &str)]) -> Table {
    Table {
        columns: vec!["name".into(), "score".into()],
        rows: rows
            .iter()
            .map(|(name, score)| Row {
                path: (*name).into(),
                cells: BTreeMap::from([
                    ("name".to_string(), (*name).to_string()),
                    ("score".to_string(), (*score).to_string()),
                ]),
            })
            .collect(),
    }
}

fn scores(table: &Table) -> Vec<&str> {
    table
        .rows
        .iter()
        .map(|row| row.cells.get("score").map(String::as_str).unwrap_or(""))
        .collect()
}

#[test]
fn sorts_numbers_numerically_ascending() {
    let mut t = table(&[("a", "10"), ("b", "2"), ("c", "33")]);
    apply_sort(
        &mut t,
        &[Sort {
            property: "score".into(),
            direction: Some("ASC".into()),
        }],
    );
    assert_eq!(scores(&t), ["2", "10", "33"]);
}

#[test]
fn sorts_descending_and_keeps_empty_last() {
    let mut t = table(&[("a", "10"), ("b", ""), ("c", "2")]);
    apply_sort(
        &mut t,
        &[Sort {
            property: "score".into(),
            direction: Some("DESC".into()),
        }],
    );
    assert_eq!(scores(&t), ["10", "2", ""]);
}

#[test]
fn appends_missing_property_rows_last() {
    let mut t = table(&[("a", "5"), ("b", "1")]);
    t.rows[0].cells.remove("score");
    apply_sort(
        &mut t,
        &[Sort {
            property: "score".into(),
            direction: Some("ASC".into()),
        }],
    );
    assert_eq!(scores(&t), ["1", ""]);
}

#[test]
fn limit_keeps_the_first_rows() {
    let mut t = table(&[("a", "1"), ("b", "2"), ("c", "3")]);
    apply_limit(&mut t, Some(2));
    assert_eq!(scores(&t), ["1", "2"]);
}
