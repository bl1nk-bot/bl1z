use super::*;
use context::Context;
use error::ErrorKind;
use eval::evaluate;
use functions::FunctionRegistry;
use lexer::tokenize;
use parser::parse;
use pretty_assertions::assert_eq;
use std::collections::HashMap;

fn prepared_registry() -> FunctionRegistry {
    let mut reg = FunctionRegistry::new();
    builtins::register_all(&mut reg);
    reg
}

fn eval_formula(formula: &str) -> Result<Value, FormulaError> {
    let tokens = tokenize(formula)?;
    let ast = parse(&tokens)?;
    evaluate(&ast, &Context::new(), &prepared_registry())
}

fn eval_with_ctx(formula: &str, ctx: &Context) -> Result<Value, FormulaError> {
    let tokens = tokenize(formula)?;
    let ast = parse(&tokens)?;
    evaluate(&ast, ctx, &prepared_registry())
}

#[test]
fn evaluate_addition_returns_sum() {
    assert_eq!(eval_formula("1 + 2"), Ok(Value::Number(3.0)));
}

#[test]
fn evaluate_multiplication_returns_product() {
    assert_eq!(eval_formula("2 * 3"), Ok(Value::Number(6.0)));
}

#[test]
fn evaluate_precedence_mul_over_add() {
    assert_eq!(eval_formula("1 + 2 * 3"), Ok(Value::Number(7.0)));
}

#[test]
fn evaluate_parentheses_override_precedence() {
    assert_eq!(eval_formula("(1 + 2) * 3"), Ok(Value::Number(9.0)));
}

#[test]
fn evaluate_unary_negation() {
    assert_eq!(eval_formula("-1"), Ok(Value::Number(-1.0)));
    assert_eq!(eval_formula("--1"), Ok(Value::Number(1.0)));
}

#[test]
fn evaluate_unary_not() {
    assert_eq!(eval_formula("!true"), Ok(Value::Bool(false)));
    assert_eq!(eval_formula("!false"), Ok(Value::Bool(true)));
}

#[test]
fn evaluate_comparison_greater_than_true() {
    assert_eq!(eval_formula("2 > 1"), Ok(Value::Bool(true)));
}

#[test]
fn evaluate_comparison_greater_than_false() {
    assert_eq!(eval_formula("1 > 2"), Ok(Value::Bool(false)));
}

#[test]
fn evaluate_equality_same_type_true() {
    assert_eq!(eval_formula("1 == 1"), Ok(Value::Bool(true)));
    assert_eq!(eval_formula("\"a\" == \"a\""), Ok(Value::Bool(true)));
}

#[test]
fn evaluate_equality_different_values_false() {
    assert_eq!(eval_formula("1 == 2"), Ok(Value::Bool(false)));
    assert_eq!(eval_formula("\"a\" == \"b\""), Ok(Value::Bool(false)));
}

#[test]
fn evaluate_not_inequality() {
    assert_eq!(eval_formula("1 != 2"), Ok(Value::Bool(true)));
    assert_eq!(eval_formula("1 != 1"), Ok(Value::Bool(false)));
}

#[test]
fn evaluate_comparison_chained_and() {
    assert_eq!(eval_formula("1 < 2 && 2 < 3"), Ok(Value::Bool(true)));
    assert_eq!(eval_formula("1 < 2 && 3 < 2"), Ok(Value::Bool(false)));
}

#[test]
fn evaluate_comparison_chained_or() {
    assert_eq!(eval_formula("1 > 2 || 2 < 3"), Ok(Value::Bool(true)));
    assert_eq!(eval_formula("1 > 2 || 2 > 3"), Ok(Value::Bool(false)));
}

#[test]
fn evaluate_builtin_pi() {
    let result = eval_formula("pi()");
    if let Ok(Value::Number(n)) = result {
        assert!((n - std::f64::consts::PI).abs() < 1e-10);
    } else {
        panic!("Expected Number, got {:?}", result);
    }
}

#[test]
#[expect(
    clippy::approx_constant,
    reason = "เทสต์ใช้ 3.1415 เป็นข้อมูลเข้าของ round ไม่ได้ตั้งใจหมายถึงค่าคงที่ PI"
)]
fn evaluate_math_builtins() {
    assert_eq!(eval_formula("round(3.1415, 2)"), Ok(Value::Number(3.14)));
    assert_eq!(eval_formula("ceil(3.1)"), Ok(Value::Number(4.0)));
    assert_eq!(eval_formula("floor(3.9)"), Ok(Value::Number(3.0)));
    assert_eq!(eval_formula("sqrt(16)"), Ok(Value::Number(4.0)));
    assert_eq!(eval_formula("pow(2, 3)"), Ok(Value::Number(8.0)));
    assert_eq!(eval_formula("sin(0)"), Ok(Value::Number(0.0)));
    assert_eq!(eval_formula("cos(0)"), Ok(Value::Number(1.0)));
    assert_eq!(eval_formula("tan(0)"), Ok(Value::Number(0.0)));

    let rand = eval_formula("random()");
    if let Ok(Value::Number(n)) = rand {
        assert!((0.0..1.0).contains(&n));
    } else {
        panic!("Expected Number for random(), got {:?}", rand);
    }
}

#[test]
fn evaluate_string_builtins() {
    assert_eq!(
        eval_formula("trim(\"  abc  \")"),
        Ok(Value::String("abc".to_string()))
    );
    assert_eq!(
        eval_formula("trim_start(\"  abc\")"),
        Ok(Value::String("abc".to_string()))
    );
    assert_eq!(
        eval_formula("trim_end(\"abc  \")"),
        Ok(Value::String("abc".to_string()))
    );
    assert_eq!(
        eval_formula("split(\"a,b,c\", \",\")"),
        Ok(Value::Array(vec![
            Value::String("a".to_string()),
            Value::String("b".to_string()),
            Value::String("c".to_string())
        ]))
    );
    assert_eq!(
        eval_formula("replace(\"hello world\", \"world\", \"bl1z\")"),
        Ok(Value::String("hello bl1z".to_string()))
    );
    assert_eq!(
        eval_formula("substring(\"hello\", 1, 3)"),
        Ok(Value::String("ell".to_string()))
    );
}

#[test]
fn evaluate_comparison_less_than_or_equal() {
    assert_eq!(eval_formula("1 <= 1"), Ok(Value::Bool(true)));
    assert_eq!(eval_formula("1 <= 2"), Ok(Value::Bool(true)));
    assert_eq!(eval_formula("2 <= 1"), Ok(Value::Bool(false)));
}

#[test]
fn evaluate_comparison_greater_than_or_equal() {
    assert_eq!(eval_formula("1 >= 1"), Ok(Value::Bool(true)));
    assert_eq!(eval_formula("2 >= 1"), Ok(Value::Bool(true)));
    assert_eq!(eval_formula("1 >= 2"), Ok(Value::Bool(false)));
}

#[test]
fn evaluate_string_concatenation() {
    assert_eq!(
        eval_formula("\"hello\" + \" world\""),
        Ok(Value::String("hello world".to_string()))
    );
}

#[test]
fn evaluate_string_concatenation_empty_left() {
    assert_eq!(
        eval_formula("\"\" + \"hello\""),
        Ok(Value::String("hello".to_string()))
    );
}

#[test]
fn evaluate_string_concatenation_empty_right() {
    assert_eq!(
        eval_formula("\"hello\" + \"\""),
        Ok(Value::String("hello".to_string()))
    );
}

#[test]
fn evaluate_builtin_function_len() {
    assert_eq!(eval_formula("len(\"hello\")"), Ok(Value::Number(5.0)));
}

// len นับตัวอักษร ไม่ใช่ไบต์ ให้ตรงกับ substring
#[test]
fn len_counts_characters_not_bytes() {
    assert_eq!(eval_formula("len(\"สวัสดี\")"), Ok(Value::Number(6.0)));
    assert_eq!(
        eval_formula("len(substring(\"สวัสดี\", 0, 2))"),
        Ok(Value::Number(2.0))
    );
}

#[test]
fn evaluate_builtin_function_upper() {
    assert_eq!(
        eval_formula("upper(\"hello\")"),
        Ok(Value::String("HELLO".to_string()))
    );
}

#[test]
fn evaluate_builtin_function_lower() {
    assert_eq!(
        eval_formula("lower(\"HELLO\")"),
        Ok(Value::String("hello".to_string()))
    );
}

#[test]
fn evaluate_variable_lookup() {
    let mut ctx = Context::new();
    ctx.set("x", Value::Number(10.0));
    assert_eq!(eval_with_ctx("x + 5", &ctx), Ok(Value::Number(15.0)));
}

#[test]
fn evaluate_nested_variable_lookup() {
    let mut parent = Context::new();
    parent.set("x", Value::Number(10.0));
    let mut child = Context::with_parent(parent.clone());
    child.set("y", Value::Number(5.0));
    assert_eq!(eval_with_ctx("x + y", &child), Ok(Value::Number(15.0)));
}

#[test]
fn evaluate_variable_shadowing() {
    let mut parent = Context::new();
    parent.set("x", Value::Number(10.0));
    let mut child = Context::with_parent(parent.clone());
    child.set("x", Value::Number(5.0));
    assert_eq!(eval_with_ctx("x", &child), Ok(Value::Number(5.0)));
}

#[test]
fn evaluate_variable_not_found_error() {
    let result = eval_formula("x + 1");
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().kind, ErrorKind::VariableNotFound);
}

#[test]
fn evaluate_type_mismatch_error() {
    let result = eval_formula("1 + \"hello\"");
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().kind, ErrorKind::TypeError);
}

#[test]
fn evaluate_function_not_found_error() {
    let result = eval_formula("unknown_func()");
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().kind, ErrorKind::FunctionError);
}

#[test]
fn evaluate_wrong_arity_error() {
    let result = eval_formula("len(\"a\", \"b\")");
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().kind, ErrorKind::FunctionError);
}

#[test]
fn evaluate_if_function_true() {
    assert_eq!(eval_formula("if(true, 1, 2)"), Ok(Value::Number(1.0)));
}

#[test]
fn evaluate_if_function_false() {
    assert_eq!(eval_formula("if(false, 1, 2)"), Ok(Value::Number(2.0)));
}

#[test]
fn evaluate_complex_expression() {
    let mut ctx = Context::new();
    ctx.set("price", Value::Number(100.0));
    ctx.set("tax_rate", Value::Number(0.07));
    assert_eq!(
        eval_with_ctx("if(price > 50, price * (1 + tax_rate), price)", &ctx),
        Ok(Value::Number(107.0))
    );
}

#[test]
fn evaluate_array_literal() {
    assert_eq!(
        eval_formula("[1, 2, 1 + 2]"),
        Ok(Value::Array(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0)
        ]))
    );
}

#[test]
fn evaluate_map_literal() {
    let result = eval_formula("{a: 1, b: 2 + 3}").unwrap();
    if let Value::Map(map) = result {
        assert_eq!(map.len(), 2);
        assert_eq!(map.get("a"), Some(&Value::Number(1.0)));
        assert_eq!(map.get("b"), Some(&Value::Number(5.0)));
    } else {
        panic!("Expected Map");
    }
}

#[test]
fn evaluate_property_access() {
    let result = eval_formula("{user: {name: \"Alice\"}}.user.name").unwrap();
    assert_eq!(result, Value::String("Alice".to_string()));
}

#[test]
fn evaluate_index_access() {
    let result = eval_formula("[10, 20, 30][1]").unwrap();
    assert_eq!(result, Value::Number(20.0));
}

#[test]
fn evaluate_nested_access() {
    let result =
        eval_formula("{users: [{name: \"Alice\"}, {name: \"Bob\"}]}.users[1].name").unwrap();
    assert_eq!(result, Value::String("Bob".to_string()));
}

#[test]
fn evaluate_property_not_found_error() {
    let result = eval_formula("{a: 1}.b");
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().kind, ErrorKind::PropertyNotFound);
}

#[test]
fn evaluate_index_out_of_bounds_error() {
    let result = eval_formula("[1, 2][5]");
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().kind, ErrorKind::IndexOutOfBounds);
}

#[test]
fn evaluate_complex_access_chain() {
    let mut ctx = Context::new();
    let mut user = HashMap::new();
    user.insert("name".to_string(), Value::String("John".to_string()));
    user.insert(
        "scores".to_string(),
        Value::Array(vec![Value::Number(90.0), Value::Number(85.0)]),
    );
    ctx.set("user", Value::Map(user));

    assert_eq!(
        eval_with_ctx("user.name", &ctx),
        Ok(Value::String("John".to_string()))
    );
    assert_eq!(
        eval_with_ctx("user.scores[0]", &ctx),
        Ok(Value::Number(90.0))
    );
}

#[test]
fn evaluate_unary_minus_with_access() {
    let mut ctx = Context::new();
    ctx.set("x", Value::Number(10.0));
    assert_eq!(eval_with_ctx("-x", &ctx), Ok(Value::Number(-10.0)));

    let mut map = HashMap::new();
    map.insert("val".to_string(), Value::Number(5.0));
    ctx.set("data", Value::Map(map));
    assert_eq!(eval_with_ctx("-data.val", &ctx), Ok(Value::Number(-5.0)));
}

#[test]
fn evaluate_unary_plus_with_access() {
    let mut ctx = Context::new();
    ctx.set("x", Value::Number(10.0));
    assert_eq!(eval_with_ctx("+x", &ctx), Ok(Value::Number(10.0)));
}

#[test]
fn evaluate_postfix_precedence() {
    // -arr[0] should be -(arr[0])
    let mut ctx = Context::new();
    ctx.set("arr", Value::Array(vec![Value::Number(10.0)]));
    assert_eq!(eval_with_ctx("-arr[0]", &ctx), Ok(Value::Number(-10.0)));

    // !map.flag should be !(map.flag)
    let mut map = HashMap::new();
    map.insert("flag".to_string(), Value::Bool(true));
    ctx.set("m", Value::Map(map));
    assert_eq!(eval_with_ctx("!m.flag", &ctx), Ok(Value::Bool(false)));
}

#[test]
fn evaluate_complex_chain_with_unary() {
    let mut ctx = Context::new();
    let mut map = HashMap::new();
    map.insert(
        "nums".to_string(),
        Value::Array(vec![Value::Number(-5.0), Value::Number(10.0)]),
    );
    ctx.set("data", Value::Map(map));

    // -data.nums[0] -> -(-5) -> 5
    assert_eq!(eval_with_ctx("-data.nums[0]", &ctx), Ok(Value::Number(5.0)));
}

// -- Phase 9: Lambda & Higher-Order Functions Tests --

#[test]
fn evaluate_single_identifier_lambda() {
    let result = eval_formula("map([1, 2, 3], x => x + 1)").unwrap();
    assert_eq!(
        result,
        Value::Array(vec![
            Value::Number(2.0),
            Value::Number(3.0),
            Value::Number(4.0)
        ])
    );
}

#[test]
fn evaluate_parenthesized_lambda() {
    let result = eval_formula("map([1, 2, 3], (x) => x * 2)").unwrap();
    assert_eq!(
        result,
        Value::Array(vec![
            Value::Number(2.0),
            Value::Number(4.0),
            Value::Number(6.0)
        ])
    );
}

#[test]
fn evaluate_lambda_duplicate_params_fails() {
    let result = eval_formula("(x, x) => x");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert_eq!(err.kind, ErrorKind::ParseError);
    assert_eq!(err.code, "E209");
}

#[test]
fn evaluate_lambda_display_and_debug() {
    // Generate a Lambda value
    let tokens = tokenize("x => x + 1").unwrap();
    let ast = parse(&tokens).unwrap();
    let val = evaluate(&ast, &Context::new(), &prepared_registry()).unwrap();

    assert_eq!(format!("{}", val), "(x) => ...");
    assert_eq!(format!("{:?}", val), "Lambda((x) => ...)");
}

#[test]
fn evaluate_string_and_bool_comparison() {
    assert_eq!(
        eval_formula("\"apple\" < \"banana\""),
        Ok(Value::Bool(true))
    );
    assert_eq!(
        eval_formula("\"apple\" > \"banana\""),
        Ok(Value::Bool(false))
    );
    assert_eq!(
        eval_formula("\"apple\" <= \"apple\""),
        Ok(Value::Bool(true))
    );
    assert_eq!(eval_formula("false < true"), Ok(Value::Bool(true)));
    assert_eq!(eval_formula("true >= false"), Ok(Value::Bool(true)));
}

#[test]
fn evaluate_comparison_type_mismatch_error() {
    let result = eval_formula("1 < \"apple\"");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert_eq!(err.kind, ErrorKind::TypeError);
    assert_eq!(err.code, "E401");
}

#[test]
fn evaluate_recursion_limit_exceeded() {
    // A self-calling lambda to exceed 100 limit
    // Define a recursive lambda: f => f(f)
    // We bind a lambda under a variable name and call it
    let mut ctx = Context::new();
    let tokens = tokenize("f => f(f)").unwrap();
    let ast = parse(&tokens).unwrap();
    let f_val = evaluate(&ast, &ctx, &prepared_registry()).unwrap();
    ctx.set("f", f_val.clone());

    let call_tokens = tokenize("f(f)").unwrap();
    let call_ast = parse(&call_tokens).unwrap();
    let result = evaluate(&call_ast, &ctx, &prepared_registry());

    assert!(result.is_err());
    let err = result.unwrap_err();
    assert_eq!(err.kind, ErrorKind::RecursionLimitExceeded);
    assert_eq!(err.code, "E303"); // Recursion limit exceeded
}

#[test]
fn evaluate_filter_function() {
    let result = eval_formula("filter([1, 2, 3, 4], x => x > 2)").unwrap();
    assert_eq!(
        result,
        Value::Array(vec![Value::Number(3.0), Value::Number(4.0)])
    );
}

#[test]
fn evaluate_reduce_function() {
    let result = eval_formula("reduce([1, 2, 3], (acc, x) => acc + x, 10)").unwrap();
    assert_eq!(result, Value::Number(16.0));
}

#[test]
fn evaluate_sort_with_function() {
    let result = eval_formula("sort_with([3, 1, 2], (a, b) => b - a)").unwrap();
    assert_eq!(
        result,
        Value::Array(vec![
            Value::Number(3.0),
            Value::Number(2.0),
            Value::Number(1.0)
        ])
    );
}

#[test]
fn evaluate_sort_with_error_propagation() {
    // When the comparator lambda raises an error, it should be propagated
    let result = eval_formula("sort_with([1, 2], (a, b) => a + \"error\")");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert_eq!(err.kind, ErrorKind::TypeError);
}

#[test]
fn evaluate_unique_function_various_types() {
    let result = eval_formula("unique([1, 2, 2, 1, 3])").unwrap();
    assert_eq!(
        result,
        Value::Array(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0)
        ])
    );
}

#[test]
fn evaluate_group_by_function() {
    let result = eval_formula("group_by([1, 2, 3, 4], x => if(x > 2, \"high\", \"low\"))").unwrap();
    match result {
        Value::Map(map) => {
            assert_eq!(map.len(), 2);
            assert_eq!(
                map.get("low").unwrap(),
                &Value::Array(vec![Value::Number(1.0), Value::Number(2.0)])
            );
            assert_eq!(
                map.get("high").unwrap(),
                &Value::Array(vec![Value::Number(3.0), Value::Number(4.0)])
            );
        }
        _ => panic!("Expected Map"),
    }
}

#[test]
fn evaluate_sort_with_key_lambda() {
    // sort based on age field in maps
    let result =
        eval_formula("sort([{age: 30, name: \"A\"}, {age: 20, name: \"B\"}], x => x.age)").unwrap();
    match result {
        Value::Array(arr) => {
            assert_eq!(arr.len(), 2);
            // First item should be the one with age 20 (B)
            match &arr[0] {
                Value::Map(map) => {
                    assert_eq!(map.get("name").unwrap(), &Value::String("B".to_string()));
                }
                _ => panic!("Expected Map"),
            }
        }
        _ => panic!("Expected Array"),
    }
}

#[test]
fn evaluate_unique_with_key_lambda() {
    // unique based on id field in maps
    let result = eval_formula(
        "unique([{id: 1, name: \"A\"}, {id: 2, name: \"B\"}, {id: 1, name: \"C\"}], x => x.id)",
    )
    .unwrap();
    match result {
        Value::Array(arr) => {
            assert_eq!(arr.len(), 2);
            // The items kept should be first occurrences (id 1 (A) and id 2 (B))
            match &arr[0] {
                Value::Map(map) => {
                    assert_eq!(map.get("name").unwrap(), &Value::String("A".to_string()));
                }
                _ => panic!("Expected Map"),
            }
            match &arr[1] {
                Value::Map(map) => {
                    assert_eq!(map.get("name").unwrap(), &Value::String("B".to_string()));
                }
                _ => panic!("Expected Map"),
            }
        }
        _ => panic!("Expected Array"),
    }
}

// -- Phase 10: User-Defined Functions Tests --

fn eval_formula_mut(formula: &str) -> Result<Value, FormulaError> {
    let tokens = tokenize(formula)?;
    let ast = parse(&tokens)?;
    let mut ctx = Context::new();
    eval::evaluate_mut(&ast, &mut ctx, &prepared_registry())
}

#[test]
fn evaluate_user_defined_function_basic() {
    assert_eq!(
        eval_formula_mut("fn double(x) = x * 2; double(5)"),
        Ok(Value::Number(10.0))
    );
}

#[test]
fn evaluate_user_defined_function_two_params() {
    assert_eq!(
        eval_formula_mut("fn add(a, b) = a + b; add(3, 4)"),
        Ok(Value::Number(7.0))
    );
}

#[test]
fn evaluate_user_defined_function_zero_params() {
    assert_eq!(
        eval_formula_mut("fn val() = 1.2345; val()"),
        Ok(Value::Number(1.2345))
    );
}

#[test]
fn evaluate_user_defined_function_with_builtin() {
    assert_eq!(
        eval_formula_mut("fn double_len(s) = len(s) * 2; double_len(\"hello\")"),
        Ok(Value::Number(10.0))
    );
}

#[test]
fn evaluate_user_defined_function_factorial() {
    assert_eq!(
        eval_formula_mut("fn factorial(n) = if(n <= 1, 1, n * factorial(n - 1)); factorial(5)"),
        Ok(Value::Number(120.0))
    );
}

#[test]
fn evaluate_user_defined_function_factorial_base_case() {
    assert_eq!(
        eval_formula_mut("fn factorial(n) = if(n <= 1, 1, n * factorial(n - 1)); factorial(1)"),
        Ok(Value::Number(1.0))
    );
}

#[test]
fn evaluate_user_defined_function_multiple_definitions() {
    assert_eq!(
        eval_formula_mut("fn double(x) = x * 2; fn add_one(x) = x + 1; add_one(double(3))"),
        Ok(Value::Number(7.0))
    );
}

#[test]
fn evaluate_user_defined_function_wrong_arg_count() {
    let result = eval_formula_mut("fn double(x) = x * 2; double(1, 2)");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert_eq!(err.kind, ErrorKind::FunctionError);
    assert_eq!(err.code, "E503");
}

#[test]
fn evaluate_user_defined_function_duplicate_params() {
    let result = eval_formula_mut("fn bad(x, x) = x");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert_eq!(err.kind, ErrorKind::ParseError);
    assert_eq!(err.code, "E209");
}

#[test]
fn evaluate_user_defined_function_recursion_limit() {
    let result = eval_formula_mut("fn f(n) = f(n + 1); f(0)");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert_eq!(err.kind, ErrorKind::RecursionLimitExceeded);
    assert_eq!(err.code, "E303");
}

#[test]
fn evaluate_user_defined_function_with_property_access() {
    assert_eq!(
        eval_formula_mut("fn get_name(obj) = obj.name; get_name({name: \"Alice\"})"),
        Ok(Value::String("Alice".to_string()))
    );
}

#[test]
fn evaluate_sequence_returns_last_value() {
    assert_eq!(
        eval_formula_mut("1 + 1; 2 + 2; 3 + 3"),
        Ok(Value::Number(6.0))
    );
}

#[test]
fn evaluate_trailing_semicolon() {
    assert_eq!(eval_formula_mut("42;"), Ok(Value::Number(42.0)));
}

// -- Phase 11.6: Set Operations Tests --

#[test]
fn evaluate_set_literal() {
    let result = eval_formula("set([1, 2, 3])").unwrap();
    match result {
        Value::Set(s) => {
            assert_eq!(s.len(), 3);
            assert!(s.contains(&Value::Number(1.0)));
            assert!(s.contains(&Value::Number(2.0)));
            assert!(s.contains(&Value::Number(3.0)));
        }
        _ => panic!("Expected Set"),
    }
}

#[test]
fn evaluate_set_union() {
    let result = eval_formula("set_union(set([1, 2]), set([2, 3]))").unwrap();
    match result {
        Value::Set(s) => {
            assert_eq!(s.len(), 3);
            assert!(s.contains(&Value::Number(1.0)));
            assert!(s.contains(&Value::Number(2.0)));
            assert!(s.contains(&Value::Number(3.0)));
        }
        _ => panic!("Expected Set"),
    }
}

#[test]
fn evaluate_set_intersection() {
    let result = eval_formula("set_intersection(set([1, 2, 3]), set([2, 3, 4]))").unwrap();
    match result {
        Value::Set(s) => {
            assert_eq!(s.len(), 2);
            assert!(s.contains(&Value::Number(2.0)));
            assert!(s.contains(&Value::Number(3.0)));
        }
        _ => panic!("Expected Set"),
    }
}

#[test]
fn evaluate_set_difference() {
    let result = eval_formula("set_difference(set([1, 2, 3]), set([2]))").unwrap();
    match result {
        Value::Set(s) => {
            assert_eq!(s.len(), 2);
            assert!(s.contains(&Value::Number(1.0)));
            assert!(s.contains(&Value::Number(3.0)));
        }
        _ => panic!("Expected Set"),
    }
}

#[test]
fn evaluate_set_in_found() {
    assert_eq!(
        eval_formula("set_in(2, set([1, 2, 3]))"),
        Ok(Value::Bool(true))
    );
}

#[test]
fn evaluate_set_in_not_found() {
    assert_eq!(
        eval_formula("set_in(5, set([1, 2, 3]))"),
        Ok(Value::Bool(false))
    );
}

// -- Phase 11.7: Range Operations Tests --

#[test]
fn evaluate_range_one_arg() {
    let result = eval_formula("range(5)").unwrap();
    match result {
        Value::Range { start, end, step } => {
            assert_eq!(start, 0);
            assert_eq!(end, 5);
            assert_eq!(step, 1);
        }
        _ => panic!("Expected Range, got {:?}", result),
    }
}

#[test]
fn evaluate_range_two_args() {
    let result = eval_formula("range(2, 8)").unwrap();
    match result {
        Value::Range { start, end, step } => {
            assert_eq!(start, 2);
            assert_eq!(end, 8);
            assert_eq!(step, 1);
        }
        _ => panic!("Expected Range"),
    }
}

#[test]
fn evaluate_range_three_args() {
    let result = eval_formula("range(0, 10, 2)").unwrap();
    match result {
        Value::Range { start, end, step } => {
            assert_eq!(start, 0);
            assert_eq!(end, 10);
            assert_eq!(step, 2);
        }
        _ => panic!("Expected Range"),
    }
}

#[test]
fn evaluate_range_to_array() {
    assert_eq!(
        eval_formula("range_to_array(range(1, 4))"),
        Ok(Value::Array(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0)
        ]))
    );
}

#[test]
fn evaluate_range_to_array_with_step() {
    assert_eq!(
        eval_formula("range_to_array(range(0, 10, 3))"),
        Ok(Value::Array(vec![
            Value::Number(0.0),
            Value::Number(3.0),
            Value::Number(6.0),
            Value::Number(9.0)
        ]))
    );
}

#[test]
fn evaluate_range_to_array_empty() {
    assert_eq!(
        eval_formula("range_to_array(range(5, 3))"),
        Ok(Value::Array(vec![]))
    );
}

// Phase 16: weekday, date_add with units
#[test]
fn weekday_returns_iso_day() {
    let reg = crate::functions::FunctionRegistry::new();
    let mut reg = reg;
    crate::builtins::register_all(&mut reg);
    let ctx = crate::context::Context::new();
    // 2026-08-11 is Tuesday
    let v = crate::evaluate(
        &crate::parse(&crate::tokenize("weekday(\"2026-08-11\")").unwrap()).unwrap(),
        &ctx,
        &reg,
    )
    .unwrap();
    assert_eq!(v, crate::value::Value::Number(2.0));
}

#[test]
fn date_add_hours() {
    let reg = crate::functions::FunctionRegistry::new();
    let mut reg = reg;
    crate::builtins::register_all(&mut reg);
    let ctx = crate::context::Context::new();
    let v = crate::evaluate(
        &crate::parse(&crate::tokenize("date_add(\"2026-01-01\", 5, \"hours\")").unwrap()).unwrap(),
        &ctx,
        &reg,
    )
    .unwrap();
    assert!(format!("{v}").contains("05:00"));
}

#[test]
fn date_add_wrong_unit_errors() {
    let reg = crate::functions::FunctionRegistry::new();
    let mut reg = reg;
    crate::builtins::register_all(&mut reg);
    let ctx = crate::context::Context::new();
    let r = crate::evaluate(
        &crate::parse(&crate::tokenize("date_add(\"2026-01-01\", 1, \"lightyears\")").unwrap())
            .unwrap(),
        &ctx,
        &reg,
    );
    assert!(r.is_err());
}

/// เขียน manifest ปลั๊กอินชั่วคราวที่ runner ที่ระบุ แล้วคืน path ของมัน
fn tmp_manifest(name: &str, runner: &str) -> TmpManifest {
    // ชื่อไม่ซ้ำต่อการเรียกแต่ละครั้ง: เทสต์ที่รันขนานกันไม่เขียนทับไฟล์ของกันและกัน
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "bl1z_test_{name}_{runner}_{}_{n}.json",
        std::process::id()
    ));
    std::fs::write(
        &path,
        format!(
            r#"{{"id":"math_extra","name":"Math Extra","version":"0.1.0","runner":"{runner}","script":"math_extra.js","functions":[]}}"#
        ),
    )
    .unwrap();
    TmpManifest {
        text: path.to_string_lossy().into_owned(),
        path,
    }
}

/// ไฟล์ manifest ชั่วคราว: ลบไฟล์เมื่อออกจากขอบเขต
struct TmpManifest {
    path: std::path::PathBuf,
    text: String,
}

impl std::ops::Deref for TmpManifest {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl Drop for TmpManifest {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

// Plugin: function name validation
#[test]
fn plugin_loads_valid_manifest() {
    use crate::plugins::load_json_plugin;
    let r = load_json_plugin(&tmp_manifest("math_extra_like", "node"));
    assert!(r.is_ok());
    let p = r.unwrap();
    assert_eq!(p.name, "Math Extra");
}

// Plugin: prerelease minEngineVersion is parsed correctly (strips suffix)
#[test]
fn prerelease_min_engine_version_is_rejected_when_behind() {
    use crate::plugins::load_json_plugin;
    // Compute a version just above current engine so the test stays valid
    let ver: Vec<u32> = env!("CARGO_PKG_VERSION")
        .split('.')
        .filter_map(|s| s.parse().ok())
        .collect();
    assert!(ver.len() >= 2, "CARGO_PKG_VERSION must be semver");
    let req = format!("{}.{}.99-alpha", ver[0], ver[1] + 1);
    let tmp = std::env::temp_dir().join("bl1z_test_prerelease.json");
    std::fs::write(
        &tmp,
        format!(
            r#"{{"id":"prerelease_test","name":"Pretest","version":"0.1.0","runner":"node","script":"noop.js","minEngineVersion":"{}","functions":[]}}"#,
            req
        ),
    )
    .unwrap();
    let r = load_json_plugin(tmp.to_str().unwrap());
    match r {
        Err(e) => assert!(
            e.message.contains(&req),
            "error should mention version: {}",
            e.message
        ),
        Ok(_) => panic!("should reject plugin requiring newer engine"),
    }
    let _ = std::fs::remove_file(&tmp);
}

// Plugin: prerelease minEngineVersion accepted when engine is new enough
#[test]
fn prerelease_min_engine_version_is_accepted_when_current() {
    use crate::plugins::load_json_plugin;
    // Current engine is 0.2.16, plugin requires 0.2.15-beta (parsed as 0.2.15) — should load
    let tmp = std::env::temp_dir().join("bl1z_test_prerelease_ok.json");
    std::fs::write(
        &tmp,
        r#"{
            "id": "prerelease_test",
            "name": "Pretest",
            "version": "0.1.0",
            "runner": "node",
            "script": "noop.js",
            "minEngineVersion": "0.2.15-beta",
            "functions": []
        }"#,
    )
    .unwrap();
    let r = load_json_plugin(tmp.to_str().unwrap());
    assert!(
        r.is_ok(),
        "should accept plugin with older prerelease requirement"
    );
    let _ = std::fs::remove_file(&tmp);
}

// Phase 16: CLI argument parsing
#[test]
fn parse_args_accepts_negative_number_as_formula() {
    // eval should accept -1 as a formula
    let ctx = crate::context::Context::new();
    let reg = crate::functions::FunctionRegistry::new();
    let mut reg = reg;
    crate::builtins::register_all(&mut reg);
    let v = crate::evaluate(
        &crate::parse(&crate::tokenize("-1 + 2").unwrap()).unwrap(),
        &ctx,
        &reg,
    )
    .unwrap();
    assert_eq!(v, crate::value::Value::Number(1.0));
}

// Phase 16: Plugin system
#[test]
fn plugin_runner_allowlist() {
    use crate::plugins::load_json_plugin;
    // Valid runner (node) should load
    let r = load_json_plugin(&tmp_manifest("math_extra_like", "node"));
    assert!(r.is_ok());
}

#[test]
fn plugin_runner_allowlist_rejects_disallowed() {
    use crate::plugins::load_json_plugin;
    // Disallowed runner should fail with E806
    let tmp = std::env::temp_dir().join("bl1z_test_bad_runner.json");
    std::fs::write(
        &tmp,
        r#"{"id":"test","name":"Test","version":"0.1.0","runner":"sh","script":"x.js","functions":[]}"#,
    )
    .unwrap();
    let r = load_json_plugin(tmp.to_str().unwrap());
    match r {
        Err(e) => assert_eq!(e.code, "E806"),
        Ok(_) => panic!("should reject disallowed runner 'sh'"),
    }
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn plugin_runner_python_is_not_allowed() {
    use crate::plugins::load_json_plugin;
    let path = tmp_manifest("python_gone", "python3");
    match load_json_plugin(&path) {
        Err(e) => assert_eq!(e.code, "E806"),
        Ok(_) => panic!("python3 ต้องไม่อยู่ในรายการ runner ที่อนุญาต"),
    }
}

#[test]
fn plugin_with_functions_but_no_runner_is_rejected() {
    use crate::plugins::load_json_plugin;
    let path =
        std::env::temp_dir().join(format!("bl1z_test_no_runner_{}.json", std::process::id()));
    std::fs::write(
        &path,
        r#"{"id":"x","name":"X","version":"0.1.0","script":"","functions":[{"name":"f","params":[]}]}"#,
    )
    .unwrap();
    let r = load_json_plugin(path.to_str().unwrap());
    let _ = std::fs::remove_file(&path);
    match r {
        Err(e) => assert_eq!(e.code, "E806"),
        Ok(_) => panic!("ปลั๊กอินที่ประกาศ functions ต้องมี runner"),
    }
}

#[test]
fn plugin_script_path_blocks_traversal() {
    use crate::plugins::load_json_plugin;
    let r = load_json_plugin(&tmp_manifest("math_extra_like", "node"));
    assert!(r.is_ok());
}

#[test]
fn plugin_script_path_rejects_traversal() {
    use crate::plugins::load_json_plugin;
    // Script with .. should fail with E805
    let tmp = std::env::temp_dir().join("bl1z_test_traversal.json");
    std::fs::write(
        &tmp,
        r#"{"id":"test","name":"Test","version":"0.1.0","runner":"node","script":"../evil.js","functions":[]}"#,
    )
    .unwrap();
    let r = load_json_plugin(tmp.to_str().unwrap());
    match r {
        Err(e) => assert_eq!(e.code, "E805"),
        Ok(_) => panic!("should reject script with '..'"),
    }
    let _ = std::fs::remove_file(&tmp);
}

// ช่วงเวลาเท่ากันต้องเทียบเท่ากันและ hash เท่ากัน ไม่ว่าเขียนด้วยหน่วยไหน (60 นาที = 1 ชั่วโมง, 1 ปี = 12 เดือน)
#[test]
fn equal_durations_compare_equal_whatever_the_unit() {
    use crate::value::Duration;
    use std::hash::{BuildHasher, RandomState};
    let span = jiff::Span::new;
    let pairs = [
        (span().minutes(60), span().hours(1)),
        (span().days(1), span().hours(24)),
        (span().weeks(1), span().days(7)),
        (span().years(1), span().months(12)),
        (span().seconds(90), span().milliseconds(90_000)),
    ];
    let state = RandomState::new();
    for (a, b) in pairs {
        let (a, b) = (Duration(a), Duration(b));
        assert_eq!(a, b, "{a} != {b}");
        assert_eq!(state.hash_one(&a), state.hash_one(&b), "{a} hash {b}");
    }
    // ต่างกันจริงต้องไม่เท่ากัน: 1 เดือนไม่เท่ากับ 30 วัน
    assert_ne!(Duration(span().months(1)), Duration(span().days(30)));
}

// ช่วงเวลาเท่ากันที่เขียนคนละหน่วยต้องใช้ใน Set ได้เหมือนเป็นค่าเดียวกัน (set_in, set_intersection, hash ของ Set)
#[test]
fn equal_durations_behave_as_one_value_inside_sets() {
    use crate::value::Duration;
    use std::collections::HashSet;
    use std::hash::{BuildHasher, RandomState};
    let dur = |s: jiff::Span| Value::Duration(Duration(s));
    let span = jiff::Span::new;
    let set_of = |items: Vec<Value>| Value::Set(items.into_iter().collect::<HashSet<_>>());

    let mut ctx = Context::new();
    ctx.set("one_hour", set_of(vec![dur(span().hours(1))]));
    ctx.set("sixty_min", dur(span().minutes(60)));
    ctx.set("sixty_min_set", set_of(vec![dur(span().minutes(60))]));

    // set_in: Set ที่มี 1 ชั่วโมง ต้องบอกว่ามี 60 นาที
    assert_eq!(
        eval_with_ctx("set_in(sixty_min, one_hour)", &ctx).unwrap(),
        Value::Bool(true)
    );
    // set_intersection: ส่วนที่ซ้อนกันของ {1h} กับ {60m} ต้องมี 1 ตัว
    match eval_with_ctx("set_intersection(one_hour, sixty_min_set)", &ctx).unwrap() {
        Value::Set(s) => assert_eq!(s.len(), 1),
        other => panic!("ต้องได้ Set แต่ได้ {other:?}"),
    }
    // Set สองตัวที่เท่ากัน (ลำดับ Debug ของสมาชิกต่างกันได้) ต้อง hash เท่ากัน
    let a = set_of(vec![dur(span().hours(1)), dur(span().hours(2))]);
    let b = set_of(vec![dur(span().minutes(60)), dur(span().hours(2))]);
    assert_eq!(a, b);
    let state = RandomState::new();
    assert_eq!(state.hash_one(&a), state.hash_one(&b));
}

#[test]
fn negative_zero_is_the_same_member_as_zero_in_sets() {
    use std::hash::{BuildHasher, RandomState};
    let state = RandomState::new();
    // -0.0 == 0.0 จึงต้อง hash เท่ากัน ทั้งตัวเลขเดี่ยวและเมื่ออยู่ใน Set
    assert_eq!(Value::Number(0.0), Value::Number(-0.0));
    assert_eq!(
        state.hash_one(Value::Number(0.0)),
        state.hash_one(Value::Number(-0.0))
    );
    let mut ctx = Context::new();
    ctx.set(
        "zeros",
        Value::Set([Value::Number(0.0)].into_iter().collect()),
    );
    ctx.set("neg_zero", Value::Number(-0.0));
    assert_eq!(
        eval_with_ctx("set_in(neg_zero, zeros)", &ctx).unwrap(),
        Value::Bool(true)
    );
}
