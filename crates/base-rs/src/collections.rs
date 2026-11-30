use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::text::slice_range;
use crate::value::{Error, Result, Value};

pub fn list_method(items: &[Value], method: &str, args: &[Value]) -> Result<Value> {
    let value = match (method, args) {
        ("contains", [v]) => Value::Bool(items.contains(v)),
        ("containsAll", _) => Value::Bool(args.iter().all(|v| items.contains(v))),
        ("containsAny", _) => Value::Bool(args.iter().any(|v| items.contains(v))),
        ("flat", []) => Value::List(flatten(items)),
        ("join", [sep]) => {
            let parts: Vec<String> = items.iter().map(|v| v.to_string()).collect();
            Value::String(parts.join(sep.as_str()?))
        }
        ("reverse", []) => Value::List(items.iter().rev().cloned().collect()),
        ("slice", [start]) => Value::List(slice_items(items, start.as_num()?, None)),
        ("slice", [start, end]) => {
            Value::List(slice_items(items, start.as_num()?, Some(end.as_num()?)))
        }
        ("sort", []) => {
            let mut sorted = items.to_vec();
            sorted.sort_by(compare);
            Value::List(sorted)
        }
        ("unique", []) => {
            let mut out: Vec<Value> = Vec::new();
            for v in items {
                if !out.contains(v) {
                    out.push(v.clone());
                }
            }
            Value::List(out)
        }
        ("isEmpty", []) => Value::Bool(items.is_empty()),
        _ => {
            return Err(Error::UnknownMethod {
                ty: "list",
                method: method.to_string(),
            });
        }
    };
    Ok(value)
}

pub fn object_method(map: &BTreeMap<String, Value>, method: &str, args: &[Value]) -> Result<Value> {
    let value = match (method, args) {
        ("isEmpty", []) => Value::Bool(map.is_empty()),
        ("keys", []) => Value::List(map.keys().map(|k| Value::String(k.clone())).collect()),
        ("values", []) => Value::List(map.values().cloned().collect()),
        _ => {
            return Err(Error::UnknownMethod {
                ty: "object",
                method: method.to_string(),
            });
        }
    };
    Ok(value)
}

/// `list.filter(expression)`. The expression is supplied as a closure receiving
/// `(value, index)`, since this crate does not include an expression evaluator.
pub fn filter<F>(items: &[Value], mut pred: F) -> Result<Vec<Value>>
where
    F: FnMut(&Value, usize) -> Result<bool>,
{
    let mut out = Vec::new();
    for (i, v) in items.iter().enumerate() {
        if pred(v, i)? {
            out.push(v.clone());
        }
    }
    Ok(out)
}

/// `list.map(expression)` receiving `(value, index)`.
pub fn map<F>(items: &[Value], mut f: F) -> Result<Vec<Value>>
where
    F: FnMut(&Value, usize) -> Result<Value>,
{
    items.iter().enumerate().map(|(i, v)| f(v, i)).collect()
}

/// `list.reduce(expression, initial)` receiving `(acc, value, index)`.
pub fn reduce<F>(items: &[Value], initial: Value, mut f: F) -> Result<Value>
where
    F: FnMut(Value, &Value, usize) -> Result<Value>,
{
    items
        .iter()
        .enumerate()
        .try_fold(initial, |acc, (i, v)| f(acc, v, i))
}

fn flatten(items: &[Value]) -> Vec<Value> {
    items
        .iter()
        .flat_map(|v| match v {
            Value::List(inner) => flatten(inner),
            other => vec![other.clone()],
        })
        .collect()
}

fn slice_items(items: &[Value], start: f64, end: Option<f64>) -> Vec<Value> {
    let (a, b) = slice_range(items.len(), start, end);
    items[a..b].to_vec()
}

fn compare(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.total_cmp(y),
        (Value::Date(x), Value::Date(y)) => x.cmp(y),
        _ => {
            let (ra, rb) = (type_rank(a), type_rank(b));
            if ra == rb {
                a.to_string().cmp(&b.to_string())
            } else {
                ra.cmp(&rb)
            }
        }
    }
}

/// Stable rank used to order values of different variants consistently.
fn type_rank(v: &Value) -> u8 {
    match v {
        Value::Null => 0,
        Value::Bool(_) => 1,
        Value::Number(_) => 2,
        Value::String(_) => 3,
        Value::Date(_) => 4,
        Value::Duration(_) => 5,
        _ => 6,
    }
}
