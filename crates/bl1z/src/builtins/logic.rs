// src/builtins/logic.rs
use crate::functions::BuiltinFunction;

pub fn if_fn() -> BuiltinFunction {
    BuiltinFunction {
        name: "if".to_string(),
        arity: 3,
        call: |args, _| {
            if crate::builtins::higher_order::is_truthy(&args[0]) {
                Ok(args[1].clone())
            } else {
                Ok(args[2].clone())
            }
        },
    }
}
