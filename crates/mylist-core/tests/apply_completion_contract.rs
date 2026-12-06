//! contract ของการนำ completion ไปใส่ใน buffer (ระดับ L1: symbol completion)
//!
//! ทุก cursor เป็น char index (ไม่ใช่ byte) เพื่อรองรับภาษาไทย

use mylist_core::complete::apply_completion;

#[test]
fn replaces_prefix_and_moves_cursor() {
    let (text, cursor) = apply_completion("= su", 4, "sum(");
    assert_eq!(text, "= sum(");
    assert_eq!(cursor, 6);
}

#[test]
fn thai_prefix_is_replaced_by_chars_not_bytes() {
    let (text, cursor) = apply_completion("= ราค", 5, "ราคารวม");
    assert_eq!(text, "= ราคารวม");
    assert_eq!(cursor, 9);
}

#[test]
fn tab_tab_chains_prefix_replacement() {
    let (text, cursor) = apply_completion("= su", 4, "sum");
    assert_eq!((text.as_str(), cursor), ("= sum", 5));

    let (text, cursor) = apply_completion(&text, cursor, "sum(");
    assert_eq!((text.as_str(), cursor), ("= sum(", 6));
}

#[test]
fn no_prefix_inserts_at_cursor() {
    let (text, cursor) = apply_completion("= ", 2, "sum(");
    assert_eq!((text.as_str(), cursor), ("= sum(", 6));
}

#[test]
fn applying_same_completion_twice_is_stable() {
    let (text, cursor) = apply_completion("= sum", 5, "sum");
    assert_eq!((text.as_str(), cursor), ("= sum", 5));
}
