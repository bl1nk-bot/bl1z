use std::collections::BTreeMap;
use std::fmt;

use chrono::NaiveDateTime;

use crate::collections;
use crate::datetime::{self, Duration};
use crate::number;
use crate::text;
use crate::vault;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    #[error("unknown method `{method}` on {ty}")]
    UnknownMethod { ty: &'static str, method: String },
    #[error("unknown field `{field}` on {ty}")]
    UnknownField { ty: &'static str, field: String },
    #[error("type mismatch: expected {expected}, got {got}")]
    Type {
        expected: &'static str,
        got: &'static str,
    },
    #[error("invalid value: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub path: String,
    pub display: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct File {
    pub path: String,
    pub ctime: Option<NaiveDateTime>,
    pub mtime: Option<NaiveDateTime>,
    pub tags: Vec<String>,
    /// Paths of files this file links to.
    pub links: Vec<String>,
    pub properties: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    List(Vec<Value>),
    Object(BTreeMap<String, Value>),
    Date(NaiveDateTime),
    Duration(Duration),
    Link(Link),
    File(File),
    Image(String),
    Icon(String),
    Html(String),
    Regex(String),
}

impl Value {
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::List(_) => "list",
            Value::Object(_) => "object",
            Value::Date(_) => "date",
            Value::Duration(_) => "duration",
            Value::Link(_) => "link",
            Value::File(_) => "file",
            Value::Image(_) => "image",
            Value::Icon(_) => "icon",
            Value::Html(_) => "html",
            Value::Regex(_) => "regexp",
        }
    }

    /// `any.isTruthy()`
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => *n != 0.0 && !n.is_nan(),
            Value::String(s) | Value::Html(s) => !s.is_empty(),
            Value::List(l) => !l.is_empty(),
            Value::Object(o) => !o.is_empty(),
            _ => true,
        }
    }

    /// `any.isType(type)`
    pub fn is_type(&self, name: &str) -> bool {
        self.type_name() == name
    }

    /// `isEmpty()` for types that support it.
    pub fn is_empty(&self) -> bool {
        match self {
            Value::Null => true,
            Value::String(s) => s.is_empty(),
            Value::List(l) => l.is_empty(),
            Value::Object(o) => o.is_empty(),
            _ => false,
        }
    }

    /// Field access, e.g. `date.year`, `duration.days`, `file.name`, `list.length`.
    pub fn field(&self, name: &str) -> Result<Value> {
        match self {
            Value::Date(d) => datetime::date_field(d, name),
            Value::Duration(d) => datetime::duration_field(d, name),
            Value::String(s) if name == "length" => Ok(Value::Number(s.chars().count() as f64)),
            Value::List(l) if name == "length" => Ok(Value::Number(l.len() as f64)),
            Value::Object(o) => Ok(o.get(name).cloned().unwrap_or(Value::Null)),
            Value::File(f) => vault::file_field(f, name),
            _ => Err(Error::UnknownField {
                ty: self.type_name(),
                field: name.to_string(),
            }),
        }
    }

    /// Dynamic method dispatch, e.g. `value.call("contains", &[Value::String("x".into())])`.
    pub fn call(&self, method: &str, args: &[Value]) -> Result<Value> {
        // Methods shared by every type.
        match (method, args) {
            ("isTruthy", []) => return Ok(Value::Bool(self.is_truthy())),
            ("isType", [t]) => return Ok(Value::Bool(self.is_type(t.as_str()?))),
            ("toString", []) => return Ok(Value::String(self.to_string())),
            _ => {}
        }

        match self {
            Value::Date(d) => datetime::date_method(d, method, args),
            Value::String(s) => text::string_method(s, method, args),
            Value::Regex(p) => text::regex_method(p, method, args),
            Value::Number(n) => number::number_method(*n, method, args),
            Value::List(l) => collections::list_method(l, method, args),
            Value::Object(o) => collections::object_method(o, method, args),
            Value::File(f) => vault::file_method(f, method, args),
            Value::Link(l) => vault::link_method(l, method, args),
            other => Err(Error::UnknownMethod {
                ty: other.type_name(),
                method: method.to_string(),
            }),
        }
    }

    /// Operator `+`: number, string concat, date + duration, duration + duration.
    pub fn add(&self, rhs: &Value) -> Result<Value> {
        Ok(match (self, rhs) {
            (Value::Number(a), Value::Number(b)) => Value::Number(a + b),
            (Value::String(a), b) => Value::String(format!("{a}{b}")),
            (Value::Date(d), Value::Duration(dur)) => Value::Date(datetime::shift(*d, *dur, 1)?),
            (Value::Date(d), Value::String(s)) => {
                Value::Date(datetime::shift(*d, datetime::parse_duration(s)?, 1)?)
            }
            (Value::Duration(a), Value::Duration(b)) => {
                Value::Duration(datetime::add_durations(*a, *b)?)
            }
            _ => {
                return Err(Error::Invalid(format!(
                    "cannot add {} and {}",
                    self.type_name(),
                    rhs.type_name()
                )))
            }
        })
    }

    /// Operator `-`: number, date - date (Duration), date - duration, duration - duration.
    pub fn sub(&self, rhs: &Value) -> Result<Value> {
        Ok(match (self, rhs) {
            (Value::Number(a), Value::Number(b)) => Value::Number(a - b),
            (Value::Date(a), Value::Date(b)) => Value::Duration(Duration::from_span(*a - *b)),
            (Value::Date(d), Value::Duration(dur)) => Value::Date(datetime::shift(*d, *dur, -1)?),
            (Value::Date(d), Value::String(s)) => {
                Value::Date(datetime::shift(*d, datetime::parse_duration(s)?, -1)?)
            }
            (Value::Duration(a), Value::Duration(b)) => {
                Value::Duration(datetime::add_durations(*a, datetime::scale(*b, -1.0)?)?)
            }
            _ => {
                return Err(Error::Invalid(format!(
                    "cannot subtract {} from {}",
                    rhs.type_name(),
                    self.type_name()
                )))
            }
        })
    }

    /// Operator `*`: duration * number.
    pub fn mul(&self, rhs: &Value) -> Result<Value> {
        match (self, rhs) {
            (Value::Duration(d), Value::Number(n)) | (Value::Number(n), Value::Duration(d)) => {
                Ok(Value::Duration(datetime::scale(*d, *n)?))
            }
            (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a * b)),
            _ => Err(Error::Invalid(format!(
                "cannot multiply {} by {}",
                self.type_name(),
                rhs.type_name()
            ))),
        }
    }

    pub(crate) fn as_str(&self) -> Result<&str> {
        match self {
            Value::String(s) => Ok(s.as_str()),
            other => Err(Error::Type {
                expected: "string",
                got: other.type_name(),
            }),
        }
    }

    pub(crate) fn as_num(&self) -> Result<f64> {
        match self {
            Value::Number(n) => Ok(*n),
            other => Err(Error::Type {
                expected: "number",
                got: other.type_name(),
            }),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Null => f.write_str("null"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Number(n) => write!(f, "{n}"),
            Value::String(s)
            | Value::Html(s)
            | Value::Image(s)
            | Value::Icon(s)
            | Value::Regex(s) => f.write_str(s),
            Value::List(items) => {
                let parts: Vec<String> = items.iter().map(|v| v.to_string()).collect();
                write!(f, "[{}]", parts.join(", "))
            }
            Value::Object(map) => {
                let parts: Vec<String> = map.iter().map(|(k, v)| format!("{k}: {v}")).collect();
                write!(f, "{{{}}}", parts.join(", "))
            }
            Value::Date(d) => write!(f, "{}", d.format("%Y-%m-%d %H:%M:%S")),
            Value::Duration(d) => write!(f, "{d}"),
            Value::Link(l) => match &l.display {
                Some(d) => f.write_str(d),
                None => write!(f, "[[{}]]", l.path),
            },
            Value::File(file) => f.write_str(&file.path),
        }
    }
}
