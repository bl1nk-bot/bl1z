//! ฟังก์ชันเกี่ยวกับ array (Phase 6.1)

use crate::error::{ErrorKind, FormulaError};
use crate::functions::BuiltinFunction;
use crate::value::Value;

/// sum(array) -> Number
/// หาผลรวมของตัวเลขใน array (ข้าม null แบบช่องว่างในสเปรดชีต)
///
/// # Arguments
///
/// * `array` - array ของ bl1z (`Value::Array`)
///
/// # Returns
///
/// ผลรวมเป็น Number; array ว่างหรือมีแต่ null ได้ `0`;
/// สมาชิกที่ไม่ใช่ Number และไม่ใช่ null เป็น error (E501)
///
/// # Examples
///
/// ```
/// use bl1z::builtins::collection::*;
/// use bl1z::{FunctionRegistry, Value};
/// fn call(f: bl1z::functions::BuiltinFunction, items: Vec<Value>) -> Value {
///     (f.call)(&[Value::Array(items)], &FunctionRegistry::new()).unwrap()
/// }
/// let v = call(sum(), vec![Value::Number(1.0), Value::Null, Value::Number(2.0)]);
/// assert_eq!(v, Value::Number(3.0));
/// assert_eq!(call(sum(), vec![Value::Null]), Value::Number(0.0));
/// let text = vec![Value::String("a".into())];
/// let error = (sum().call)(&[Value::Array(text)], &FunctionRegistry::new()).unwrap_err();
/// assert_eq!(error.code, "E501");
/// ```
pub fn sum() -> BuiltinFunction {
    BuiltinFunction {
        name: "sum".to_string(),
        arity: 1,
        call: |args, _| {
            let total = numbers(&args[0])?.try_fold(0.0, |total, item| Ok(total + item?));
            total.map(Value::Number)
        },
    }
}

/// avg(array) -> Number
/// หาค่าเฉลี่ยของตัวเลขใน array (null ไม่นับเป็นสมาชิก)
///
/// # Arguments
///
/// * `array` - array ของ bl1z (`Value::Array`)
///
/// # Returns
///
/// ค่าเฉลี่ยเป็น Number; array ว่างเป็น error (E504)
///
/// # Examples
///
/// ```
/// use bl1z::builtins::collection::*;
/// use bl1z::{FunctionRegistry, Value};
/// fn call(f: bl1z::functions::BuiltinFunction, items: Vec<Value>) -> Value {
///     (f.call)(&[Value::Array(items)], &FunctionRegistry::new()).unwrap()
/// }
/// let v = call(avg(), vec![Value::Number(2.0), Value::Number(4.0)]);
/// assert_eq!(v, Value::Number(3.0));
/// ```
pub fn avg() -> BuiltinFunction {
    BuiltinFunction {
        name: "avg".to_string(),
        arity: 1,
        call: |args, _| {
            let (total, count) = reduce_numbers("avg", &args[0], |a, b| a + b)?;
            Ok(Value::Number(total / count as f64))
        },
    }
}

/// min(array) -> Number
/// คืนค่าต่ำสุดใน array (ข้าม null)
///
/// # Arguments
///
/// * `array` - array ของ bl1z (`Value::Array`)
///
/// # Returns
///
/// ค่าต่ำสุดเป็น Number; array ว่างเป็น error (E504)
///
/// # Examples
///
/// ```
/// use bl1z::builtins::collection::*;
/// use bl1z::{FunctionRegistry, Value};
/// fn call(f: bl1z::functions::BuiltinFunction, items: Vec<Value>) -> Value {
///     (f.call)(&[Value::Array(items)], &FunctionRegistry::new()).unwrap()
/// }
/// let v = call(min_arr(), vec![Value::Number(5.0), Value::Null, Value::Number(2.0)]);
/// assert_eq!(v, Value::Number(2.0));
/// ```
pub fn min_arr() -> BuiltinFunction {
    BuiltinFunction {
        name: "min".to_string(),
        arity: 1,
        call: |args, _| Ok(Value::Number(reduce_numbers("min", &args[0], f64::min)?.0)),
    }
}

/// max(array) -> Number
/// คืนค่าสูงสุดใน array (ข้าม null)
///
/// # Arguments
///
/// * `array` - array ของ bl1z (`Value::Array`)
///
/// # Returns
///
/// ค่าสูงสุดเป็น Number; array ว่างเป็น error (E504)
///
/// # Examples
///
/// ```
/// use bl1z::builtins::collection::*;
/// use bl1z::{FunctionRegistry, Value};
/// fn call(f: bl1z::functions::BuiltinFunction, items: Vec<Value>) -> Value {
///     (f.call)(&[Value::Array(items)], &FunctionRegistry::new()).unwrap()
/// }
/// let v = call(max_arr(), vec![Value::Number(5.0), Value::Null, Value::Number(2.0)]);
/// assert_eq!(v, Value::Number(5.0));
/// ```
pub fn max_arr() -> BuiltinFunction {
    BuiltinFunction {
        name: "max".to_string(),
        arity: 1,
        call: |args, _| Ok(Value::Number(reduce_numbers("max", &args[0], f64::max)?.0)),
    }
}

/// join(array, separator) -> String
/// ต่อสมาชิก array ที่เป็น string ด้วยตัวคั่น
pub fn join() -> BuiltinFunction {
    BuiltinFunction {
        name: "join".to_string(),
        arity: 2,
        call: |args, _| {
            let arr = require_array(&args[0])?;
            let sep = require_string(&args[1])?;
            let parts: Result<Vec<String>, FormulaError> = arr.iter().map(require_string).collect();
            Ok(Value::String(parts?.join(&sep)))
        },
    }
}

/// count(array) -> Number
/// นับจำนวนสมาชิกใน array (เหมือน len)
pub fn count() -> BuiltinFunction {
    BuiltinFunction {
        name: "count".to_string(),
        arity: 1,
        call: |args, _| {
            let arr = require_array(&args[0])?;
            Ok(Value::Number(arr.len() as f64))
        },
    }
}

// -- Helpers --

fn require_array(value: &Value) -> Result<&Vec<Value>, FormulaError> {
    match value {
        Value::Array(arr) => Ok(arr),
        _ => Err(FormulaError::new(
            ErrorKind::FunctionError,
            "E501",
            &format!("ต้องการ Array แต่ได้ {}", value.type_name()),
            None,
        )),
    }
}

/// ตัวเลขใน array ทีละตัวโดยข้าม null (ช่องว่าง); สมาชิกชนิดอื่นเป็น error
/// (อ่านจาก array เดิม ไม่คัดลอกทั้งคอลัมน์)
fn numbers(
    value: &Value,
) -> Result<impl Iterator<Item = Result<f64, FormulaError>> + '_, FormulaError> {
    Ok(require_array(value)?
        .iter()
        .filter(|item| !matches!(item, Value::Null))
        .map(require_number))
}

/// รวมตัวเลขใน array ด้วย `step` โดยเริ่มจากตัวแรก (ไม่ตั้งค่าเริ่มที่ไม่มีใน array)
/// คืนผลรวมกับจำนวนตัวเลข; ชุดว่างเป็น error เพราะ min/max/avg ของชุดว่างไม่มีความหมาย
fn reduce_numbers(
    function: &str,
    value: &Value,
    step: fn(f64, f64) -> f64,
) -> Result<(f64, usize), FormulaError> {
    let mut items = numbers(value)?;
    let first = items.next().ok_or_else(|| {
        FormulaError::new(
            ErrorKind::FunctionError,
            "E504",
            &format!("{function} ไม่สามารถใช้กับ array ว่าง"),
            None,
        )
    })??;
    items.try_fold((first, 1), |(total, count), item| {
        Ok((step(total, item?), count + 1))
    })
}

fn require_number(value: &Value) -> Result<f64, FormulaError> {
    match value {
        Value::Number(n) => Ok(*n),
        _ => Err(FormulaError::new(
            ErrorKind::FunctionError,
            "E501",
            &format!("ต้องการ Number แต่ได้ {}", value.type_name()),
            None,
        )),
    }
}

fn require_string(value: &Value) -> Result<String, FormulaError> {
    match value {
        Value::String(s) => Ok(s.clone()),
        _ => Err(FormulaError::new(
            ErrorKind::FunctionError,
            "E501",
            &format!("ต้องการ String แต่ได้ {}", value.type_name()),
            None,
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call_fn(f: BuiltinFunction, args: Vec<Value>) -> Result<Value, FormulaError> {
        let registry = crate::functions::FunctionRegistry::new();
        (f.call)(&args, &registry)
    }

    // -- sum() tests --

    #[test]
    fn test_sum_basic() {
        let result = call_fn(
            sum(),
            vec![Value::Array(vec![
                Value::Number(1.0),
                Value::Number(2.0),
                Value::Number(3.0),
            ])],
        )
        .unwrap();
        assert_eq!(result, Value::Number(6.0));
    }

    #[test]
    fn test_sum_empty_array() {
        let result = call_fn(sum(), vec![Value::Array(vec![])]).unwrap();
        assert_eq!(result, Value::Number(0.0));
    }

    #[test]
    fn test_sum_single_element() {
        let result = call_fn(sum(), vec![Value::Array(vec![Value::Number(42.0)])]).unwrap();
        assert_eq!(result, Value::Number(42.0));
    }

    #[test]
    fn test_sum_with_floats() {
        let result = call_fn(
            sum(),
            vec![Value::Array(vec![Value::Number(1.5), Value::Number(2.5)])],
        )
        .unwrap();
        assert_eq!(result, Value::Number(4.0));
    }

    #[test]
    fn test_sum_non_array_arg() {
        let result = call_fn(sum(), vec![Value::Number(5.0)]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.kind, ErrorKind::FunctionError);
        assert_eq!(err.code, "E501");
    }

    #[test]
    fn test_sum_non_number_element() {
        let result = call_fn(
            sum(),
            vec![Value::Array(vec![
                Value::Number(1.0),
                Value::String("x".to_string()),
            ])],
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.kind, ErrorKind::FunctionError);
        assert_eq!(err.code, "E501");
    }

    #[test]
    fn test_sum_negative_numbers() {
        let result = call_fn(
            sum(),
            vec![Value::Array(vec![
                Value::Number(-1.0),
                Value::Number(-2.0),
                Value::Number(3.0),
            ])],
        )
        .unwrap();
        assert_eq!(result, Value::Number(0.0));
    }

    // min/max ของ list ที่มีแต่ NaN ต้องได้ NaN ไม่ใช่อินฟินิตี้ที่ไม่มีใน list
    #[test]
    fn min_max_of_only_nan_is_nan_not_infinity() {
        for function in [min_arr(), max_arr()] {
            let name = function.name.clone();
            let result = call_fn(function, vec![Value::Array(vec![Value::Number(f64::NAN)])]);
            match result {
                Ok(Value::Number(n)) => assert!(n.is_nan(), "{name} gave {n}"),
                other => panic!("{name} gave {other:?}"),
            }
        }
    }

    // -- avg() tests --

    #[test]
    fn test_avg_basic() {
        let result = call_fn(
            avg(),
            vec![Value::Array(vec![
                Value::Number(10.0),
                Value::Number(20.0),
                Value::Number(30.0),
            ])],
        )
        .unwrap();
        assert_eq!(result, Value::Number(20.0));
    }

    #[test]
    fn test_avg_single_element() {
        let result = call_fn(avg(), vec![Value::Array(vec![Value::Number(7.0)])]).unwrap();
        assert_eq!(result, Value::Number(7.0));
    }

    #[test]
    fn test_avg_empty_array_error() {
        let result = call_fn(avg(), vec![Value::Array(vec![])]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.kind, ErrorKind::FunctionError);
        assert_eq!(err.code, "E504");
    }

    #[test]
    fn test_avg_non_array_arg() {
        let result = call_fn(avg(), vec![Value::Bool(true)]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, "E501");
    }

    #[test]
    fn test_avg_non_number_element() {
        let result = call_fn(
            avg(),
            vec![Value::Array(vec![Value::Number(1.0), Value::Bool(false)])],
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, "E501");
    }

    // -- min_arr() tests --

    #[test]
    fn test_min_basic() {
        let result = call_fn(
            min_arr(),
            vec![Value::Array(vec![
                Value::Number(5.0),
                Value::Number(2.0),
                Value::Number(8.0),
            ])],
        )
        .unwrap();
        assert_eq!(result, Value::Number(2.0));
    }

    #[test]
    fn test_min_single_element() {
        let result = call_fn(min_arr(), vec![Value::Array(vec![Value::Number(99.0)])]).unwrap();
        assert_eq!(result, Value::Number(99.0));
    }

    #[test]
    fn test_min_all_same_values() {
        let result = call_fn(
            min_arr(),
            vec![Value::Array(vec![
                Value::Number(3.0),
                Value::Number(3.0),
                Value::Number(3.0),
            ])],
        )
        .unwrap();
        assert_eq!(result, Value::Number(3.0));
    }

    #[test]
    fn test_min_with_negative() {
        let result = call_fn(
            min_arr(),
            vec![Value::Array(vec![
                Value::Number(1.0),
                Value::Number(-5.0),
                Value::Number(3.0),
            ])],
        )
        .unwrap();
        assert_eq!(result, Value::Number(-5.0));
    }

    #[test]
    fn test_min_empty_array_error() {
        let result = call_fn(min_arr(), vec![Value::Array(vec![])]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.kind, ErrorKind::FunctionError);
        assert_eq!(err.code, "E504");
    }

    #[test]
    fn test_min_non_array_arg() {
        let result = call_fn(min_arr(), vec![Value::Null]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, "E501");
    }

    #[test]
    fn test_min_non_number_element() {
        let result = call_fn(
            min_arr(),
            vec![Value::Array(vec![
                Value::Number(1.0),
                Value::String("bad".to_string()),
            ])],
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, "E501");
    }

    // -- max_arr() tests --

    #[test]
    fn test_max_basic() {
        let result = call_fn(
            max_arr(),
            vec![Value::Array(vec![
                Value::Number(5.0),
                Value::Number(2.0),
                Value::Number(8.0),
            ])],
        )
        .unwrap();
        assert_eq!(result, Value::Number(8.0));
    }

    #[test]
    fn test_max_single_element() {
        let result = call_fn(max_arr(), vec![Value::Array(vec![Value::Number(42.0)])]).unwrap();
        assert_eq!(result, Value::Number(42.0));
    }

    #[test]
    fn test_max_all_same_values() {
        let result = call_fn(
            max_arr(),
            vec![Value::Array(vec![Value::Number(7.0), Value::Number(7.0)])],
        )
        .unwrap();
        assert_eq!(result, Value::Number(7.0));
    }

    #[test]
    fn test_max_with_negative() {
        let result = call_fn(
            max_arr(),
            vec![Value::Array(vec![
                Value::Number(-1.0),
                Value::Number(-5.0),
                Value::Number(-3.0),
            ])],
        )
        .unwrap();
        assert_eq!(result, Value::Number(-1.0));
    }

    #[test]
    fn test_max_empty_array_error() {
        let result = call_fn(max_arr(), vec![Value::Array(vec![])]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.kind, ErrorKind::FunctionError);
        assert_eq!(err.code, "E504");
    }

    #[test]
    fn test_max_non_array_arg() {
        let result = call_fn(max_arr(), vec![Value::String("hello".to_string())]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, "E501");
    }

    #[test]
    fn test_max_non_number_element() {
        let result = call_fn(
            max_arr(),
            vec![Value::Array(vec![Value::Bool(true), Value::Number(1.0)])],
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, "E501");
    }

    // -- join() tests --

    #[test]
    fn test_join_basic() {
        let result = call_fn(
            join(),
            vec![
                Value::Array(vec![
                    Value::String("a".to_string()),
                    Value::String("b".to_string()),
                    Value::String("c".to_string()),
                ]),
                Value::String(", ".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(result, Value::String("a, b, c".to_string()));
    }

    #[test]
    fn test_join_empty_array() {
        let result = call_fn(
            join(),
            vec![Value::Array(vec![]), Value::String("-".to_string())],
        )
        .unwrap();
        assert_eq!(result, Value::String("".to_string()));
    }

    #[test]
    fn test_join_empty_separator() {
        let result = call_fn(
            join(),
            vec![
                Value::Array(vec![
                    Value::String("x".to_string()),
                    Value::String("y".to_string()),
                ]),
                Value::String("".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(result, Value::String("xy".to_string()));
    }

    #[test]
    fn test_join_single_element() {
        let result = call_fn(
            join(),
            vec![
                Value::Array(vec![Value::String("only".to_string())]),
                Value::String("-".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(result, Value::String("only".to_string()));
    }

    #[test]
    fn test_join_non_array_arg() {
        let result = call_fn(
            join(),
            vec![
                Value::String("not_array".to_string()),
                Value::String("-".to_string()),
            ],
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, "E501");
    }

    #[test]
    fn test_join_non_string_element() {
        let result = call_fn(
            join(),
            vec![
                Value::Array(vec![Value::String("a".to_string()), Value::Number(1.0)]),
                Value::String("-".to_string()),
            ],
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, "E501");
    }

    #[test]
    fn test_join_non_string_separator() {
        let result = call_fn(
            join(),
            vec![
                Value::Array(vec![Value::String("a".to_string())]),
                Value::Number(1.0),
            ],
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, "E501");
    }

    // -- count() tests --

    #[test]
    fn test_count_basic() {
        let result = call_fn(
            count(),
            vec![Value::Array(vec![
                Value::Number(1.0),
                Value::Number(2.0),
                Value::Number(3.0),
            ])],
        )
        .unwrap();
        assert_eq!(result, Value::Number(3.0));
    }

    #[test]
    fn test_count_empty_array() {
        let result = call_fn(count(), vec![Value::Array(vec![])]).unwrap();
        assert_eq!(result, Value::Number(0.0));
    }

    #[test]
    fn test_count_mixed_types() {
        // count does not validate element types, just counts
        let result = call_fn(
            count(),
            vec![Value::Array(vec![
                Value::Number(1.0),
                Value::String("a".to_string()),
                Value::Bool(true),
                Value::Null,
            ])],
        )
        .unwrap();
        assert_eq!(result, Value::Number(4.0));
    }

    #[test]
    fn test_count_non_array_arg() {
        let result = call_fn(count(), vec![Value::Number(5.0)]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, "E501");
    }
}
