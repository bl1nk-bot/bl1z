use chrono::Local;

use crate::datetime::{parse_date, parse_duration, start_of_day};
use crate::value::{Error, File, Link, Result, Value};

/// `now()`
pub fn now() -> Value {
    Value::Date(Local::now().naive_local())
}

/// `today()`: current date with time set to 00:00:00.
pub fn today() -> Result<Value> {
    Ok(Value::Date(start_of_day(&Local::now().naive_local())?))
}

/// `date(string)`
pub fn date(s: &str) -> Result<Value> {
    parse_date(s).map(Value::Date)
}

/// `duration(string)`
pub fn duration(s: &str) -> Result<Value> {
    parse_duration(s).map(Value::Duration)
}

/// `if(condition, trueResult, falseResult?)`. Arguments are already evaluated.
pub fn if_(condition: &Value, when_true: Value, when_false: Option<Value>) -> Value {
    if condition.is_truthy() {
        when_true
    } else {
        when_false.unwrap_or(Value::Null)
    }
}

/// `min(n1, n2, ...)`
pub fn min(values: &[Value]) -> Result<Value> {
    fold_numbers(values, f64::min)
}

/// `max(n1, n2, ...)`
pub fn max(values: &[Value]) -> Result<Value> {
    fold_numbers(values, f64::max)
}

fn fold_numbers(values: &[Value], f: fn(f64, f64) -> f64) -> Result<Value> {
    let first = values
        .first()
        .ok_or_else(|| Error::Invalid("expected at least one number".into()))?
        .as_num()?;
    values[1..]
        .iter()
        .try_fold(first, |acc: f64, v: &Value| -> Result<f64> {
            Ok(f(acc, v.as_num()?))
        })
        .map(Value::Number)
}

/// `number(any)`
pub fn number(v: &Value) -> Result<Value> {
    let n = match v {
        Value::Number(n) => *n,
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::String(s) => s
            .trim()
            .parse::<f64>()
            .map_err(|_| Error::Invalid(format!("cannot convert `{s}` to number")))?,
        Value::Date(d) => d.and_utc().timestamp_millis() as f64,
        other => {
            return Err(Error::Type {
                expected: "value convertible to number",
                got: other.type_name(),
            });
        }
    };
    Ok(Value::Number(n))
}

/// `link(path, display?)`
pub fn link(path: &str, display: Option<&str>) -> Value {
    Value::Link(Link {
        path: path.to_string(),
        display: display.map(str::to_string),
    })
}

/// `list(element)`: wraps in a list unless already a list.
pub fn list(v: Value) -> Value {
    match v {
        l @ Value::List(_) => l,
        other => Value::List(vec![other]),
    }
}

/// `file(path)`. Metadata such as ctime/mtime and tags must be filled in by the caller.
pub fn file(path: &str) -> Value {
    Value::File(File {
        path: path.to_string(),
        ..File::default()
    })
}

/// `image(path)`
pub fn image(path: &str) -> Value {
    Value::Image(path.to_string())
}

/// `icon(name)`: Lucide icon name.
pub fn icon(name: &str) -> Value {
    Value::Icon(name.to_string())
}

/// `html(string)`
pub fn html(s: &str) -> Value {
    Value::Html(s.to_string())
}

/// `escapeHTML(string)`
pub fn escape_html(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&#39;".to_string(),
            c => c.to_string(),
        })
        .collect()
}
