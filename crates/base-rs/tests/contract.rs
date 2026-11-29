use base_rs::{global, Value};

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
