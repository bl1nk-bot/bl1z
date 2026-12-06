//! ประเมิน expression ของ Obsidian Bases ต่อหนึ่งแถว ด้วย `bl1z`
//!
//! - property ที่ไม่มี = `null` (เงื่อนไขเทียบได้ false ไม่ error)
//! - property ที่ชื่อมีจุด (`file.ext`, `note.age`, `formula.x`) ถูกแทนด้วย
//!   alias ที่เป็น identifier ก่อนส่งให้ lexer
//! - `note.` prefix ถูกถอดออก (Obsidian shorthand)

use crate::dataset::Row;
use bl1z::lexer::TokenKind;
use bl1z::{builtins, evaluate, parse, tokenize, Context, FormulaError, FunctionRegistry, Value};
use std::collections::BTreeMap;

#[derive(Debug, thiserror::Error)]
pub enum ExprError {
    #[error("formula error: {0}")]
    Formula(#[from] FormulaError),
    #[error("expression ไม่ใช่ค่าที่ตีความเป็น boolean ได้")]
    NotBoolean,
}

/// ประเมิน expression ต่อแถว: คืน true/false ตามผลของ expression
pub fn eval_bool(expression: &str, row: &Row) -> Result<bool, ExprError> {
    let (expression, aliases) = alias_properties(expression, row);

    let mut context = Context::new();
    for (alias, value) in aliases {
        context.set(&alias, typed(value));
    }

    let mut registry = FunctionRegistry::new();
    builtins::register_all(&mut registry);

    let tokens = tokenize(&expression)?;
    // property ที่ไม่รู้จัก = null (ไม่ให้ lexer/eval โยน VariableNotFound)
    for token in &tokens {
        if matches!(token.kind, TokenKind::Identifier) && context.get(&token.lexeme).is_none() {
            context.set(&token.lexeme, Value::Null);
        }
    }
    let ast = parse(&tokens)?;
    truthy(evaluate(&ast, &context, &registry)?)
}

/// แทนชื่อ property ที่ไม่ใช่ identifier ด้วย alias แล้วคืน map alias -> ค่า
fn alias_properties(expression: &str, row: &Row) -> (String, BTreeMap<String, String>) {
    let mut out = expression.replace("note.", "");
    let mut aliases = BTreeMap::new();

    // ชื่อยาวก่อน เพื่อไม่ให้ `file.ext` ถูกแทนทับด้วย `file`
    let mut keys: Vec<&String> = row.cells.keys().collect();
    keys.sort_by_key(|key| std::cmp::Reverse(key.len()));

    for (index, key) in keys.into_iter().enumerate() {
        if is_identifier(key) {
            continue;
        }
        let alias = format!("p{index}");
        if out.contains(key.as_str()) {
            out = out.replace(key.as_str(), &alias);
            aliases.insert(alias, row.cells.get(key).cloned().unwrap_or_default());
        }
    }

    for key in row.cells.keys() {
        if is_identifier(key) {
            aliases.insert(key.clone(), row.cells.get(key).cloned().unwrap_or_default());
        }
    }

    (out, aliases)
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_alphanumeric() || ch == '_')
}

fn typed(raw: String) -> Value {
    if let Ok(number) = raw.parse::<f64>() {
        return Value::Number(number);
    }
    match raw.as_str() {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        "" => Value::Null,
        _ => Value::String(raw),
    }
}

fn truthy(value: Value) -> Result<bool, ExprError> {
    match value {
        Value::Bool(value) => Ok(value),
        Value::Null => Ok(false),
        Value::Number(number) => Ok(number != 0.0),
        Value::String(value) => Ok(!value.is_empty()),
        _ => Err(ExprError::NotBoolean),
    }
}
