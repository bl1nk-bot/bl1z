use bl1z_base::formula::{Context, FunctionRegistry, Value, builtins, evaluate, parse, tokenize};

#[test]
fn bl1z_base_formula_facade_uses_bl1z_engine() {
    let mut registry = FunctionRegistry::new();
    builtins::register_all(&mut registry);

    let tokens = tokenize("if(score >= 80, upper(name), \"fail\")").unwrap();
    let ast = parse(&tokens).unwrap();
    let mut context = Context::new();
    context.set("score", Value::Number(95.0));
    context.set("name", Value::String("ผ่าน abc".into()));

    let result = evaluate(&ast, &context, &registry).unwrap();
    assert_eq!(result, Value::String("ผ่าน ABC".into()));
}
