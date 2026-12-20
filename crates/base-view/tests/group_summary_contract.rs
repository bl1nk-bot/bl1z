//! contract: `groupBy`, `groupOrder` และ `summaries` ของ view ถูกใช้งานจริง

use base_view::dataset::Row;
use base_view::{group_rows, group_table, summary, GroupBy, Table};
use std::collections::BTreeMap;

fn budget() -> base_view::formula::TableBudget {
    base_view::formula::TableBudget::new(base_view::formula::TABLE_EVAL_LIMIT)
}

fn table() -> Table {
    let row = |path: &str, status: &str, price: &str| Row {
        path: path.into(),
        cells: BTreeMap::from([
            ("status".to_string(), status.to_string()),
            ("price".to_string(), price.to_string()),
        ]),
    };
    Table {
        columns: vec!["status".into(), "price".into()],
        rows: vec![
            row("a.md", "todo", "10"),
            row("b.md", "done", "5"),
            row("c.md", "todo", "3"),
            row("d.md", "", "2"),
        ],
    }
}

fn group_by(direction: Option<&str>) -> GroupBy {
    GroupBy {
        property: "status".into(),
        direction: direction.map(str::to_owned),
    }
}

fn keys(groups: &[base_view::RowGroup]) -> Vec<&str> {
    groups.iter().map(|group| group.key.as_str()).collect()
}

#[test]
fn groups_rows_by_property_ascending_with_empty_last() {
    let groups = group_rows(&table(), &group_by(None), None);
    assert_eq!(keys(&groups), vec!["done", "todo", ""]);
    let todo: Vec<&str> = groups[1].rows.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(todo, vec!["a.md", "c.md"]);
}

#[test]
fn group_direction_desc_reverses_order() {
    let groups = group_rows(&table(), &group_by(Some("DESC")), None);
    assert_eq!(keys(&groups), vec!["todo", "done", ""]);
}

// groupOrder ตามสเปก Obsidian: แสดงเฉพาะกลุ่มที่ระบุ ตามลำดับที่ระบุ,
// list ว่าง = ซ่อนทุกกลุ่ม, null = กลุ่มของไฟล์ที่ไม่มีค่า, ค่าที่มีช่องว่างหัวท้ายยังตรงกลุ่ม
#[test]
fn group_order_shows_only_listed_groups_in_that_order() {
    let only_todo: Vec<serde_yaml::Value> = vec![" todo ".into()];
    assert_eq!(
        keys(&group_rows(&table(), &group_by(None), Some(&only_todo))),
        vec!["todo"]
    );
    let none: Vec<serde_yaml::Value> = vec![];
    assert!(group_rows(&table(), &group_by(None), Some(&none)).is_empty());
    let with_empty: Vec<serde_yaml::Value> = vec![serde_yaml::Value::Null, "done".into()];
    assert_eq!(
        keys(&group_rows(&table(), &group_by(None), Some(&with_empty))),
        vec!["", "done"]
    );
}

// groupBy.direction ที่ไม่ใช่ ASC/DESC ต้องเป็น error ตอนอ่าน .base ไม่ใช่กลายเป็น ASC เงียบ ๆ
#[test]
fn invalid_group_direction_is_rejected() {
    let bad = "views:\n  - type: table\n    name: T\n    groupBy:\n      property: status\n      direction: sideways\n";
    assert!(base_view::BaseFile::parse(bad).is_err());
    let ok = "views:\n  - type: table\n    name: T\n    groupBy:\n      property: status\n      direction: DESC\n";
    assert!(base_view::BaseFile::parse(ok).is_ok());
}

#[test]
fn builtin_summaries_per_column() {
    let view = BTreeMap::from([("price".to_string(), "Sum".to_string())]);
    let result = summary::compute(
        &table(),
        &view,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &budget(),
    );
    assert_eq!(result.get("price").cloned(), Some(Ok("20".to_string())));

    let view = BTreeMap::from([
        ("price".to_string(), "Average".to_string()),
        ("status".to_string(), "Empty".to_string()),
    ]);
    let result = summary::compute(
        &table(),
        &view,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &budget(),
    );
    assert_eq!(result.get("price").cloned(), Some(Ok("5".to_string())));
    assert_eq!(result.get("status").cloned(), Some(Ok("1".to_string())));
}

#[test]
fn custom_summary_formula_receives_values() {
    let custom = BTreeMap::from([("Top".to_string(), "max(values)".to_string())]);
    let view = BTreeMap::from([("price".to_string(), "Top".to_string())]);
    let result = summary::compute(&table(), &view, &custom, &BTreeMap::new(), &budget());
    assert_eq!(result.get("price").cloned(), Some(Ok("10".to_string())));
}

#[test]
fn unknown_summary_name_is_an_error() {
    let view = BTreeMap::from([("price".to_string(), "Nope".to_string())]);
    let result = summary::compute(
        &table(),
        &view,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &budget(),
    );
    assert_eq!(
        result.get("price").cloned(),
        Some(Err(summary::SummaryError::Unknown("Nope".into())))
    );
}

fn dates_table() -> Table {
    let row = |path: &str, when: &str| Row {
        path: path.into(),
        cells: BTreeMap::from([("when".to_string(), when.to_string())]),
    };
    Table {
        columns: vec!["when".into()],
        rows: vec![
            // 10:00+07:00 = 03:00Z มาก่อน 09:00Z แม้ข้อความจะเรียงกลับกัน
            row("a.md", "2024-03-01T10:00:00+07:00"),
            row("b.md", "2024-03-01T09:00:00Z"),
            row("c.md", "2024-02-28"),
            row("d.md", ""),
        ],
    }
}

// Earliest/Latest เทียบเป็นเวลา ไม่ใช่ข้อความ (offset ต่างกันต้องยังถูก)
#[test]
fn earliest_and_latest_compare_as_time() {
    let view = BTreeMap::from([("when".to_string(), "Latest".to_string())]);
    let out = summary::compute(
        &dates_table(),
        &view,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &budget(),
    );
    assert_eq!(
        out.get("when").cloned().map(Result::unwrap),
        Some("2024-03-01T09:00:00Z".to_string())
    );
    let view = BTreeMap::from([("when".to_string(), "Earliest".to_string())]);
    let out = summary::compute(
        &dates_table(),
        &view,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &budget(),
    );
    assert_eq!(
        out.get("when").cloned().map(Result::unwrap),
        Some("2024-02-28".to_string())
    );
}

// Range ของคอลัมน์วันที่ = Latest − Earliest (ตามสเปก Obsidian)
#[test]
fn range_of_dates_is_latest_minus_earliest() {
    let view = BTreeMap::from([("when".to_string(), "Range".to_string())]);
    let out = summary::compute(
        &dates_table(),
        &view,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &budget(),
    );
    assert_eq!(
        out.get("when").cloned().map(Result::unwrap),
        Some("2d 9h".to_string())
    );
}

// ตัวแปร values ของ summary ที่นิยามเองมีทุกค่า รวมค่าว่าง (เป็น null) ตามสเปก
#[test]
fn custom_summary_values_include_empty_entries() {
    let custom = BTreeMap::from([("All".to_string(), "count(values)".to_string())]);
    let view = BTreeMap::from([("status".to_string(), "All".to_string())]);
    let out = summary::compute(&table(), &view, &custom, &BTreeMap::new(), &budget());
    assert_eq!(
        out.get("status").cloned().map(Result::unwrap),
        Some("4".to_string())
    );
}

// summary ที่เสียหนึ่งคอลัมน์ต้องไม่ทำให้คอลัมน์อื่นหายไปด้วย
#[test]
fn one_broken_summary_keeps_the_others() {
    let custom = BTreeMap::from([("Bad".to_string(), "max(".to_string())]);
    let view = BTreeMap::from([
        ("price".to_string(), "Sum".to_string()),
        ("status".to_string(), "Bad".to_string()),
    ]);
    let out = summary::compute(&table(), &view, &custom, &BTreeMap::new(), &budget());
    assert_eq!(out.get("price").cloned(), Some(Ok("20".to_string())));
    assert!(matches!(
        out.get("status"),
        Some(Err(summary::SummaryError::Formula { .. }))
    ));
}

// คอลัมน์ที่มีช่องว่าง: max/min/sum/avg ของ values ข้ามช่องว่างแบบสเปรดชีต ไม่ล้มทั้งช่อง
// price มี 10, 5, 3, 2 และเพิ่มแถวที่ price ว่าง → max=10 min=2 sum=20 avg=5
#[test]
fn custom_aggregates_skip_empty_cells() {
    let mut data = table();
    data.rows.push(Row {
        path: "e.md".into(),
        cells: BTreeMap::from([("status".to_string(), "todo".to_string())]),
    });
    for (formula, expected) in [
        ("max(values)", "10"),
        ("min(values)", "2"),
        ("sum(values)", "20"),
        ("avg(values)", "5"),
    ] {
        let custom = BTreeMap::from([("F".to_string(), formula.to_string())]);
        let view = BTreeMap::from([("price".to_string(), "F".to_string())]);
        let out = summary::compute(&data, &view, &custom, &BTreeMap::new(), &budget());
        assert_eq!(
            out.get("price").cloned(),
            Some(Ok(expected.to_string())),
            "{formula}"
        );
    }
}

// groupOrder ซ่อนกลุ่มที่ไม่ได้ระบุ: แถวที่เหลือในตารางต้องเป็นแถวที่เห็นเท่านั้น
// ผลรวมท้ายคอลัมน์จึงนับแค่แถวของกลุ่ม todo (10 + 3)
#[test]
fn group_order_leaves_only_visible_rows_for_the_summary() {
    let mut table = table();
    let only_todo: Vec<serde_yaml::Value> = vec!["todo".into()];
    let groups = group_table(&mut table, &group_by(None), Some(&only_todo));
    assert_eq!(keys(&groups), vec!["todo"]);
    let view = BTreeMap::from([("price".to_string(), "Sum".to_string())]);
    let result = summary::compute(&table, &view, &BTreeMap::new(), &BTreeMap::new(), &budget());
    assert_eq!(result["price"], Ok("13".to_string()));
}

// groupOrder ว่าง = ไม่แสดงกลุ่มใด จึงต้องไม่เหลือแถวให้วาดแบบไม่จัดกลุ่ม
#[test]
fn empty_group_order_leaves_no_rows() {
    let mut table = table();
    let groups = group_table(&mut table, &group_by(None), Some(&[]));
    assert!(groups.is_empty());
    assert!(table.rows.is_empty());
}

// groupOrder ตัวเลข 1.0 ต้องตรงกลุ่มที่ช่องเป็น "1" (ผลสูตร) และกลุ่มที่ช่องเป็น "1.0"
#[test]
fn numeric_group_order_matches_by_value() {
    let row = |path: &str, rank: &str| Row {
        path: path.into(),
        cells: BTreeMap::from([("rank".to_string(), rank.to_string())]),
    };
    let table = Table {
        columns: vec!["rank".into()],
        rows: vec![row("a.md", "1"), row("b.md", "2")],
    };
    let by = GroupBy {
        property: "rank".into(),
        direction: None,
    };
    let order: Vec<serde_yaml::Value> = serde_yaml::from_str("[1.0, 2]").unwrap();
    assert_eq!(keys(&group_rows(&table, &by, Some(&order))), vec!["1", "2"]);

    let spelled = Table {
        columns: vec!["rank".into()],
        rows: vec![row("c.md", "1.0")],
    };
    assert_eq!(keys(&group_rows(&spelled, &by, Some(&order))), vec!["1.0"]);
}

// groupOrder ตัวเลข 1 ต้องได้ทุกกลุ่มที่มีค่าเท่ากัน ("1" และ "1.0") ไม่ใช่กลุ่มแรกกลุ่มเดียว
#[test]
fn numeric_group_order_keeps_every_group_with_that_value() {
    let row = |path: &str, rank: &str| Row {
        path: path.into(),
        cells: BTreeMap::from([("rank".to_string(), rank.to_string())]),
    };
    let table = Table {
        columns: vec!["rank".into()],
        rows: vec![row("a.md", "1"), row("b.md", "1.0"), row("c.md", "2")],
    };
    let by = GroupBy {
        property: "rank".into(),
        direction: None,
    };
    let order: Vec<serde_yaml::Value> = serde_yaml::from_str("[1]").unwrap();
    assert_eq!(
        keys(&group_rows(&table, &by, Some(&order))),
        vec!["1", "1.0"]
    );
}

// view ที่ผูก 40 คอลัมน์กับ summary ที่นิยามเองตัวเดียวที่หนักมาก (แต่ละคอลัมน์ชนเพดานเวลา
// ของตัวเอง): ทั้งตารางต้องหยุดที่เพดานเวลารวม คอลัมน์ที่เหลือได้ error หมดเวลา
// ไม่ใช่รอครบ 40 ครั้ง (ไฟล์ .base ที่ตั้งแบบนี้จะทำให้แอปค้างนาน)
#[test]
fn custom_summaries_stop_at_the_total_time_limit() {
    let table = table();
    let custom = BTreeMap::from([("Heavy".to_string(), HEAVY.to_string())]);
    let view: BTreeMap<String, String> = (0..40)
        .map(|n| (format!("c{n:02}"), "Heavy".to_string()))
        .collect();
    let started = std::time::Instant::now();
    let out = summary::compute(&table, &view, &custom, &BTreeMap::new(), &budget());
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(out.len(), 40);
    assert!(
        out.values()
            .any(|result| matches!(result, Err(summary::SummaryError::Timeout { .. }))),
        "{out:?}"
    );
}

const HEAVY: &str =
    "range(3000).range_to_array().map(x => range(3000).range_to_array().sum()).sum()";

// สูตรกับ summary ใช้งบเวลาก้อนเดียวกัน: สูตรหนักใช้งบหมดแล้ว summary ที่ตามมาต้องได้
// error หมดเวลาทันที (ไม่ได้งบใหม่อีก 2 วินาที) และ error บอกชื่อ summary ด้วย
#[test]
fn summaries_share_the_budget_the_formulas_used_up() {
    let mut table = table();
    let budget = base_view::formula::TableBudget::new(std::time::Duration::from_millis(300));
    let formulas = BTreeMap::from([("heavy".to_string(), HEAVY.to_string())]);
    let formula = base_view::formula::apply(&mut table, &formulas, &[], &budget);
    assert!(
        matches!(
            formula,
            Err(base_view::formula::FormulaError::Timeout { .. })
        ),
        "{formula:?}"
    );
    let custom = BTreeMap::from([("Heavy".to_string(), HEAVY.to_string())]);
    let view = BTreeMap::from([("price".to_string(), "Heavy".to_string())]);
    let started = std::time::Instant::now();
    let out = summary::compute(&table, &view, &custom, &BTreeMap::new(), &budget);
    assert!(
        started.elapsed() < std::time::Duration::from_millis(100),
        "{:?}",
        started.elapsed()
    );
    assert!(
        matches!(&out["price"], Err(summary::SummaryError::Timeout { name, .. }) if name == "Heavy"),
        "{out:?}"
    );
}

// งบเหลือ 100ms แต่ summary ตัวเดียวหนักพอจะใช้ 250ms: ต้องหยุดตามงบที่เหลือ
// ไม่วิ่งจนครบเพดานของตัวเอง และได้ error หมดเวลาของตาราง
#[test]
fn last_summary_stops_at_the_remaining_budget() {
    let table = table();
    let budget = base_view::formula::TableBudget::new(std::time::Duration::from_millis(100));
    let custom = BTreeMap::from([("Heavy".to_string(), HEAVY.to_string())]);
    let view = BTreeMap::from([("price".to_string(), "Heavy".to_string())]);
    let started = std::time::Instant::now();
    let out = summary::compute(&table, &view, &custom, &BTreeMap::new(), &budget);
    assert!(
        started.elapsed() < std::time::Duration::from_millis(200),
        "{:?}",
        started.elapsed()
    );
    assert!(
        matches!(&out["price"], Err(summary::SummaryError::Timeout { name, .. }) if name == "Heavy"),
        "{out:?}"
    );
}

// summary ที่ยาวเกินเพดานความยาวสูตรของ engine (10,000 ตัวอักษร) ต้องถูกปฏิเสธ
// ก่อนแปล ได้ error ของ summary นั้น ไม่ใช่แปลและคำนวณเสร็จ
#[test]
fn overlong_custom_summary_is_rejected() {
    let long = vec!["1"; 6_000].join("+");
    let custom = BTreeMap::from([("Long".to_string(), long)]);
    let view = BTreeMap::from([("price".to_string(), "Long".to_string())]);
    let out = summary::compute(&table(), &view, &custom, &BTreeMap::new(), &budget());
    assert!(
        matches!(&out["price"], Err(summary::SummaryError::Formula { name, message })
            if name == "Long" && message.contains("ยาวเกิน")),
        "{out:?}"
    );
}

// เลขจำนวนเต็มใหญ่สองค่าที่แปลงเป็น f64 แล้วเท่ากัน (9007199254740992 กับ ...993)
// groupOrder ระบุค่าหลัง ต้องได้กลุ่มนั้นกลุ่มเดียว ไม่ใช่ทั้งสองกลุ่ม
#[test]
fn large_integer_groups_stay_distinct() {
    let row = |path: &str, rank: &str| Row {
        path: path.into(),
        cells: BTreeMap::from([("rank".to_string(), rank.to_string())]),
    };
    let table = Table {
        columns: vec!["rank".into()],
        rows: vec![
            row("a.md", "9007199254740992"),
            row("b.md", "9007199254740993"),
        ],
    };
    let by = GroupBy {
        property: "rank".into(),
        direction: None,
    };
    let order: Vec<serde_yaml::Value> = serde_yaml::from_str("[9007199254740993]").unwrap();
    assert_eq!(
        keys(&group_rows(&table, &by, Some(&order))),
        vec!["9007199254740993"]
    );
}

// งบเวลาหมดแล้ว: summary built-in (เช่น Sum) ต้องได้ error หมดเวลาเหมือน summary ที่นิยามเอง
// ไม่ใช่ไล่ทุกแถวต่อไป (ไฟล์ .base ใส่ summary ได้ไม่จำกัดจำนวน)
#[test]
fn builtin_summaries_respect_the_spent_budget() {
    let budget = base_view::formula::TableBudget::new(std::time::Duration::ZERO);
    let view = BTreeMap::from([("price".to_string(), "Sum".to_string())]);
    let out = summary::compute(&table(), &view, &BTreeMap::new(), &BTreeMap::new(), &budget);
    assert!(
        matches!(&out["price"], Err(summary::SummaryError::Timeout { name, .. }) if name == "Sum"),
        "{out:?}"
    );
}

// งบเวลาไม่จำกัด (Duration::MAX) ต้องสร้างได้โดยไม่ล้ม และคำนวณได้ตามปกติ
#[test]
fn unlimited_budget_does_not_panic() {
    let budget = base_view::formula::TableBudget::new(std::time::Duration::MAX);
    let view = BTreeMap::from([("price".to_string(), "Sum".to_string())]);
    let out = summary::compute(&table(), &view, &BTreeMap::new(), &BTreeMap::new(), &budget);
    assert_eq!(out["price"], Ok("20".to_string()));
}

/// `.base` ที่เขียนชื่อแบบ Obsidian `note.price` ใช้ได้เหมือนเขียน `price` ทั้งคอลัมน์ (order),
/// การเรียง (sort) และสรุป (summaries): ช่องของแถวใช้ชื่อ property ตรง ๆ ไม่มี `note.` นำหน้า
/// คอลัมน์จึงได้ค่า เรียงจากน้อยไปมากได้ d c b a และผลรวมของ price คือ 20
#[test]
fn note_prefixed_names_work_like_plain_names() {
    let base = base_view::BaseFile::parse(
        "views:\n  - type: table\n    name: T\n    order:\n      - note.price\n    sort:\n      - property: note.price\n        direction: ASC\n    summaries:\n      note.price: Sum\n",
    )
    .unwrap();
    let view = &base.views[0];
    assert_eq!(
        base.columns(view),
        vec![("price".to_string(), "price".to_string())]
    );

    let mut sorted = table();
    base_view::apply_sort(&mut sorted, &view.sort);
    let paths: Vec<&str> = sorted.rows.iter().map(|row| row.path.as_str()).collect();
    assert_eq!(paths, ["d.md", "c.md", "b.md", "a.md"]);

    let result = summary::compute(
        &table(),
        &view.summaries,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &budget(),
    );
    assert_eq!(result.get("price").cloned(), Some(Ok("20".to_string())));
}

/// `price` กับ `note.price` คือคอลัมน์เดียวกัน: `.base` ที่ใส่ summary ให้ทั้งสองชื่อ
/// ได้ error ของคอลัมน์นั้นที่บอกว่าซ้ำ ไม่ใช่เงียบแล้วเหลืออันใดอันหนึ่ง
#[test]
fn summaries_for_the_same_column_under_two_names_are_reported() {
    let view = BTreeMap::from([
        ("price".to_string(), "Sum".to_string()),
        ("note.price".to_string(), "Average".to_string()),
    ]);
    let result = summary::compute(
        &table(),
        &view,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &budget(),
    );
    assert_eq!(
        result.get("price").cloned(),
        Some(Err(summary::SummaryError::Duplicate {
            column: "price".to_string()
        }))
    );
}
