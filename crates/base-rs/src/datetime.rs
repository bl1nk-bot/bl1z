use std::fmt;

use chrono::Duration as TimeDelta;
use chrono::{Datelike, Local, Months, NaiveDate, NaiveDateTime, Timelike};

use crate::value::{Error, Result, Value};

const SECOND: i64 = 1_000;
const MINUTE: i64 = 60 * SECOND;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// A duration. Calendar units (years, months) are kept separately from the
/// fixed-length span because they cannot be converted to milliseconds exactly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Duration {
    pub months: i32,
    pub span: TimeDelta,
}

impl Duration {
    pub fn from_span(span: TimeDelta) -> Self {
        Self { months: 0, span }
    }
}

impl fmt::Display for Duration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.months != 0 {
            write!(f, "{} months ", self.months)?;
        }
        write!(f, "{}ms", self.span.num_milliseconds())
    }
}

fn invalid(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

/// `date(string)`. Accepts `YYYY-MM-DD HH:mm:ss` (plus a few common variants).
pub fn parse_date(input: &str) -> Result<NaiveDateTime> {
    let s = input.trim();
    for fmt in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M:%S"] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(s, fmt) {
            return Ok(dt);
        }
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .ok_or_else(|| invalid(format!("cannot parse date `{input}`")))
}

pub fn start_of_day(dt: &NaiveDateTime) -> Result<NaiveDateTime> {
    dt.date()
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| invalid("invalid midnight"))
}

/// `duration(string)`. Examples: `1d`, `2 hours`, `1M`, `1y`, `1h30m`, `-3d`.
pub fn parse_duration(input: &str) -> Result<Duration> {
    let mut rest = input.trim();
    if rest.is_empty() {
        return Err(invalid("empty duration"));
    }

    let (mut months, mut millis) = (0i64, 0i64);
    while !rest.is_empty() {
        let (n, after_num) =
            take_number(rest).ok_or_else(|| invalid(format!("invalid duration `{input}`")))?;
        let after_num = after_num.trim_start();
        let unit_end = after_num
            .find(|c: char| !c.is_alphabetic())
            .unwrap_or(after_num.len());
        let (unit, tail) = after_num.split_at(unit_end);
        let (m, ms) =
            unit_factor(unit).ok_or_else(|| invalid(format!("unknown duration unit `{unit}`")))?;
        months = months
            .checked_add(
                n.checked_mul(m)
                    .ok_or_else(|| invalid("duration too large"))?,
            )
            .ok_or_else(|| invalid("duration too large"))?;
        millis = millis
            .checked_add(
                n.checked_mul(ms)
                    .ok_or_else(|| invalid("duration too large"))?,
            )
            .ok_or_else(|| invalid("duration too large"))?;
        rest = tail.trim_start();
    }

    Ok(Duration {
        months: i32::try_from(months).map_err(|_| invalid("duration too large"))?,
        span: TimeDelta::try_milliseconds(millis).ok_or_else(|| invalid("duration too large"))?,
    })
}

fn take_number(s: &str) -> Option<(i64, &str)> {
    let (sign, body) = match s.strip_prefix('-') {
        Some(b) => (-1, b),
        None => (1, s.strip_prefix('+').unwrap_or(s)),
    };
    let end = body
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(body.len());
    if end == 0 {
        return None;
    }
    let n: i64 = body[..end].parse().ok()?;
    Some((sign * n, &body[end..]))
}

/// Returns (months, milliseconds) per unit.
fn unit_factor(unit: &str) -> Option<(i64, i64)> {
    Some(match unit {
        "y" | "year" | "years" => (12, 0),
        "M" | "month" | "months" => (1, 0),
        "w" | "week" | "weeks" => (0, 7 * DAY),
        "d" | "day" | "days" => (0, DAY),
        "h" | "hour" | "hours" => (0, HOUR),
        "m" | "minute" | "minutes" => (0, MINUTE),
        "s" | "second" | "seconds" => (0, SECOND),
        "ms" | "millisecond" | "milliseconds" => (0, 1),
        _ => return None,
    })
}

/// `date ± duration`. `sign` is `1` for addition and `-1` for subtraction.
pub fn shift(dt: NaiveDateTime, dur: Duration, sign: i64) -> Result<NaiveDateTime> {
    let months = i64::from(dur.months)
        .checked_mul(sign)
        .ok_or_else(|| invalid("duration too large"))?;
    let month_count =
        u32::try_from(months.unsigned_abs()).map_err(|_| invalid("duration too large"))?;
    let shifted = if months >= 0 {
        dt.checked_add_months(Months::new(month_count))
    } else {
        dt.checked_sub_months(Months::new(month_count))
    };
    let span = if sign >= 0 {
        dur.span
    } else {
        dur.span
            .checked_mul(-1)
            .ok_or_else(|| invalid("duration too large"))?
    };
    shifted
        .and_then(|x| x.checked_add_signed(span))
        .ok_or_else(|| invalid("date out of range"))
}

pub fn add_durations(a: Duration, b: Duration) -> Result<Duration> {
    let months = a
        .months
        .checked_add(b.months)
        .ok_or_else(|| invalid("duration too large"))?;
    let span = a
        .span
        .checked_add(&b.span)
        .ok_or_else(|| invalid("duration too large"))?;
    Ok(Duration { months, span })
}

/// `a - b`, subtracting both components directly with checked arithmetic.
pub fn sub_durations(a: Duration, b: Duration) -> Result<Duration> {
    let months = a
        .months
        .checked_sub(b.months)
        .ok_or_else(|| invalid("duration too large"))?;
    let span = a
        .span
        .checked_sub(&b.span)
        .ok_or_else(|| invalid("duration too large"))?;
    Ok(Duration { months, span })
}

/// Total nanoseconds of a span, without truncating to milliseconds.
fn span_nanos(span: &TimeDelta) -> i128 {
    i128::from(span.num_seconds()) * 1_000_000_000 + i128::from(span.subsec_nanos())
}

/// Total milliseconds of a span as a float, preserving submillisecond precision.
fn span_millis_f64(span: &TimeDelta) -> f64 {
    span_nanos(span) as f64 / 1_000_000.0
}

/// Multiply a duration by a factor (used for `duration * n`).
pub fn scale(d: Duration, k: f64) -> Result<Duration> {
    if !k.is_finite() {
        return Err(invalid("duration scale must be finite"));
    }
    let months = (f64::from(d.months) * k).round();
    if !months.is_finite() || months < f64::from(i32::MIN) || months > f64::from(i32::MAX) {
        return Err(invalid("duration too large"));
    }
    let span = if k == 1.0 {
        d.span
    } else {
        let nanos = (span_nanos(&d.span) as f64 * k).round();
        if !nanos.is_finite() || nanos.abs() >= (i64::MAX as f64) * 1_000_000_000.0 {
            return Err(invalid("duration too large"));
        }
        let nanos = nanos as i128;
        let secs =
            i64::try_from(nanos / 1_000_000_000).map_err(|_| invalid("duration too large"))?;
        let sub = (nanos % 1_000_000_000) as i64;
        TimeDelta::try_seconds(secs)
            .and_then(|t| t.checked_add(&TimeDelta::nanoseconds(sub)))
            .ok_or_else(|| invalid("duration too large"))?
    };
    Ok(Duration {
        months: months as i32,
        span,
    })
}

/// `date.year`, `date.month`, ...
pub fn date_field(dt: &NaiveDateTime, name: &str) -> Result<Value> {
    let n = match name {
        "year" => dt.year() as f64,
        "month" => dt.month() as f64,
        "day" => dt.day() as f64,
        "hour" => dt.hour() as f64,
        "minute" => dt.minute() as f64,
        "second" => dt.second() as f64,
        "millisecond" => (dt.nanosecond() / 1_000_000) as f64,
        _ => {
            return Err(Error::UnknownField {
                ty: "date",
                field: name.to_string(),
            });
        }
    };
    Ok(Value::Number(n))
}

/// `duration.days`, `duration.hours`, ... (total, may be fractional).
pub fn duration_field(d: &Duration, name: &str) -> Result<Value> {
    let ms = span_millis_f64(&d.span);
    let n = match name {
        "days" => ms / DAY as f64,
        "hours" => ms / HOUR as f64,
        "minutes" => ms / MINUTE as f64,
        "seconds" => ms / SECOND as f64,
        "milliseconds" => ms,
        "months" | "years" => return Err(invalid("calendar duration fields are unsupported")),
        _ => {
            return Err(Error::UnknownField {
                ty: "duration",
                field: name.to_string(),
            });
        }
    };
    Ok(Value::Number(n))
}

pub fn date_method(dt: &NaiveDateTime, method: &str, args: &[Value]) -> Result<Value> {
    let value = match (method, args) {
        ("date", []) => Value::Date(start_of_day(dt)?),
        ("format", [pattern]) => Value::String(format_moment(dt, pattern.as_str()?)),
        ("time", []) => Value::String(dt.format("%H:%M:%S").to_string()),
        ("relative", []) => Value::String(relative_to(dt, Local::now().naive_local())),
        ("isEmpty", []) => Value::Bool(false),
        _ => {
            return Err(Error::UnknownMethod {
                ty: "date",
                method: method.to_string(),
            });
        }
    };
    Ok(value)
}

/// Moment.js-style formatting. Supports common tokens and `[literal]` escapes.
pub fn format_moment(dt: &NaiveDateTime, pattern: &str) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < pattern.len() {
        let rest = &pattern[i..];
        if let Some(inner) = rest.strip_prefix('[') {
            if let Some(len) = inner.find(']') {
                out.push_str(&inner[..len]);
                i += len + 2;
                continue;
            }
        }
        match format_token(dt, rest) {
            Some((consumed, text)) => {
                out.push_str(&text);
                i += consumed;
            }
            None => {
                // `rest` is non-empty, so there is always a next character.
                let ch = rest.chars().next().unwrap_or_default();
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

fn format_token(dt: &NaiveDateTime, rest: &str) -> Option<(usize, String)> {
    // Longer tokens must come first so that e.g. "MMMM" wins over "MM".
    const TOKENS: &[&str] = &[
        "YYYY", "MMMM", "dddd", "MMM", "ddd", "YY", "MM", "DD", "HH", "hh", "mm", "ss", "SSS", "M",
        "D", "H", "h", "m", "s", "A", "a",
    ];
    let tok = TOKENS.iter().copied().find(|t| rest.starts_with(t))?;
    let text = match tok {
        "YYYY" => format!("{:04}", dt.year()),
        "YY" => format!("{:02}", dt.year() % 100),
        "MMMM" => dt.format("%B").to_string(),
        "MMM" => dt.format("%b").to_string(),
        "MM" => format!("{:02}", dt.month()),
        "M" => dt.month().to_string(),
        "dddd" => dt.format("%A").to_string(),
        "ddd" => dt.format("%a").to_string(),
        "DD" => format!("{:02}", dt.day()),
        "D" => dt.day().to_string(),
        "HH" => format!("{:02}", dt.hour()),
        "H" => dt.hour().to_string(),
        "hh" => format!("{:02}", hour12(dt)),
        "h" => hour12(dt).to_string(),
        "mm" => format!("{:02}", dt.minute()),
        "m" => dt.minute().to_string(),
        "ss" => format!("{:02}", dt.second()),
        "s" => dt.second().to_string(),
        "SSS" => format!("{:03}", dt.nanosecond() / 1_000_000),
        "A" => (if dt.hour() < 12 { "AM" } else { "PM" }).to_string(),
        "a" => (if dt.hour() < 12 { "am" } else { "pm" }).to_string(),
        _ => return None,
    };
    Some((tok.len(), text))
}

fn hour12(dt: &NaiveDateTime) -> u32 {
    match dt.hour() % 12 {
        0 => 12,
        h => h,
    }
}

/// `date.relative()` using the current local time as reference.
pub fn relative(dt: &NaiveDateTime) -> String {
    relative_to(dt, Local::now().naive_local())
}

/// Human-readable relative time against an explicit reference (testable).
pub fn relative_to(dt: &NaiveDateTime, reference: NaiveDateTime) -> String {
    let secs = (reference - *dt).num_seconds();
    let base = humanize(secs.abs());
    if secs < 0 {
        format!("in {base}")
    } else {
        format!("{base} ago")
    }
}

fn humanize(secs: i64) -> String {
    let (m, h, d): (i64, i64, i64) = (60, 3_600, 86_400);
    match secs {
        s if s < 45 => "a few seconds".into(),
        s if s < 90 => "a minute".into(),
        s if s < 45 * m => format!("{} minutes", round_div(s, m)),
        s if s < 90 * m => "an hour".into(),
        s if s < 22 * h => format!("{} hours", round_div(s, h)),
        s if s < 36 * h => "a day".into(),
        s if s < 26 * d => format!("{} days", round_div(s, d)),
        s if s < 45 * d => "a month".into(),
        s if s < 320 * d => format!("{} months", round_div(s, 30 * d)),
        s if s < 548 * d => "a year".into(),
        s => format!("{} years", round_div(s, 365 * d)),
    }
}

fn round_div(a: i64, b: i64) -> i64 {
    (a + b / 2) / b
}
