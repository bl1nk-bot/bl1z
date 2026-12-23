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

// method บนตัวเลขทศนิยมที่ไม่มีวงเล็บ: `2.5.abs()` ต้องเท่ากับ `abs(2.5)`
// และทศนิยมธรรมดากับ `(2.5).abs()` ยังทำงานเหมือนเดิม
#[test]
fn method_call_on_decimal_literal() {
    assert_eq!(eval("2.5.abs()"), Value::Number(2.5));
    assert_eq!(eval("(2.5).abs()"), Value::Number(2.5));
    assert_eq!(eval("2.5 + 1"), Value::Number(3.5));
}

// span ของ method call ต้องครอบทั้ง `receiver.f(...)` จนถึงวงเล็บปิด
// เพื่อให้ error ของ arity หรือชื่อฟังก์ชันชี้ทั้งนิพจน์
#[test]
fn method_call_span_covers_closing_paren() {
    let src = r#"name.contains("x")"#;
    let tokens = tokenize(src).unwrap();
    let close = tokens
        .iter()
        .rev()
        .find(|token| token.lexeme == ")")
        .expect("closing paren token");
    let ast = parse(&tokens).unwrap();
    assert_eq!(ast.meta.span.start, tokens[0].span.start);
    assert_eq!(ast.meta.span.end, close.span.end);
}

// range ใหญ่เกินขีดต้องคืน error ไม่จองหน่วยความจำจนแอปตาย
#[test]
fn huge_range_to_array_is_an_error() {
    let mut registry = FunctionRegistry::new();
    builtins::register_all(&mut registry);
    let ast = parse(&tokenize("range_to_array(range(0, 1000000000))").unwrap()).unwrap();
    assert!(evaluate(&ast, &Context::new(), &registry).is_err());
}

// ตัวเลขที่ลงท้ายด้วยจุด (`2.`) ยังเป็นตัวเลขเหมือนเดิม
// ส่วน `2.abs()` คือเรียก method กับ 2 และ `2.5.abs()` คือ 2.5 แล้วเรียก method
#[test]
fn trailing_dot_number_and_method_on_number() {
    assert_eq!(eval("2. + 1"), Value::Number(3.0));
    assert_eq!(eval("2."), Value::Number(2.0));
    assert_eq!(eval("(0 - 2).abs()"), Value::Number(2.0));
    assert_eq!(eval("2.abs()"), Value::Number(2.0));
    assert_eq!(eval("2.5.abs()"), Value::Number(2.5));
}

// max/min/sum/avg ข้าม null แบบสเปรดชีต (ช่องว่างไม่ใช่ศูนย์และไม่ทำให้ล้ม)
#[test]
fn aggregates_skip_null() {
    let mut context = Context::new();
    context.set(
        "xs",
        Value::Array(vec![Value::Number(4.0), Value::Null, Value::Number(2.0)]),
    );
    assert_eq!(eval_with("max(xs)", &context), Value::Number(4.0));
    assert_eq!(eval_with("min(xs)", &context), Value::Number(2.0));
    assert_eq!(eval_with("sum(xs)", &context), Value::Number(6.0));
    assert_eq!(eval_with("avg(xs)", &context), Value::Number(3.0));
}
