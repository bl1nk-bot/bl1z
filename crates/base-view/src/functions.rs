//! ฟังก์ชันแบบ Obsidian Bases ที่ลงทะเบียนเข้า `FunctionRegistry` ของ bl1z
//!
//! base คุมตาราง ไม่คุมสูตร: ตัวประเมินสูตรเป็นของ `bl1z` ที่เดียว ที่นี่มีแค่ชื่อฟังก์ชันที่ Bases กำหนด

use bl1z::error::ErrorKind;
use bl1z::functions::BuiltinFunction;
use bl1z::value::Duration;
use bl1z::{FormulaError, FunctionRegistry, Value};

fn error(kind: ErrorKind, message: String) -> FormulaError {
    // E4xx = ชนิดข้อมูล (filter ข้ามทั้ง E401 และ E501 ไปตัดสินตอนประเมินทีละแถว)
    let code = if kind == ErrorKind::TypeError {
        "E401"
    } else {
        "E501"
    };
    FormulaError::new(kind, code, &message, None)
}

/// อ่านช่วงเวลาแบบ Bases: ตัวเลขแต่ละตัวมีเครื่องหมายของตัวเอง `M` ใหญ่ = เดือน `m` เล็ก = นาที
/// รูปแบบ ISO (`P1M`, `PT1M`) ส่งให้ jiff ตรง ๆ เครื่องหมายปนกัน (`-1d 2h`) แทนด้วย Span เดียวไม่ได้ จึงคืน None
fn parse_duration(text: &str) -> Option<jiff::Span> {
    let text = text.trim();
    if text.trim_start_matches(['+', '-']).starts_with(['P', 'p']) {
        return text.parse().ok();
    }
    // [ปี, เดือน, สัปดาห์, วัน, ชั่วโมง, นาที, วินาที, มิลลิวินาที]
    let mut parts = [0i64; 8];
    let (mut sign, mut rest) = (0i64, text);
    while !rest.is_empty() {
        let (negative, body) = match rest.strip_prefix('-') {
            Some(body) => (true, body),
            None => (false, rest.strip_prefix('+').unwrap_or(rest)),
        };
        let digits = body
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(body.len());
        let n: i64 = body[..digits].parse().ok()?;
        let n = if negative { -n } else { n };
        let after = body[digits..].trim_start();
        let unit_end = after
            .find(|c: char| !c.is_alphabetic())
            .unwrap_or(after.len());
        let slot = match &after[..unit_end] {
            "y" | "yr" | "yrs" | "year" | "years" => 0,
            "M" | "mo" | "mos" | "month" | "months" => 1,
            "w" | "wk" | "wks" | "week" | "weeks" => 2,
            "d" | "day" | "days" => 3,
            "h" | "hr" | "hrs" | "hour" | "hours" => 4,
            "m" | "min" | "mins" | "minute" | "minutes" => 5,
            "s" | "sec" | "secs" | "second" | "seconds" => 6,
            "ms" | "millisecond" | "milliseconds" => 7,
            _ => return None,
        };
        if n != 0 {
            if sign != 0 && sign != n.signum() {
                return None;
            }
            sign = n.signum();
        }
        parts[slot] = parts[slot].checked_add(n)?;
        rest = after[unit_end..].trim_start();
    }
    if text.is_empty() {
        return None;
    }
    jiff::Span::new()
        .try_years(parts[0])
        .and_then(|s| s.try_months(parts[1]))
        .and_then(|s| s.try_weeks(parts[2]))
        .and_then(|s| s.try_days(parts[3]))
        .and_then(|s| s.try_hours(parts[4]))
        .and_then(|s| s.try_minutes(parts[5]))
        .and_then(|s| s.try_seconds(parts[6]))
        .and_then(|s| s.try_milliseconds(parts[7]))
        .ok()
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
            Value::String(text) => parse_duration(text)
                .map(|span| Value::Duration(Duration(span)))
                .ok_or_else(|| {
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
        let start_of_today = || {
            let now = jiff::ZonedDateTime::now();
            Value::DateTime(now.start_of_day().unwrap().timestamp())
        };
        // อ่านขอบเขตวันก่อนและหลังประเมิน เผื่อเที่ยงคืนคั่นกลาง
        let before = start_of_today();
        let got = eval("today()");
        let after = start_of_today();
        assert!(got == Ok(before) || got == Ok(after));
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
    fn type_errors_use_e401_and_unreadable_text_uses_e501() {
        assert_eq!(eval("duration(1)").unwrap_err().code, "E401");
        assert_eq!(eval(r#"duration("abc")"#).unwrap_err().code, "E501");
    }

    #[test]
    fn duration_signs_each_number_like_base_rs_and_rejects_mixed_signs() {
        let both = Duration(jiff::Span::new().days(-1).hours(-2));
        assert_eq!(eval(r#"duration("-1d -2h")"#), Ok(Value::Duration(both)));
        for text in ["-1d 2h", "1d -2h"] {
            let err = eval(&format!(r#"duration("{text}")"#)).unwrap_err();
            assert_eq!(err.kind, ErrorKind::FunctionError, "{text}");
        }
    }

    #[test]
    fn space_between_number_and_unit_is_allowed() {
        let want = |text: &str| eval(&format!(r#"duration("{text}")"#));
        assert_eq!(want("2 hours"), want("2h"));
        assert_eq!(want("1 M"), want("1M"));
        assert_eq!(want("3 days 2 hours"), want("3d 2h"));
        assert!(want("2 hours").is_ok());
    }

    #[test]
    fn short_spellings_from_the_old_friendly_parser_still_work() {
        let want = |text: &str| eval(&format!(r#"duration("{text}")"#));
        assert_eq!(want("1 mo"), want("1 month"));
        assert_eq!(want("2 min"), want("2 minutes"));
        assert_eq!(want("3 sec"), want("3 seconds"));
        assert_eq!(want("1 yr"), want("1 year"));
        assert_eq!(want("1 wk"), want("1 week"));
        assert_eq!(want("2 hr"), want("2 hours"));
        assert!(want("1 mo").is_ok());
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
