use bl1z_base::{File, Link};
use bl1z_base::{Value, global};
use chrono::Duration as TimeDelta;
use std::collections::BTreeMap;

#[test]
fn date_arithmetic_and_dynamic_formatting_work() {
    let due = global::date("2026-12-10 00:00:00").unwrap();
    let today = global::date("2026-12-01 00:00:00").unwrap();
    assert_eq!(
        due.sub(&today).unwrap().field("days").unwrap(),
        Value::Number(9.0)
    );
    assert_eq!(
        due.call("format", &[Value::String("DD/MM/YYYY".into())])
            .unwrap(),
        Value::String("10/12/2026".into())
    );
}

#[test]
fn string_and_collection_methods_work() {
    let text = Value::String("hello world".into());
    assert_eq!(
        text.call(
            "containsAll",
            &[Value::String("hello".into()), Value::String("world".into())]
        )
        .unwrap(),
        Value::Bool(true)
    );
    let values = Value::List(vec![
        Value::Number(2.0),
        Value::Number(1.0),
        Value::Number(2.0),
    ]);
    assert_eq!(
        values.call("unique", &[]).unwrap(),
        Value::List(vec![Value::Number(2.0), Value::Number(1.0)])
    );
}

#[test]
fn vault_fields_and_global_helpers_work() {
    let file = global::file("notes/project.md");
    assert_eq!(
        file.field("basename").unwrap(),
        Value::String("project".into())
    );
    assert_eq!(global::escape_html("<x>&").as_str(), "&lt;x&gt;&amp;");
}

#[test]
fn duration_operations_reject_overflow_and_calendar_fields() {
    let huge = bl1z_base::datetime::parse_duration("9223372036854775807ms 1ms");
    assert!(huge.is_err());

    let d = Value::Duration(bl1z_base::Duration {
        months: i32::MAX,
        span: TimeDelta::zero(),
    });
    assert!(d.field("months").is_err());
    assert!(d.field("years").is_err());
}

#[test]
fn text_methods_handle_regex_limits_empty_separator_and_unicode_whitespace() {
    let text = Value::String("a,b,c,d".into());
    assert_eq!(
        text.call("split", &[Value::String(",".into()), Value::Number(2.0)])
            .unwrap(),
        Value::List(vec![Value::String("a".into()), Value::String("b".into())])
    );
    assert!(text.call("split", &[Value::String(String::new())]).is_err());
    assert_eq!(
        Value::String("a1b22c".into())
            .call("split", &[Value::Regex(r"\d+".into())])
            .unwrap(),
        Value::List(vec![
            Value::String("a".into()),
            Value::String("b".into()),
            Value::String("c".into()),
        ])
    );
    assert_eq!(
        Value::String("élÉphant\tde  monde".into())
            .call("title", &[])
            .unwrap(),
        Value::String("Éléphant De Monde".into())
    );
    assert_eq!("abc".to_string(), "abc");
}

#[test]
fn number_bounds_and_nan_sort_are_safe() {
    let n = Value::Number(1.25);
    assert!(n.call("round", &[Value::Number(400.0)]).is_err());
    assert!(n.call("toFixed", &[Value::Number(-1.0)]).is_err());
    assert!(n.call("toFixed", &[Value::Number(400.0)]).is_err());
    let list = Value::List(vec![Value::Number(f64::NAN), Value::Number(1.0)]);
    assert!(list.call("sort", &[]).is_ok());
}

#[test]
fn file_metadata_fields_are_exposed() {
    let mut properties = BTreeMap::new();
    properties.insert("status".into(), Value::String("done".into()));
    let file = Value::File(File {
        path: "notes/project.md".into(),
        tags: vec!["#work".into()],
        links: vec!["other.md".into()],
        properties,
        ..File::default()
    });
    assert_eq!(
        file.field("tags").unwrap(),
        Value::List(vec![Value::String("#work".into())])
    );
    assert_eq!(
        file.field("links").unwrap(),
        Value::List(vec![Value::String("other.md".into())])
    );
    assert_eq!(
        file.field("properties").unwrap().field("status").unwrap(),
        Value::String("done".into())
    );
    assert_eq!(
        Value::Link(Link {
            path: "x".into(),
            display: None
        })
        .call("toString", &[])
        .unwrap(),
        Value::String("[[x]]".into())
    );
}
