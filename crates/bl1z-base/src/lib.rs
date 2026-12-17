pub mod collections;
pub mod datetime;
/// Formula parsing and evaluation is implemented centrally by the `bl1z` crate.
pub mod formula {
    pub use bl1z::builtins;
    pub use bl1z::{
        Context, EngineConfig, Expr, FormulaError, FunctionRegistry, RecoveryResult, Value,
        evaluate, evaluate_mut, evaluate_optimized, evaluate_with_config, parse,
        parse_formula_with_config, parse_with_config, parse_with_recovery, tokenize,
    };
    pub use bl1z::{ast, lexer, span};
}
pub mod global;
pub mod number;
pub mod text;
pub mod value;
pub mod vault;

pub use datetime::Duration;
pub use value::{Error, File, Link, Result, Value};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_minus_date_returns_days() {
        let a = global::date("2026-12-01 00:00:00").unwrap();
        let b = global::date("2026-11-29 00:00:00").unwrap();
        let days = a.sub(&b).unwrap().field("days").unwrap();
        assert_eq!(days, Value::Number(2.0));
    }

    #[test]
    fn string_contains_all() {
        let s = Value::String("hello world".into());
        let args = [Value::String("hello".into()), Value::String("world".into())];
        assert_eq!(s.call("containsAll", &args).unwrap(), Value::Bool(true));
    }
}
