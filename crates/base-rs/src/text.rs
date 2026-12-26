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
        ("repeat", [n]) => {
            let count = checked_count(n.as_num()?)?;
            match s.len().checked_mul(count) {
                Some(total) if total <= isize::MAX as usize => Value::String(s.repeat(count)),
                _ => return Err(Error::Invalid("repeated string is too large".into())),
            }
        }
        ("reverse", []) => Value::String(s.chars().rev().collect()),
        ("slice", [start]) => slice_str(s, start.as_num()?, None),
        ("slice", [start, end]) => slice_str(s, start.as_num()?, Some(end.as_num()?)),
        ("split", [sep]) => split_list(s, sep, None)?,
        ("split", [sep, n]) => split_list(s, sep, Some(checked_count(n.as_num()?)?))?,
        _ => {
            return Err(Error::UnknownMethod {
                ty: "string",
                method: method.to_string(),
            });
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

fn split_list(s: &str, sep: &Value, limit: Option<usize>) -> Result<Value> {
    let parts: Vec<&str> = match sep {
        Value::String(sep) if sep.is_empty() => {
            return Err(Error::Invalid("empty separator".into()));
        }
        Value::String(sep) => split_parts(s, sep, limit),
        Value::Regex(pattern) => {
            let re = Regex::new(pattern).map_err(|e| Error::Invalid(e.to_string()))?;
            match limit {
                Some(n) => re.split(s).take(n).collect(),
                None => re.split(s).collect(),
            }
        }
        other => {
            return Err(Error::Type {
                expected: "string or regexp",
                got: other.type_name(),
            });
        }
    };
    Ok(Value::List(
        parts
            .into_iter()
            .map(|p| Value::String(p.to_string()))
            .collect(),
    ))
}

fn title_case(s: &str) -> String {
    s.split_whitespace()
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

fn split_parts<'a>(s: &'a str, sep: &str, limit: Option<usize>) -> Vec<&'a str> {
    match limit {
        Some(n) => s.split(sep).take(n).collect(),
        None => s.split(sep).collect(),
    }
}

fn checked_count(n: f64) -> Result<usize> {
    if !n.is_finite() || n < 0.0 || n.fract() != 0.0 || n > usize::MAX as f64 {
        return Err(Error::Invalid(
            "count must be a finite non-negative integer".into(),
        ));
    }
    Ok(n as usize)
}
