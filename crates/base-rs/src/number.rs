use crate::value::{Error, Result, Value};

pub fn number_method(n: f64, method: &str, args: &[Value]) -> Result<Value> {
    let value = match (method, args) {
        ("abs", []) => Value::Number(n.abs()),
        ("ceil", []) => Value::Number(n.ceil()),
        ("floor", []) => Value::Number(n.floor()),
        ("round", []) => Value::Number(n.round()),
        ("round", [digits]) => {
            let f = 10f64.powi(digits.as_num()? as i32);
            Value::Number((n * f).round() / f)
        }
        ("toFixed", [precision]) => {
            Value::String(format!("{:.*}", precision.as_num()?.max(0.0) as usize, n))
        }
        ("isEmpty", []) => Value::Bool(false),
        _ => {
            return Err(Error::UnknownMethod {
                ty: "number",
                method: method.to_string(),
            })
        }
    };
    Ok(value)
}
