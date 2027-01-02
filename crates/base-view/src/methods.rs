//! เมธอดของ Obsidian Bases ที่ bl1z ไม่มีเอง ใช้ตรรกะจาก `base-rs`
//!
//! ตัวประเมินสูตรยังเป็น bl1z ตัวเดียว ที่นี่แค่แปลงค่าเข้า `base-rs` แล้วแปลงผลกลับ
//! `a.f(x)` ถูก parser เขียนเป็น `f(a, x)` จึงลงทะเบียนเป็นฟังก์ชันที่ตัวแรกคือผู้รับ

use base_rs::Value as Base;
use bl1z::error::ErrorKind;
use bl1z::functions::BuiltinFunction;
use bl1z::{FormulaError, FunctionRegistry, Value};
use chrono::{DateTime, NaiveDateTime};

const VARIADIC: usize = 999;

fn failure(message: impl std::fmt::Display) -> FormulaError {
    FormulaError::new(ErrorKind::FunctionError, "E501", &message.to_string(), None)
}

fn naive(timestamp: jiff::Timestamp) -> Result<NaiveDateTime, FormulaError> {
    DateTime::from_timestamp_millis(timestamp.as_millisecond())
        .map(|at| at.naive_utc())
        .ok_or_else(|| failure("วันที่อยู่นอกช่วง"))
}

fn into_base(value: &Value) -> Result<Base, FormulaError> {
    Ok(match value {
        Value::Null => Base::Null,
        Value::Bool(b) => Base::Bool(*b),
        Value::Number(n) => Base::Number(*n),
        Value::String(s) => Base::String(s.clone()),
        Value::Array(items) => Base::List(items.iter().map(into_base).collect::<Result<_, _>>()?),
        Value::Map(map) => Base::Object(
            map.iter()
                .map(|(key, value)| Ok((key.clone(), into_base(value)?)))
                .collect::<Result<_, FormulaError>>()?,
        ),
        Value::DateTime(at) => Base::Date(naive(*at)?),
        other => return Err(failure(format!("ใช้กับ {} ไม่ได้", other.type_name()))),
    })
}

fn from_base(value: Base) -> Result<Value, FormulaError> {
    Ok(match value {
        Base::Null => Value::Null,
        Base::Bool(b) => Value::Bool(b),
        Base::Number(n) => Value::Number(n),
        Base::String(s) | Base::Html(s) | Base::Image(s) | Base::Icon(s) => Value::String(s),
        Base::List(items) => {
            Value::Array(items.into_iter().map(from_base).collect::<Result<_, _>>()?)
        }
        Base::Date(at) => Value::DateTime(
            jiff::Timestamp::from_millisecond(at.and_utc().timestamp_millis()).map_err(failure)?,
        ),
        other => Value::String(other.to_string()),
    })
}

/// ผู้รับของเมธอดวันที่: วันที่ หรือข้อความที่อ่านเป็นวันที่ได้ (`file.mtime` เป็นข้อความ)
fn date_receiver(value: &Value) -> Result<Base, FormulaError> {
    match value {
        Value::String(text) => {
            let at = bl1z::builtins::date::parse_timestamp(text)?;
            Ok(Base::Date(naive(at)?))
        }
        other => into_base(other),
    }
}

/// รายการแท็ก (`#a`, `#b`) เทียบโดยไม่สน `#` ทั้งสองฝั่ง แบบ Obsidian
fn without_hash(args: &[Value]) -> Vec<Value> {
    fn tag(value: &Value) -> Option<&str> {
        match value {
            Value::String(text) => text.strip_prefix('#'),
            _ => None,
        }
    }
    let is_tag_list = matches!(
        args.first(),
        Some(Value::Array(items)) if !items.is_empty() && items.iter().all(|i| tag(i).is_some())
    );
    if !is_tag_list {
        return args.to_vec();
    }
    let bare = |value: &Value| match tag(value) {
        Some(text) => Value::String(text.to_owned()),
        None => value.clone(),
    };
    args.iter()
        .map(|value| match value {
            Value::Array(items) => Value::Array(items.iter().map(bare).collect()),
            other => bare(other),
        })
        .collect()
}

fn call(method: &str, args: &[Value]) -> Result<Value, FormulaError> {
    let Some((receiver, rest)) = args.split_first() else {
        return Err(failure(format!("{method} ต้องมีค่าให้ทำงานด้วย")));
    };
    let receiver = match method {
        "format" | "time" | "relative" => date_receiver(receiver)?,
        _ => into_base(receiver)?,
    };
    let rest: Vec<Base> = rest.iter().map(into_base).collect::<Result<_, _>>()?;
    from_base(receiver.call(method, &rest).map_err(failure)?)
}

macro_rules! methods {
    ($registry:ident: $($name:literal),*) => {$(
        // ชื่อที่ bl1z มีอยู่แล้วคงพฤติกรรมของ bl1z
        if $registry.find($name).is_none() {
            $registry.register(BuiltinFunction {
                name: $name.to_owned(),
                arity: VARIADIC,
                call: |args, _| call($name, args),
            });
        }
    )*};
}

/// ข้อความของฟังก์ชันที่คืนเป็นข้อความล้วน (`link`, `image`, `icon`, `html`)
fn first_text(args: &[Value]) -> Result<Value, FormulaError> {
    match args.last() {
        Some(value) => Ok(Value::String(crate::formula::value_to_cell(value))),
        None => Err(failure("ต้องมีอย่างน้อยหนึ่งค่า")),
    }
}

fn extreme(args: &[Value], pick: fn(f64, f64) -> f64) -> Result<Value, FormulaError> {
    // รับได้ทั้ง `min(1, 2)` แบบ Bases และ `min(list)` แบบ bl1z เดิม
    let items: &[Value] = match args {
        [Value::Array(items)] => items,
        _ => args,
    };
    items
        .iter()
        // ค่าว่างถูกข้ามเหมือน `max` เดิมของ bl1z
        .filter(|value| !matches!(value, Value::Null))
        .map(|value| match value {
            Value::Number(n) => Ok(*n),
            other => Err(failure(format!("ต้องเป็นตัวเลข แต่ได้ {}", other.type_name()))),
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .reduce(pick)
        .map(Value::Number)
        .ok_or_else(|| failure("ไม่มีตัวเลขให้เทียบ"))
}

pub(crate) fn register(registry: &mut FunctionRegistry) {
    methods!(registry: "format", "time", "relative", "toFixed", "title", "repeat", "slice",
        "reverse", "startsWith", "endsWith", "isEmpty", "flat",
        "unique", "isTruthy", "isType");
    for name in ["link", "image", "icon", "html"] {
        registry.register(BuiltinFunction {
            name: name.to_owned(),
            arity: VARIADIC,
            call: |args, _| first_text(args),
        });
    }
    registry.register(BuiltinFunction {
        name: "contains".to_owned(),
        arity: 2,
        call: |args, registry| {
            (bl1z::builtins::string::contains().call)(&without_hash(args), registry)
        },
    });
    for (name, run) in [
        (
            "containsAll",
            (|args, _| call("containsAll", &without_hash(args)))
                as fn(&[Value], &FunctionRegistry) -> Result<Value, FormulaError>,
        ),
        ("containsAny", |args, _| {
            call("containsAny", &without_hash(args))
        }),
    ] {
        registry.register(BuiltinFunction {
            name: name.to_owned(),
            arity: VARIADIC,
            call: run,
        });
    }
    // Bases ต่อรายการที่ไม่ใช่ข้อความได้ (`[1,2].join(",")`)
    registry.register(BuiltinFunction {
        name: "join".to_owned(),
        arity: 2,
        call: |args, _| call("join", args),
    });
    registry.register(BuiltinFunction {
        name: "min".to_owned(),
        arity: VARIADIC,
        call: |args, _| extreme(args, f64::min),
    });
    registry.register(BuiltinFunction {
        name: "max".to_owned(),
        arity: VARIADIC,
        call: |args, _| extreme(args, f64::max),
    });
    // `file.hasProperty("x")` และ `file.asLink()` อ่านจาก map ของ `file`
    registry.register(BuiltinFunction {
        name: "hasProperty".to_owned(),
        arity: 2,
        call: |args, _| match (&args[0], &args[1]) {
            (Value::Map(file), Value::String(wanted)) => Ok(Value::Bool(matches!(
                file.get("properties"),
                Some(Value::Map(properties)) if properties.contains_key(wanted)
            ))),
            _ => Err(failure("hasProperty ใช้กับ file และชื่อ property")),
        },
    });
    registry.register(BuiltinFunction {
        name: "asLink".to_owned(),
        arity: VARIADIC,
        call: |args, _| match args {
            [Value::Map(file)] => first_text(&[file.get("path").cloned().unwrap_or(Value::Null)]),
            [Value::Map(_), display] => first_text(std::slice::from_ref(display)),
            _ => Err(failure("asLink ใช้กับ file")),
        },
    });
}
