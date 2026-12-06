//! Contract tests for the UI-free autocomplete engine.
//!
//! The engine maps `(buffer, cursor_char_index)` to completion candidates drawn
//! from a symbol table (functions + context variables). It must be
//! character-index safe (Thai / multibyte text), match by identifier prefix, and
//! stay free of any UI dependency.

use mylist_core::complete::{CompletionEngine, Symbol, SymbolKind};

fn engine() -> CompletionEngine {
    CompletionEngine::new(vec![
        Symbol::function("sum", "sum(array)"),
        Symbol::function("substring", "substring(text, start, len)"),
        Symbol::function("sort", "sort(array, key)"),
        Symbol::variable("score"),
        Symbol::variable("stock"),
    ])
}

#[test]
fn matches_function_by_prefix() {
    let e = engine();
    // "= su|" -> prefix "su"
    let got: Vec<String> = e
        .candidates("= su", 4)
        .into_iter()
        .map(|c| c.name.clone())
        .collect();
    assert_eq!(got, vec!["substring", "sum"]);
}

#[test]
fn matches_variables_too() {
    let e = engine();
    let got: Vec<String> = e
        .candidates("score + sc", 10)
        .into_iter()
        .map(|c| c.name.clone())
        .collect();
    assert_eq!(got, vec!["score"]);
}

#[test]
fn no_token_after_whitespace_returns_empty() {
    let e = engine();
    assert!(e.candidates("= ", 2).is_empty());
}

#[test]
fn empty_buffer_returns_empty() {
    let e = engine();
    assert!(e.candidates("", 0).is_empty());
}

#[test]
fn cursor_in_middle_of_token_uses_left_prefix() {
    let e = engine();
    // "= sumx" with cursor after "su" (char index 4)
    let got: Vec<String> = e
        .candidates("= sumx", 4)
        .into_iter()
        .map(|c| c.name.clone())
        .collect();
    assert_eq!(got, vec!["substring", "sum"]);
}

#[test]
fn multibyte_text_before_token_is_character_index_safe() {
    let e = engine();
    // "สวัสดี su" — cursor is a CHARACTER index, not a byte offset.
    let buffer = "สวัสดี su";
    let cursor = buffer.chars().count();
    let got: Vec<String> = e
        .candidates(buffer, cursor)
        .into_iter()
        .map(|c| c.name.clone())
        .collect();
    assert_eq!(got, vec!["substring", "sum"]);
}

#[test]
fn thai_identifier_without_symbol_match_returns_empty() {
    let e = engine();
    let buffer = "สวัสดี";
    let cursor = buffer.chars().count();
    assert!(e.candidates(buffer, cursor).is_empty());
}

#[test]
fn unicode_identifier_completes() {
    // The formula lexer accepts Unicode identifiers, so completion must too.
    let e = CompletionEngine::new(vec![
        Symbol::variable("ราคา"),
        Symbol::function("รวม", "รวม(a)"),
    ]);
    let buffer = "= ราคา";
    let cursor = buffer.chars().count();
    let got: Vec<String> = e
        .candidates(buffer, cursor)
        .into_iter()
        .map(|c| c.name.clone())
        .collect();
    assert_eq!(got, vec!["ราคา"]);
}

#[test]
fn candidates_are_sorted_alphabetically_and_carry_kind() {
    let e = engine();
    let got: Vec<&Symbol> = e.candidates("s", 1);
    let names: Vec<&str> = got.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["score", "sort", "stock", "substring", "sum"]);
    assert_eq!(got[0].kind, SymbolKind::Variable);
}

#[test]
fn cursor_past_end_is_clamped() {
    let e = engine();
    let got: Vec<String> = e
        .candidates("= su", 999)
        .into_iter()
        .map(|c| c.name.clone())
        .collect();
    assert_eq!(got, vec!["substring", "sum"]);
}

#[test]
fn function_candidate_keeps_function_kind() {
    let e = CompletionEngine::new(vec![
        Symbol::function("sum", "sum(x)"),
        Symbol::variable("summary"),
    ]);
    let cands = e.candidates("su", 2);
    let sum = cands.iter().find(|s| s.name == "sum").expect("sum");
    assert_eq!(sum.kind, SymbolKind::Function);
}
