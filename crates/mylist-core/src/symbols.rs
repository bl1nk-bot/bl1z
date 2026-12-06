//! symbol ของสูตรสำหรับ autocomplete — อ่านจาก `bl1z` จริง
//!
//! pure module ไม่มี GUI จึงเทสต์ได้ตรง ๆ ว่า symbol ตรงกับ registry

use crate::complete::Symbol;

/// ฟังก์ชัน builtin ทั้งหมด + ตัวแปร/ฟังก์ชันใน context
pub fn formula_symbols() -> Vec<Symbol> {
    let mut registry = bl1z::FunctionRegistry::new();
    bl1z::builtins::register_all(&mut registry);

    let mut out: Vec<Symbol> = registry
        .names()
        .into_iter()
        .map(|name| Symbol::function(name.clone(), format!("{name}(…)")))
        .collect();

    let ctx = bl1z::Context::new();
    let variables = ctx.get_all();
    for name in variables.keys() {
        out.push(Symbol::variable(name.clone()));
    }
    let functions = ctx.get_functions();
    for name in functions.keys() {
        out.push(Symbol::function(name.clone(), format!("{name}(…)")));
    }

    for operator in [
        "==", "!=", "<=", ">=", "=>", "&&", "||", "+", "-", "*", "/", "=", "<", ">", "!",
    ] {
        out.push(Symbol::operator(operator));
    }
    for keyword in ["true", "false", "null", "fn", "if", "and", "or", "not"] {
        out.push(Symbol::keyword(keyword));
    }

    out
}
