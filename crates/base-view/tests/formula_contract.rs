//! contract: สูตรใน `formulas:` ของ `.base` ถูกคำนวณเป็นคอลัมน์ `formula.<ชื่อ>` ทุกแถว

use base_view::dataset::Row;
use base_view::formula::{self, FormulaError};
use base_view::Table;
use std::collections::BTreeMap;

fn budget() -> base_view::formula::TableBudget {
    base_view::formula::TableBudget::new(base_view::formula::TABLE_EVAL_LIMIT)
}

fn table() -> Table {
    let row = |path: &str, price: &str, qty: &str| Row {
        path: path.into(),
        cells: BTreeMap::from([
            ("price".to_string(), price.to_string()),
            ("qty".to_string(), qty.to_string()),
        ]),
    };
    Table {
        columns: vec!["price".into(), "qty".into(), "formula.total".into()],
        rows: vec![row("a.md", "10", "3"), row("b.md", "5", "2")],
    }
}

fn formulas(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(name, expression)| (name.to_string(), expression.to_string()))
        .collect()
}

fn cell<'a>(table: &'a Table, index: usize, column: &str) -> Option<&'a str> {
    table.rows[index].cells.get(column).map(String::as_str)
}

#[test]
fn computes_formula_column_for_every_row() {
    let mut table = table();
    let report = formula::apply(
        &mut table,
        &formulas(&[("total", "price * qty")]),
        &[],
        &budget(),
    )
    .unwrap();
    assert!(report.cell_errors.is_empty());
    assert_eq!(cell(&table, 0, "formula.total"), Some("30"));
    assert_eq!(cell(&table, 1, "formula.total"), Some("10"));
}

#[test]
fn formula_can_use_another_formula_regardless_of_declaration_order() {
    let mut table = table();
    formula::apply(
        &mut table,
        &formulas(&[("a_double", "formula.total * 2"), ("total", "price * qty")]),
        &[],
        &budget(),
    )
    .unwrap();
    assert_eq!(cell(&table, 0, "formula.a_double"), Some("60"));
}

#[test]
fn row_level_error_is_reported_with_formula_and_path() {
    let mut table = table();
    table.rows[1].cells.insert("qty".into(), "many".into());
    let report = formula::apply(
        &mut table,
        &formulas(&[("total", "price * qty")]),
        &[],
        &budget(),
    )
    .unwrap();
    assert_eq!(cell(&table, 0, "formula.total"), Some("30"));
    assert_eq!(cell(&table, 1, "formula.total"), Some(""));
    assert_eq!(report.cell_errors.len(), 1);
    assert_eq!(report.cell_errors[0].formula, "total");
    assert_eq!(report.cell_errors[0].path, "b.md");
}

#[test]
fn cycle_and_syntax_errors_fail_with_the_formula_name() {
    let mut table = table();
    let cycle = formula::apply(
        &mut table,
        &formulas(&[("x", "formula.y + 1"), ("y", "formula.x + 1")]),
        &[],
        &budget(),
    );
    assert_eq!(
        cycle,
        Err(FormulaError::Cycle(vec!["x".into(), "y".into()]))
    );
    let syntax = formula::apply(&mut table, &formulas(&[("bad", "price *")]), &[], &budget());
    assert!(matches!(syntax, Err(FormulaError::Syntax { ref name, .. }) if name == "bad"));
}

// สูตรที่แค่พึ่งสูตรในวง (a ใช้ x) ไม่ใช่ส่วนของวง: error บอกเฉพาะ x กับ y
#[test]
fn cycle_error_lists_only_formulas_on_the_cycle() {
    let mut table = table();
    let cycle = formula::apply(
        &mut table,
        &formulas(&[
            ("a", "formula.x * 2"),
            ("x", "formula.y + 1"),
            ("y", "formula.x + 1"),
        ]),
        &[],
        &budget(),
    );
    assert_eq!(
        cycle,
        Err(FormulaError::Cycle(vec!["x".into(), "y".into()]))
    );
}

// สูตรกลาง m ที่ถูกวง a↔b ใช้และไปใช้วง c↔d ไม่ได้อยู่บนวง ส่วนสูตรที่อ้างตัวเอง (s) อยู่บนวง:
// error บอก a, b, c, d, s เท่านั้น
#[test]
fn cycle_error_skips_a_formula_between_two_cycles() {
    let mut table = table();
    let cycle = formula::apply(
        &mut table,
        &formulas(&[
            ("a", "formula.b + formula.m"),
            ("b", "formula.a"),
            ("m", "formula.c"),
            ("c", "formula.d"),
            ("d", "formula.c"),
            ("s", "formula.s + 1"),
        ]),
        &[],
        &budget(),
    );
    let on_cycle = ["a", "b", "c", "d", "s"].map(String::from).to_vec();
    assert_eq!(cycle, Err(FormulaError::Cycle(on_cycle)));
}

// วงสูตรยาว 4,000 ตัว (f0 ใช้ f1 ... f3999 ใช้ f0) ต้องรายงานครบทุกตัวภายใน 1 วินาที
// เพราะการหาสูตรบนวงต้องเป็นงานเชิงเส้นตามจำนวนสูตร ไม่ใช่ไล่ตรวจทีละสูตร
#[test]
fn long_formula_cycle_is_reported_in_linear_time() {
    const COUNT: usize = 4_000;
    let names: Vec<String> = (0..COUNT).map(|i| format!("f{i}")).collect();
    let pairs: Vec<(String, String)> = (0..COUNT)
        .map(|i| {
            (
                names[i].clone(),
                format!("formula.f{} + 1", (i + 1) % COUNT),
            )
        })
        .collect();
    let pairs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(n, e)| (n.as_str(), e.as_str()))
        .collect();
    let mut table = table();
    let started = std::time::Instant::now();
    let result = formula::apply(&mut table, &formulas(&pairs), &[], &budget());
    let elapsed = started.elapsed();
    match result {
        Err(FormulaError::Cycle(names)) => assert_eq!(names.len(), COUNT),
        other => panic!("{other:?}"),
    }
    assert!(elapsed < std::time::Duration::from_secs(1), "{elapsed:?}");
}

// สูตรที่อ้างสูตร list ได้ค่าเป็น list จริง: ["ab"].contains("a") = false (ไม่ใช่ข้อความย่อย)
#[test]
fn dependent_formulas_see_typed_values() {
    let mut table = table();
    formula::apply(
        &mut table,
        &formulas(&[
            ("a_list", r#"split("ab", ",")"#),
            ("b_match", r#"formula.a_list.contains("a")"#),
        ]),
        &[],
        &budget(),
    )
    .unwrap();
    assert_eq!(cell(&table, 0, "formula.b_match"), Some("false"));
}

// view ที่ไม่ได้ระบุ order: คอลัมน์สูตรต้องถูกเพิ่มเข้า table.columns ให้แสดงได้ (ไม่ซ้ำ)
#[test]
fn formula_columns_are_added_once() {
    let mut table = table();
    table.columns = vec!["price".into(), "formula.total".into()];
    formula::apply(
        &mut table,
        &formulas(&[("total", "price * qty"), ("half", "price / 2")]),
        &[],
        &budget(),
    )
    .unwrap();
    assert_eq!(
        table.columns,
        vec![
            "price".to_string(),
            "formula.total".into(),
            "formula.half".into()
        ]
    );
}

// view ที่ระบุ order เอง: คอลัมน์สูตรที่ไม่อยู่ใน order ต้องไม่โผล่บนตาราง
// แต่ยังคำนวณไว้ในแถวให้ filter ใช้ได้
#[test]
fn explicit_order_keeps_formula_columns_hidden() {
    let mut table = table();
    table.columns = vec!["price".into()];
    let order = vec!["price".to_string()];
    formula::apply(
        &mut table,
        &formulas(&[("total", "price * qty")]),
        &order,
        &budget(),
    )
    .unwrap();
    assert_eq!(table.columns, vec!["price".to_string()]);
    assert_eq!(cell(&table, 0, "formula.total"), Some("30"));
}

// view ที่ไม่ระบุ order: คอลัมน์สูตรต่อท้ายตารางให้เห็น
#[test]
fn empty_order_shows_formula_columns() {
    let mut table = table();
    table.columns = vec!["price".into(), "qty".into()];
    formula::apply(
        &mut table,
        &formulas(&[("total", "price * qty")]),
        &[],
        &budget(),
    )
    .unwrap();
    assert_eq!(
        table.columns.last().map(String::as_str),
        Some("formula.total")
    );
}

// summary ที่นิยามเองบนคอลัมน์สูตรที่ได้ list ต้องเห็นแต่ละค่าเป็น list (ยาว 2)
// ไม่ใช่ข้อความ "ab, c" (ยาว 5): สองแถวรวมกันจึงได้ 4
#[test]
fn custom_summary_sees_formula_lists_as_lists() {
    let mut table = table();
    let report = formula::apply(
        &mut table,
        &formulas(&[("parts", r#"["ab", "c"]"#)]),
        &[],
        &budget(),
    )
    .unwrap();
    let custom = BTreeMap::from([(
        "Items".to_string(),
        "sum(map(values, v => len(v)))".to_string(),
    )]);
    let view = BTreeMap::from([("formula.parts".to_string(), "Items".to_string())]);
    let result = base_view::summary::compute(&table, &view, &custom, &report.values, &budget());
    assert_eq!(result["formula.parts"], Ok("4".to_string()));
}

// สูตรหนักทุกแถว (แต่ละแถวชนเพดานเวลาของตัวเอง): ทั้งตารางต้องหยุดเมื่อเวลารวมเกินเพดาน
// และคืน error หมดเวลา ไม่ใช่ค้างไปจนครบทุกแถว
#[test]
fn whole_table_stops_at_the_total_time_limit() {
    let row = |n: usize| Row {
        path: format!("{n}.md"),
        cells: BTreeMap::new(),
    };
    let mut table = Table {
        columns: vec![],
        rows: (0..40).map(row).collect(),
    };
    let heavy = "range(3000).range_to_array().map(x => range(3000).range_to_array().sum()).sum()";
    let started = std::time::Instant::now();
    let result = formula::apply(&mut table, &formulas(&[("heavy", heavy)]), &[], &budget());
    assert!(
        matches!(result, Err(FormulaError::Timeout { ref name, .. }) if name == "heavy"),
        "{result:?}"
    );
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    // หมดเวลากลางทาง = ตารางต้องเหมือนก่อนเรียก (เหมือน error ไวยากรณ์และวง)
    // ไม่ใช่มีคอลัมน์สูตรครึ่งเดียวค้างอยู่
    assert!(table.columns.is_empty(), "{:?}", table.columns);
    assert!(
        table.rows.iter().all(|row| row.cells.is_empty()),
        "{:?}",
        table.rows.iter().find(|row| !row.cells.is_empty())
    );
}

// view ที่ไม่ระบุ order: คอลัมน์สูตรเรียงทีละชั้น สูตรที่ไม่พึ่งใคร (a, t) มาก่อน
// สูตรที่พึ่งสูตรอื่น (r พึ่ง a) แม้ชื่อ r จะมาก่อน t
#[test]
fn formula_columns_follow_dependency_layers() {
    let mut table = table();
    table.columns = vec![];
    let formulas = formulas(&[("a", "price"), ("r", "formula.a * 2"), ("t", "qty")]);
    formula::apply(&mut table, &formulas, &[], &budget()).unwrap();
    assert_eq!(table.columns, ["formula.a", "formula.t", "formula.r"]);
}

// สูตรที่อ้างกันเป็นสายยาว 3000 ตัวต้องจัดลำดับได้เร็ว (ไม่สแกนทุกสูตรซ้ำทุกชั้น)
#[test]
fn long_formula_chain_is_ordered_quickly() {
    let mut chain = vec![("f0".to_string(), "1".to_string())];
    for n in 1..3000 {
        chain.push((format!("f{n}"), format!("formula.f{} + 1", n - 1)));
    }
    let chain: BTreeMap<String, String> = chain.into_iter().collect();
    let mut table = Table {
        columns: vec![],
        rows: vec![Row {
            path: "a.md".into(),
            cells: BTreeMap::new(),
        }],
    };
    let started = std::time::Instant::now();
    formula::apply(&mut table, &chain, &[], &budget()).unwrap();
    assert_eq!(cell(&table, 0, "formula.f2999"), Some("3000"));
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

// สูตรที่ยาวเกินเพดานความยาวของ engine (10,000 ตัวอักษร) ต้องได้ error ไวยากรณ์ก่อนแปล
// ไม่ใช่แปลและคำนวณครบทุกแถว
#[test]
fn overlong_formula_is_a_syntax_error() {
    let mut table = table();
    let long = vec!["1"; 6_000].join("+");
    let result = formula::apply(&mut table, &formulas(&[("long", &long)]), &[], &budget());
    assert!(
        matches!(result, Err(FormulaError::Syntax { ref name, ref message })
            if name == "long" && message.contains("ยาวเกิน")),
        "{result:?}"
    );
}

// `x.n` ในสูตร lambda คือ property ของพารามิเตอร์ x ไม่ใช่ช่อง `x.n` ของแถว:
// `[{n: 2}].map(x => x.n)[0]` ต้องได้ 2 ไม่ใช่ช่องว่าง
#[test]
fn lambda_parameter_properties_are_not_row_properties() {
    let mut table = table();
    let report = formula::apply(
        &mut table,
        &formulas(&[("first", "[{n: 2}].map(x => x.n)[0]")]),
        &[],
        &budget(),
    )
    .unwrap();
    assert!(report.cell_errors.is_empty(), "{:?}", report.cell_errors);
    assert_eq!(cell(&table, 0, "formula.first"), Some("2"));
    assert_eq!(cell(&table, 1, "formula.first"), Some("2"));
}

// ทั้งสายจุดที่ขึ้นต้นด้วยพารามิเตอร์ lambda เป็นของค่าที่ผูกไว้:
// `t.p.n` ใน `[{p: {n: 3}}].map(t => t.p.n)[0]` ต้องได้ 3 ทุกแถว ไม่ใช่ช่อง `p.n` ของแถว
#[test]
fn lambda_parameter_property_chains_are_not_row_properties() {
    let mut table = table();
    let report = formula::apply(
        &mut table,
        &formulas(&[("deep", "[{p: {n: 3}}].map(t => t.p.n)[0]")]),
        &[],
        &budget(),
    )
    .unwrap();
    assert!(report.cell_errors.is_empty(), "{:?}", report.cell_errors);
    assert_eq!(cell(&table, 0, "formula.deep"), Some("3"));
    assert_eq!(cell(&table, 1, "formula.deep"), Some("3"));
}

// ชื่อพารามิเตอร์ lambda มีผลแค่ในตัว lambda: `note.price` ที่อยู่นอก lambda
// ซึ่งผูกชื่อ `note` ยังอ่านช่อง price ของแถว แถวแรกได้ 10 + 1 = 11 แถวสองได้ 5 + 1 = 6
#[test]
fn row_property_outside_a_lambda_still_reads_the_row() {
    let mut table = table();
    let report = formula::apply(
        &mut table,
        &formulas(&[("mixed", "note.price + [1].map(note => note)[0]")]),
        &[],
        &budget(),
    )
    .unwrap();
    assert!(report.cell_errors.is_empty(), "{:?}", report.cell_errors);
    assert_eq!(cell(&table, 0, "formula.mixed"), Some("11"));
    assert_eq!(cell(&table, 1, "formula.mixed"), Some("6"));
}
