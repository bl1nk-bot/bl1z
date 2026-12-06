//! contract: การเลื่อน selection ใน popup (wrap-around)

use mylist_core::complete::cycle_index;

#[test]
fn moves_forward_and_wraps() {
    assert_eq!(cycle_index(0, 3, 1), 1);
    assert_eq!(cycle_index(2, 3, 1), 0);
}

#[test]
fn moves_backward_and_wraps() {
    assert_eq!(cycle_index(0, 3, -1), 2);
    assert_eq!(cycle_index(1, 3, -1), 0);
}

#[test]
fn empty_list_stays_zero() {
    assert_eq!(cycle_index(0, 0, 1), 0);
    assert_eq!(cycle_index(5, 0, -1), 0);
}
