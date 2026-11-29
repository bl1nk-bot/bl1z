use regex::Regex;

use crate::value::{Error, Result, Value};

pub fn string_method(s: &str, method: &str, args: &[Value]) -> Result<Value> {
    let value = match (method, args) {
        ("contains", [v]) => Value::Bool(s.contains(v.as_str()?)),
        ("containsAll", _) => Value::Bool(strings(args)?.iter().all(|n| s.contains(*n))),
        ("containsAny", _) => Value::Bool(strings(args)?.iter().any(|n| s.contains(*n))),
        ("startsWith", [v]) => Value::Bool(s.starts_with(v.as_str()?)),
        ("endsWith", [v]) => Value::Bool(s.ends_with(v.as_str()?)),
        ("isEmpty", []) => Value::Bool(s.is_empty()),
        ("lower", []) => Value::String(s.to_lowercase()),
        ("title", []) => Value::String(title_case(s)),
        ("trim", []) => Value::String(s.trim().to_string()),
        // Replaces every occurrence of the pattern.
        ("replace", [from, to]) => Value::String(s.replace(from.as_str()?, to.as_str()?)),
        ("repeat", [n]) => Value::String(s.repeat(n.as_num()?.max(0.0) as usize)),
        ("reverse", []) => Value::String(s.chars().rev().collect()),
        ("slice", [start]) => slice_str(s, start.as_num()?, None),
        ("slice", [start, end]) => slice_str(s, start.as_num()?, Some(end.as_num()?)),
        ("split", [sep]) => split_list(s, sep.as_str()?, None),
        ("split", [sep, n]) => split_list(s, sep.as_str()?, Some(n.as_num()?.max(0.0) as usize)),
        _ => {
            return Err(Error::UnknownMethod {
                ty: "string",
                method: method.to_string(),
            })
        }
    };
    Ok(value)
}

pub fn regex_method(pattern: &str, method: &str, args: &[Value]) -> Result<Value> {
    match (method, args) {
        ("matches", [v]) => {
            let re = Regex::new(pattern).map_err(|e| Error::Invalid(e.to_string()))?;
            Ok(Value::Bool(re.is_match(v.as_str()?)))
        }
        _ => Err(Error::UnknownMethod {
            ty: "regexp",
            method: method.to_string(),
        }),
    }
}

/// Converts a JS-style `(start, end)` pair (negative indices count from the end)
/// into a clamped `(start, end)` range over `len` items.
pub(crate) fn slice_range(len: usize, start: f64, end: Option<f64>) -> (usize, usize) {
    let norm = |i: f64| -> usize {
        let (len_i, i) = (len as i64, i as i64);
        let idx = if i < 0 {
            (len_i + i).max(0)
        } else {
            i.min(len_i)
        };
        idx as usize
    };
    let s = norm(start);
    let e = end.map(norm).unwrap_or(len);
    (s, e.max(s))
}

fn strings(args: &[Value]) -> Result<Vec<&str>> {
    args.iter().map(Value::as_str).collect()
}

fn slice_str(s: &str, start: f64, end: Option<f64>) -> Value {
    let chars: Vec<char> = s.chars().collect();
    let (a, b) = slice_range(chars.len(), start, end);
    Value::String(chars[a..b].iter().collect())
}

fn split_list(s: &str, sep: &str, n: Option<usize>) -> Value {
    let parts: Vec<Value> = match n {
        Some(n) => s
            .splitn(n, sep)
            .map(|p| Value::String(p.to_string()))
            .collect(),
        None => s.split(sep).map(|p| Value::String(p.to_string())).collect(),
    };
    Value::List(parts)
}

fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => {
                    first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase()
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
