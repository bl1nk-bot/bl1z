//! contract: เก็บ markers แยกตามไฟล์ + JSON roundtrip

use mylist_core::markers::{MarkerKind, MarkerStore, Markers};

#[test]
fn stores_per_file_and_roundtrips_json() {
    let mut store = MarkerStore::default();
    let mut a = Markers::default();
    a.toggle(MarkerKind::Bookmark, 3);
    a.toggle(MarkerKind::Breakpoint, 7);
    store.set("notes/a.md", a);

    let mut b = Markers::default();
    b.toggle(MarkerKind::Bookmark, 1);
    store.set("notes/b.md", b);

    let json = store.to_json().expect("serialize");
    let back = MarkerStore::from_json(&json).expect("deserialize");

    let a = back.get("notes/a.md").expect("a.md");
    assert!(a.is_set(MarkerKind::Bookmark, 3));
    assert!(a.is_set(MarkerKind::Breakpoint, 7));

    let b = back.get("notes/b.md").expect("b.md");
    assert!(b.is_set(MarkerKind::Bookmark, 1));
    assert!(!b.is_set(MarkerKind::Bookmark, 3));
}

#[test]
fn missing_file_is_none() {
    let store = MarkerStore::default();
    assert!(store.get("nope.md").is_none());
}
