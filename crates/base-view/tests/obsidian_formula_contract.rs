//! contract: สูตรที่เขียนใน Obsidian Bases ต้องให้ผลเดียวกันที่นี่

use base_view::{dataset, formula, BaseFile};

#[test]
fn quarter_formula_from_obsidian_runs() {
    let dir = std::env::temp_dir().join(format!("quarter-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.md"), "---\ndate: 2026-08-15\n---\n").unwrap();
    std::fs::write(dir.join("b.md"), "---\nx: 1\n---\n").unwrap();
    let base = BaseFile::parse(
        r#"
formulas:
  quarter: 'if(date, "Q" + ((date(date).month - 1) / 3 + 1).floor().toString() + " " + date(date).year.toString(), "")'
views:
  - type: table
    name: t
    order: [date, formula.quarter]
"#,
    )
    .unwrap();
    let view = &base.views[0];
    let files = dataset::collect_markdown(&dir).unwrap();
    let mut table = dataset::load(&dir, &files, &view.order).unwrap();
    let budget = formula::TableBudget::new(formula::TABLE_EVAL_LIMIT);
    let report = formula::apply(&mut table, &base.formulas, &view.order, &budget).unwrap();
    std::fs::remove_dir_all(dir).unwrap();

    assert!(report.cell_errors.is_empty(), "{:?}", report.cell_errors);
    let cells: Vec<&str> = table
        .rows
        .iter()
        .map(|row| row.cells["formula.quarter"].as_str())
        .collect();
    assert_eq!(cells, ["Q3 2026", ""]);
}
