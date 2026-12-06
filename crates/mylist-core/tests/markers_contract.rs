//! contract: line markers (bookmark / breakpoint) + navigation

use mylist_core::markers::{MarkerKind, Markers};

#[test]
fn toggle_adds_and_removes() {
    let mut markers = Markers::default();
    assert!(markers.toggle(MarkerKind::Bookmark, 3));
    assert!(markers.is_set(MarkerKind::Bookmark, 3));
    assert!(!markers.toggle(MarkerKind::Bookmark, 3));
    assert!(!markers.is_set(MarkerKind::Bookmark, 3));
}

#[test]
fn kinds_are_independent() {
    let mut markers = Markers::default();
    markers.toggle(MarkerKind::Bookmark, 3);
    markers.toggle(MarkerKind::Breakpoint, 3);
    assert!(markers.is_set(MarkerKind::Bookmark, 3));
    assert!(markers.is_set(MarkerKind::Breakpoint, 3));
    markers.toggle(MarkerKind::Bookmark, 3);
    assert!(markers.is_set(MarkerKind::Breakpoint, 3));
}

#[test]
fn next_wraps_around() {
    let mut markers = Markers::default();
    markers.toggle(MarkerKind::Bookmark, 3);
    markers.toggle(MarkerKind::Bookmark, 10);
    assert_eq!(markers.next(MarkerKind::Bookmark, 3), Some(10));
    assert_eq!(markers.next(MarkerKind::Bookmark, 10), Some(3));
}

#[test]
fn prev_wraps_around() {
    let mut markers = Markers::default();
    markers.toggle(MarkerKind::Bookmark, 3);
    markers.toggle(MarkerKind::Bookmark, 10);
    assert_eq!(markers.prev(MarkerKind::Bookmark, 10), Some(3));
    assert_eq!(markers.prev(MarkerKind::Bookmark, 3), Some(10));
}

#[test]
fn empty_has_no_navigation() {
    let markers = Markers::default();
    assert_eq!(markers.next(MarkerKind::Breakpoint, 0), None);
    assert_eq!(markers.prev(MarkerKind::Breakpoint, 0), None);
}
