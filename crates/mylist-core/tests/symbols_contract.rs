//! ยืนยันว่า symbol ของ autocomplete มาจาก registry จริงของ bl1z

use mylist_core::complete::{CompletionEngine, SymbolKind};
use mylist_core::symbols::formula_symbols;

#[test]
fn symbols_include_real_builtins() {
    let symbols = formula_symbols();
    assert!(
        symbols
            .iter()
            .any(|s| s.name == "sum" && s.kind == SymbolKind::Function),
        "sum ต้องมาจาก FunctionRegistry"
    );
    assert!(symbols.iter().any(|s| s.name == "round"));
    assert!(symbols.len() > 20, "ควรมี builtin มากกว่า 20 ตัว");
}

#[test]
fn engine_completes_from_real_registry() {
    let engine = CompletionEngine::new(formula_symbols());
    let hits = engine.candidates("su", 2);
    assert!(hits.iter().any(|s| s.name == "sum"));
}
