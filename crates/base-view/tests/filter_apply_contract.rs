use base_view::dataset::Row;
use base_view::filter::apply;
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
fn drops_expression_errors_instead_of_keeping_rows() {
    let mut t = table(&["done"]);
    let filters = serde_yaml::from_str("and: ['status ==']").unwrap();
    apply(&mut t, &filters).unwrap();
    assert!(t.rows.is_empty());
}
