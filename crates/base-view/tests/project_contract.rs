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
fn sorts_mixed_numbers_before_text_consistently() {
    let rows = [("a", "10"), ("b", "11x"), ("c", "2")];
    let sort = [Sort {
        property: "score".into(),
        direction: Some("ASC".into()),
    }];
    let mut first = table(&rows);
    let mut second = table(&rows);

    apply_sort(&mut first, &sort);
    apply_sort(&mut second, &sort);

    assert_eq!(scores(&first), ["2", "10", "11x"]);
    assert_eq!(scores(&first), scores(&second));
}

#[test]
fn sorts_nan_after_numbers_and_text() {
    let mut t = table(&[("a", "NaN"), ("b", "z"), ("c", "2")]);
    apply_sort(
        &mut t,
        &[Sort {
            property: "score".into(),
            direction: Some("ASC".into()),
        }],
    );
    assert_eq!(scores(&t), ["2", "z", "NaN"]);
}

#[test]
fn sorts_offset_datetimes_lexicographically() {
    let mut t = table(&[
        ("a", "2026-01-01T10:00:00+07:00"),
        ("b", "2026-01-01T04:00:00Z"),
    ]);
    apply_sort(
        &mut t,
        &[Sort {
            property: "score".into(),
            direction: Some("ASC".into()),
        }],
    );
    assert_eq!(
        scores(&t),
        ["2026-01-01T04:00:00Z", "2026-01-01T10:00:00+07:00"]
    );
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
