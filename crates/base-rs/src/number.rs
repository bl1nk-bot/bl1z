use crate::value::{Error, Result, Value};

pub fn number_method(n: f64, method: &str, args: &[Value]) -> Result<Value> {
    let value = match (method, args) {
        ("abs", []) => Value::Number(n.abs()),
        ("ceil", []) => Value::Number(n.ceil()),
        ("floor", []) => Value::Number(n.floor()),
        ("round", []) => Value::Number(n.round()),
        ("round", [digits]) => {
            let digits = checked_precision(digits.as_num()?)?;
            if n.is_finite() && n.fract() == 0.0 {
                Value::Number(n)
            } else {
                let f = 10f64.powi(digits);
                Value::Number((n * f).round() / f)
            }
        }
        ("toFixed", [precision]) => {
            let precision = checked_precision(precision.as_num()?)? as usize;
            Value::String(format!("{:.*}", precision, n))
        }
        ("isEmpty", []) => Value::Bool(false),
        _ => {
            return Err(Error::UnknownMethod {
                ty: "number",
                method: method.to_string(),
            });
        }
    };
    Ok(value)
}

fn checked_precision(value: f64) -> Result<i32> {
    if !value.is_finite() || value < 0.0 || value.fract() != 0.0 || value > 100.0 {
        return Err(Error::Invalid(
            "precision must be an integer from 0 to 100".into(),
        ));
    }
    Ok(value as i32)
}
