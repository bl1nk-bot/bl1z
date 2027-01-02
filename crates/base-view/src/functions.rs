//! ฟังก์ชันเฉพาะ Obsidian Bases ที่ลงทะเบียนเข้า registry ของ bl1z
//!
//! bl1z เป็นเจ้าของ runtime; ไฟล์นี้แค่เพิ่มฟังก์ชันที่ Bases กำหนด (`today`/`duration`/`list`/`number` และชุดที่ต้องรู้จัก `file`)
//! เรียกแบบ method ได้: `file.hasTag("x")` = `hasTag(file, "x")`

use bl1z::builtins::date::parse_timestamp;
use bl1z::error::ErrorKind;
use bl1z::functions::BuiltinFunction;
use bl1z::value::Duration;
use bl1z::{FormulaError, FunctionRegistry, Value};

/// arity ที่ bl1z ใช้หมายถึงรับกี่อาร์กิวเมนต์ก็ได้
const VARIADIC: usize = 999;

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

/// วันนี้ตามปฏิทินท้องถิ่นของ `tz` ที่เวลา 00:00 UTC
///
/// ฟังก์ชันวันที่ของ bl1z (`day`, `month`, `year`, `weekday`) อ่านค่าตาม UTC และ `date("2026-12-26")`
/// ก็คือเที่ยงคืน UTC ของวันนั้น จึงต้องคืนวันที่ท้องถิ่นในรูปเดียวกัน ไม่งั้นที่ UTC+7 ช่วงเช้า
/// `day(today())` จะได้วันก่อนหน้า
fn today_at(
    now: jiff::Timestamp,
    tz: &jiff::tz::TimeZone,
) -> Result<jiff::Timestamp, FormulaError> {
    now.to_zoned_datetime(tz.clone())
        .date()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .map(|z| z.timestamp())
        .map_err(|e| error(ErrorKind::FunctionError, e.to_string()))
}

/// เวลานาฬิกาของเครื่อง เก็บแบบเดียวกับ `today()` (ค่าวันที่ทุกตัวของ Bases คือเวลานาฬิกา)
fn wall_now(
    now: jiff::Timestamp,
    tz: &jiff::tz::TimeZone,
) -> Result<jiff::Timestamp, FormulaError> {
    now.to_zoned_datetime(tz.clone())
        .datetime()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .map(|zoned| zoned.timestamp())
        .map_err(|error| {
            FormulaError::new(ErrorKind::FunctionError, "E501", &error.to_string(), None)
        })
}

/// ลงทะเบียน `now`, `today`, `duration`, `list`, `number`, `hasTag`, `hasLink`, `inFolder` เข้า registry ให้ expression ของ Bases เรียกได้
/// (ใช้ภายใน crate ผ่าน [`crate::expr::registry`] เท่านั้น จึงไม่ใช่ API สาธารณะ)
///
/// # Arguments
///
/// * `registry` - registry ของ bl1z ที่จะเพิ่มฟังก์ชัน
///
/// # Returns
///
/// ไม่มี (เพิ่มเข้า `registry` โดยตรง)
pub(crate) fn register(registry: &mut FunctionRegistry) {
    // แทน date(y, m, d) ของ bl1z เพื่อรับ date("2026-08-15") แบบ Bases ด้วย
    registry.register(BuiltinFunction {
        name: "date".to_owned(),
        arity: VARIADIC,
        call: |args, registry| match args {
            [value @ Value::DateTime(_)] => Ok(value.clone()),
            [text] => {
                bl1z::builtins::date::parse_timestamp(text_arg("date", text)?).map(Value::DateTime)
            }
            [_, _, _] => (bl1z::builtins::date::date().call)(args, registry),
            _ => Err(FormulaError::new(
                ErrorKind::FunctionError,
                "E503",
                "date ต้องการ 1 หรือ 3 อาร์กิวเมนต์",
                None,
            )),
        },
    });
    registry.register(BuiltinFunction {
        name: "toString".to_owned(),
        arity: 1,
        call: |args, _| Ok(Value::String(crate::formula::value_to_cell(&args[0]))),
    });
    registry.register(BuiltinFunction {
        name: "now".to_string(),
        arity: 0,
        call: |_, _| {
            wall_now(jiff::Timestamp::now(), &jiff::tz::TimeZone::system()).map(Value::DateTime)
        },
    });
    registry.register(BuiltinFunction {
        name: "today".to_string(),
        arity: 0,
        call: |_, _| {
            today_at(jiff::Timestamp::now(), &jiff::tz::TimeZone::system()).map(Value::DateTime)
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
            // ข้อความวันที่ (เช่น `file.mtime`) ได้ millisecond เหมือน DateTime
            Value::String(text) => text
                .trim()
                .parse::<f64>()
                .ok()
                .or_else(|| {
                    parse_timestamp(text.trim())
                        .ok()
                        .map(|ts| ts.as_millisecond() as f64)
                })
                .map(Value::Number)
                .ok_or_else(|| {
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
    registry.register(BuiltinFunction {
        name: "hasTag".to_owned(),
        // variadic: `file.hasTag("a", "b")` จริงเมื่อมี tag ใดก็ได้ (สเปก Obsidian)
        arity: VARIADIC,
        call: |args, _| {
            if args.len() < 2 {
                return Err(FormulaError::new(
                    ErrorKind::FunctionError,
                    "E503",
                    "hasTag ต้องการอย่างน้อยหนึ่ง tag",
                    None,
                ));
            }
            // ตรวจชนิดทุกอาร์กิวเมนต์ก่อนค้น ผลจึงไม่ขึ้นกับว่าแถวนี้มี tag แรกหรือไม่
            let wanted: Vec<&str> = args[1..]
                .iter()
                .map(|arg| text_arg("hasTag", arg).map(|text| text.trim_start_matches('#')))
                .collect::<Result<_, _>>()?;
            let tags = file_list(&args[0], "tags");
            Ok(Value::Bool(wanted.iter().any(|wanted| {
                tags.iter().any(|tag| {
                    let tag = tag.trim_start_matches('#');
                    tag == *wanted || tag.starts_with(&format!("{wanted}/"))
                })
            })))
        },
    });
    registry.register(BuiltinFunction {
        name: "hasLink".to_owned(),
        arity: 2,
        call: |args, _| {
            let wanted = link_name(text_arg("hasLink", &args[1])?);
            // เทียบทั้งข้อความลิงก์ตามที่เขียน และ path ในคลังที่ลิงก์ชี้ไปจริง
            // (`[[./b]]` จาก notes/a.md ตรงกับ "notes/b.md")
            // `/b.md` คือไฟล์ที่ root ของคลัง จึงเทียบ path เต็มเท่านั้น ไม่เทียบชื่อไฟล์
            let rooted = wanted.starts_with('/');
            let wanted_path = wanted.trim_start_matches('/');
            Ok(Value::Bool(
                file_list(&args[0], "outlinks")
                    .iter()
                    .any(|link| link_name(link) == wanted)
                    || file_list(&args[0], "outlink_paths").iter().any(|path| {
                        let path = link_name(path);
                        // ชื่อเปล่า ("b") เทียบกับชื่อไฟล์ของ path ที่ลิงก์ชี้ไป
                        path == wanted_path
                            || (!rooted
                                && !wanted_path.contains('/')
                                && path.rsplit('/').next() == Some(wanted_path))
                    }),
            ))
        },
    });
    registry.register(BuiltinFunction {
        name: "inFolder".to_owned(),
        arity: 2,
        call: |args, _| {
            let wanted = text_arg("inFolder", &args[1])?.trim_matches('/');
            // ไม่มี file หรือไม่มี folder = ไม่อยู่ในโฟลเดอร์ใด
            let Value::Map(map) = &args[0] else {
                return Ok(Value::Bool(false));
            };
            let Some(Value::String(folder)) = map.get("folder") else {
                return Ok(Value::Bool(false));
            };
            let folder = folder.trim_matches('/');
            // "" หรือ "/" = root ของ vault ซึ่งครอบทุกไฟล์
            Ok(Value::Bool(
                wanted.is_empty() || folder == wanted || folder.starts_with(&format!("{wanted}/")),
            ))
        },
    });
}

fn text_arg<'a>(function: &str, value: &'a Value) -> Result<&'a str, FormulaError> {
    match value {
        Value::String(text) => Ok(text),
        other => Err(FormulaError::new(
            ErrorKind::FunctionError,
            "E501",
            &format!("{function} ต้องการ String แต่ได้ {}", other.type_name()),
            None,
        )),
    }
}

/// list ของ field ใน map `file` (ไม่ใช่ map หรือไม่มี field = ว่าง)
fn file_list<'a>(file: &'a Value, field: &str) -> Vec<&'a str> {
    let Value::Map(map) = file else {
        return Vec::new();
    };
    match map.get(field) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| match item {
                Value::String(text) => Some(text.as_str()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// ชื่อลิงก์ที่เทียบกันได้: ตัด `[[ ]]`, alias หลัง `|`, และ `.md`
fn link_name(link: &str) -> &str {
    let link = link.trim().trim_start_matches("[[").trim_end_matches("]]");
    let link = link.split('|').next().unwrap_or(link);
    link.strip_suffix(".md").unwrap_or(link)
}

#[cfg(test)]
mod tests {
    use super::register;
    use bl1z::error::ErrorKind;
    use bl1z::value::Duration;
    use bl1z::{Context, FormulaError, FunctionRegistry, Value, evaluate, parse, tokenize};

    fn eval(source: &str) -> Result<Value, FormulaError> {
        let mut registry = FunctionRegistry::new();
        register(&mut registry);
        let ast = parse(&tokenize(source)?)?;
        evaluate(&ast, &Context::new(), &registry)
    }

    #[test]
    fn number_reads_date_strings_as_milliseconds() {
        assert_eq!(
            eval(r#"number("1970-01-02")"#),
            Ok(Value::Number(86_400_000.0))
        );
        assert_eq!(
            eval(r#"number("1970-01-01T00:00:01Z")"#),
            Ok(Value::Number(1000.0))
        );
        assert!(eval(r#"number("abc")"#).is_err());
    }

    #[test]
    fn today_is_the_local_date_at_midnight_utc() {
        let expected = || {
            let day = super::today_at(jiff::Timestamp::now(), &jiff::tz::TimeZone::system());
            Value::DateTime(day.unwrap())
        };
        // อ่านขอบเขตวันก่อนและหลังประเมิน เผื่อเที่ยงคืนคั่นกลาง
        let before = expected();
        let got = eval("today()");
        let after = expected();
        assert!(got == Ok(before) || got == Ok(after));
    }

    #[test]
    fn today_uses_the_local_calendar_date_for_date_fields() {
        // UTC+7: 2026-12-25 17:00Z คือเช้าวันที่ 26 ท้องถิ่น และ 2026-12-31 18:00Z คือ 1 ม.ค. 2027
        let bangkok = jiff::tz::offset(7).to_time_zone();
        let field = |instant: &str, name: &str| {
            let now: jiff::Timestamp = instant.parse().unwrap();
            let today = super::today_at(now, &bangkok).unwrap();
            let mut registry = FunctionRegistry::new();
            bl1z::builtins::register_all(&mut registry);
            let ctx = Context::new();
            let ast = parse(&tokenize(&format!("{name}(date)")).unwrap()).unwrap();
            let mut ctx = ctx;
            ctx.set("date", Value::DateTime(today));
            evaluate(&ast, &ctx, &registry)
        };
        assert_eq!(
            field("2026-12-25T17:00:00Z", "day"),
            Ok(Value::Number(26.0))
        );
        assert_eq!(field("2026-12-31T18:00:00Z", "day"), Ok(Value::Number(1.0)));
        assert_eq!(
            field("2026-12-31T18:00:00Z", "month"),
            Ok(Value::Number(1.0))
        );
        assert_eq!(
            field("2026-12-31T18:00:00Z", "year"),
            Ok(Value::Number(2027.0))
        );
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
