//! method call: `a.f(x)` ทำงานเหมือน `f(a, x)` และ `contains` ใช้กับ array และ null ได้

use bl1z::{Context, FunctionRegistry, Value, builtins, evaluate, parse, tokenize};

fn eval_with(src: &str, context: &Context) -> Value {
    let mut registry = FunctionRegistry::new();
    builtins::register_all(&mut registry);
    let ast = parse(&tokenize(src).expect("tokenize")).expect("parse");
    evaluate(&ast, context, &registry).expect("evaluate")
}

fn eval(src: &str) -> Value {
    eval_with(src, &Context::new())
}

#[test]
fn method_call_equals_function_call_with_receiver_first() {
    assert_eq!(eval(r#""abc".contains("b")"#), Value::Bool(true));
    assert_eq!(eval(r#""abc".contains("z")"#), Value::Bool(false));
    assert_eq!(eval(r#""  x ".trim().upper()"#), Value::String("X".into()));
}

#[test]
fn method_call_on_variable() {
    let mut context = Context::new();
    context.set("status", Value::String("done".into()));
    assert_eq!(
        eval_with(r#"status.contains("do")"#, &context),
        Value::Bool(true)
    );
}

#[test]
fn property_access_without_parentheses_still_works() {
    let mut context = Context::new();
    let mut map = std::collections::HashMap::new();
    map.insert("name".to_string(), Value::String("a".into()));
    context.set("file", Value::Map(map));
    assert_eq!(eval_with("file.name", &context), Value::String("a".into()));
}

#[test]
fn contains_checks_array_elements_and_null_is_false() {
    assert_eq!(eval(r#"[1, 2].contains(2)"#), Value::Bool(true));
    assert_eq!(eval(r#"["a", "b"].contains("c")"#), Value::Bool(false));
    let mut context = Context::new();
    context.set("missing", Value::Null);
    assert_eq!(
        eval_with(r#"missing.contains("x")"#, &context),
        Value::Bool(false)
    );
}
