//! `if()` แบบ truthy และแบบสองช่อง (ตามสูตรของ Obsidian Bases)

use bl1z::{Context, FunctionRegistry, Value, evaluate, parse, tokenize};

fn run(source: &str) -> Value {
    let mut registry = FunctionRegistry::new();
    bl1z::builtins::register_all(&mut registry);
    let expr = parse(&tokenize(source).unwrap()).unwrap();
    evaluate(&expr, &Context::new(), &registry).unwrap()
}

#[test]
fn non_bool_conditions_follow_truthiness() {
    for falsy in ["0", "\"\"", "null"] {
        assert_eq!(
            run(&format!("if({falsy}, 1, 2)")),
            Value::Number(2.0),
            "{falsy}"
        );
    }
    for truthy in ["5", "\"a\""] {
        assert_eq!(
            run(&format!("if({truthy}, 1, 2)")),
            Value::Number(1.0),
            "{truthy}"
        );
    }
}

#[test]
fn missing_false_branch_is_null() {
    assert_eq!(run("if(false, 1)"), Value::Null);
    assert_eq!(run("if(true, 1)"), Value::Number(1.0));
}
