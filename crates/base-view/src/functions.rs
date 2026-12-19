//! ฟังก์ชันแบบ Obsidian Bases ที่ลงทะเบียนเข้า `FunctionRegistry` ของ bl1z
//!
//! base คุมตาราง ไม่คุมสูตร: ตัวประเมินสูตรเป็นของ `bl1z` ที่เดียว ที่นี่มีแค่ชื่อฟังก์ชันที่ Bases กำหนด

use bl1z::error::ErrorKind;
use bl1z::functions::BuiltinFunction;
use bl1z::value::Duration;
use bl1z::{FormulaError, FunctionRegistry, Value};

fn error(kind: ErrorKind, message: String) -> FormulaError {
    FormulaError::new(kind, "E501", &message, None)
}

/// Bases ใช้ `M` ใหญ่แทนเดือน (`m` เล็กคือนาที) แต่ jiff อ่านเดือนจาก `mo` เท่านั้น
fn month_unit(text: &str) -> String {
    let text = text.trim();
    // รูปแบบ ISO (P1M, PT1M) มีความหมายของ M ตามตำแหน่งอยู่แล้ว ส่งให้ jiff ตรง ๆ
    if text.trim_start_matches(['+', '-']).starts_with(['P', 'p']) {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        let standalone = !chars.get(i + 1).is_some_and(|n| n.is_alphabetic());
        if *c == 'M' && standalone {
            out.push_str("mo");
        } else {
            out.push(*c);
        }
    }
    out
}

/// ลงทะเบียนฟังก์ชันของ Bases เข้า `registry`
pub fn register(registry: &mut FunctionRegistry) {
    registry.register(BuiltinFunction {
        name: "today".to_string(),
        arity: 0,
        call: |_, _| {
            let start = jiff::ZonedDateTime::now()
                .start_of_day()
                .map_err(|e| error(ErrorKind::FunctionError, e.to_string()))?;
            Ok(Value::DateTime(start.timestamp()))
        },
    });
    registry.register(BuiltinFunction {
        name: "duration".to_string(),
        arity: 1,
        call: |args, _| match &args[0] {
            Value::String(text) => month_unit(text)
                .parse::<jiff::Span>()
                .map(|span| Value::Duration(Duration(span)))
                .map_err(|_| {
                    error(
                        ErrorKind::FunctionError,
                        format!("duration อ่านไม่ออก: `{text}`"),
                    )
                }),
            other => Err(error(
                ErrorKind::TypeError,
                format!("duration ต้องการ String แต่ได้ {}", other.type_name()),
            )),
        },
    });
    registry.register(BuiltinFunction {
        name: "list".to_string(),
        arity: 1,
        call: |args, _| {
            Ok(match &args[0] {
                list @ Value::Array(_) => list.clone(),
                other => Value::Array(vec![other.clone()]),
            })
        },
    });
    registry.register(BuiltinFunction {
        name: "number".to_string(),
        arity: 1,
        call: |args, _| match &args[0] {
            Value::Number(n) => Ok(Value::Number(*n)),
            Value::Bool(b) => Ok(Value::Number(f64::from(u8::from(*b)))),
            Value::String(text) => text.trim().parse::<f64>().map(Value::Number).map_err(|_| {
                error(
                    ErrorKind::FunctionError,
                    format!("number แปลง `{text}` ไม่ได้"),
                )
            }),
            Value::DateTime(ts) => Ok(Value::Number(ts.as_millisecond() as f64)),
            other => Err(error(
                ErrorKind::TypeError,
                format!("number แปลง {} ไม่ได้", other.type_name()),
            )),
        },
    });
}

#[cfg(test)]
mod tests {
    use super::register;
    use bl1z::error::ErrorKind;
    use bl1z::value::Duration;
    use bl1z::{evaluate, parse, tokenize, Context, FormulaError, FunctionRegistry, Value};

    fn eval(source: &str) -> Result<Value, FormulaError> {
        let mut registry = FunctionRegistry::new();
        register(&mut registry);
        let ast = parse(&tokenize(source)?)?;
        evaluate(&ast, &Context::new(), &registry)
    }

    #[test]
    fn today_is_start_of_current_day() {
        let expected = jiff::ZonedDateTime::now()
            .start_of_day()
            .unwrap()
            .timestamp();
        assert_eq!(eval("today()"), Ok(Value::DateTime(expected)));
    }

    #[test]
    fn duration_parses_text_and_rejects_garbage() {
        let one_day = Duration(jiff::Span::new().days(1));
        assert_eq!(eval(r#"duration("1d")"#), Ok(Value::Duration(one_day)));
        assert!(eval(r#"duration("abc")"#).is_err());
    }

    #[test]
    fn duration_capital_m_is_month_and_lowercase_m_is_minute() {
        let month = Duration(jiff::Span::new().months(1));
        let minute = Duration(jiff::Span::new().minutes(1));
        assert_eq!(eval(r#"duration("1M")"#), Ok(Value::Duration(month)));
        assert_eq!(eval(r#"duration("1m")"#), Ok(Value::Duration(minute)));
    }

    #[test]
    fn duration_keeps_iso_meaning_of_m_and_ignores_surrounding_spaces() {
        let minute = Duration(jiff::Span::new().minutes(1));
        let month = Duration(jiff::Span::new().months(1));
        let day = Duration(jiff::Span::new().days(1));
        assert_eq!(eval(r#"duration("PT1M")"#), Ok(Value::Duration(minute)));
        assert_eq!(eval(r#"duration("P1M")"#), Ok(Value::Duration(month)));
        assert_eq!(eval(r#"duration("  1d ")"#), Ok(Value::Duration(day)));
    }

    #[test]
    fn wrong_argument_type_is_type_error_but_unreadable_text_is_function_error() {
        assert_eq!(eval("duration(1)").unwrap_err().kind, ErrorKind::TypeError);
        assert_eq!(
            eval("number(list(1))").unwrap_err().kind,
            ErrorKind::TypeError
        );
        assert_eq!(
            eval(r#"duration("abc")"#).unwrap_err().kind,
            ErrorKind::FunctionError
        );
    }

    #[test]
    fn list_wraps_single_value_but_not_a_list() {
        let one = Value::Array(vec![Value::Number(1.0)]);
        assert_eq!(eval("list(1)"), Ok(one.clone()));
        assert_eq!(eval("list(list(1))"), Ok(one));
    }

    #[test]
    fn number_converts_text_and_bool_and_rejects_garbage() {
        assert_eq!(eval(r#"number("3.5")"#), Ok(Value::Number(3.5)));
        assert_eq!(eval("number(true)"), Ok(Value::Number(1.0)));
        assert!(eval(r#"number("abc")"#).is_err());
    }
}
