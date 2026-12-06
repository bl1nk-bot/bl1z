//! contract: keyword/operator ต้องอยู่ใน symbol table และเติมได้จริง

use mylist_core::complete::{CompletionEngine, SymbolKind};
use mylist_core::symbols::formula_symbols;

#[test]
fn symbols_include_keywords_and_operators() {
    let symbols = formula_symbols();
    assert!(
        symbols
            .iter()
            .any(|s| s.name == "==" && s.kind == SymbolKind::Operator),
        "ต้องมี operator =="
    );
    assert!(
        symbols
            .iter()
            .any(|s| s.name == "true" && s.kind == SymbolKind::Keyword),
        "ต้องมี keyword true"
    );
}

#[test]
fn operator_prefix_completes_operator() {
    let engine = CompletionEngine::new(formula_symbols());
    let hits = engine.candidates("a =", 3);
    assert!(hits.iter().any(|s| s.name == "=="));
}

#[test]
fn identifier_completion_still_works() {
    let engine = CompletionEngine::new(formula_symbols());
    let hits = engine.candidates("su", 2);
    assert!(hits.iter().any(|s| s.name == "sum"));
}

#[test]
fn kind_has_short_marker() {
    assert_eq!(SymbolKind::Function.marker(), "fn");
    assert_eq!(SymbolKind::Keyword.marker(), "kw");
    assert_eq!(SymbolKind::Operator.marker(), "op");
    assert_eq!(SymbolKind::Variable.marker(), "var");
}
