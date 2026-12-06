//! contract: word completion จาก buffer ปัจจุบัน (L2)

use mylist_core::complete::{word_candidates, SymbolKind};

#[test]
fn suggests_word_from_buffer_by_prefix() {
    let buffer = "alpha beta alpha gamma alp";
    let hits = word_candidates(buffer, buffer.chars().count(), 5);
    assert!(hits.iter().any(|s| s.name == "alpha"));
    assert!(hits.iter().all(|s| s.kind == SymbolKind::Variable));
}

#[test]
fn ranks_by_frequency() {
    let buffer = "gamma alpha gamma alpha al";
    let hits = word_candidates(buffer, buffer.chars().count(), 5);
    assert_eq!(hits[0].name, "alpha");
}

#[test]
fn supports_thai_words() {
    let buffer = "ราคา ราคา รา";
    let hits = word_candidates(buffer, buffer.chars().count(), 5);
    assert!(hits.iter().any(|s| s.name == "ราคา"));
}

#[test]
fn no_prefix_returns_empty() {
    let buffer = "alpha ";
    assert!(word_candidates(buffer, buffer.chars().count(), 5).is_empty());
}

#[test]
fn respects_limit() {
    let buffer = "alpha apple ant al";
    let hits = word_candidates(buffer, buffer.chars().count(), 1);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].name, "alpha");
}
