//! contract: ไฟล์ markers.json ที่เสียต้องไม่ถูกกลืนเป็นค่าว่าง และต้องไม่ถูกเขียนทับ

use mylist_core::markers::{MarkerFile, MarkerKind, Markers};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn unique_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("mylist-marker-{name}-{nanos}"));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn missing_file_opens_empty_and_saves() {
    let path = unique_dir("missing").join("markers.json");
    let mut file = MarkerFile::open(&path);
    assert!(file.load_error().is_none());
    assert!(file.store().get("a.md").is_none());

    let mut markers = Markers::default();
    markers.toggle(MarkerKind::Bookmark, 4);
    file.store_mut().set("a.md", markers);
    file.save().expect("save new file");
    assert!(MarkerFile::open(&path)
        .store()
        .get("a.md")
        .expect("saved")
        .is_set(MarkerKind::Bookmark, 4));
}

#[test]
fn broken_file_reports_error_and_is_never_overwritten() {
    let path = unique_dir("broken").join("markers.json");
    let original = b"{ \"files\": { \"a.md\": { broken";
    fs::write(&path, original).expect("write broken file");

    let mut file = MarkerFile::open(&path);
    let error = file.load_error().expect("broken file must report an error");
    assert!(
        error.contains("markers.json"),
        "error names the file: {error}"
    );

    file.store_mut().set("b.md", Markers::default());
    assert!(file.save().is_err(), "saving over a broken file must fail");
    assert_eq!(fs::read(&path).expect("read back"), original);
}

#[test]
fn valid_file_loads_markers() {
    let path = unique_dir("valid").join("markers.json");
    fs::write(
        &path,
        r#"{"files":{"a.md":{"bookmarks":[2],"breakpoints":[]}}}"#,
    )
    .expect("write valid file");
    let file = MarkerFile::open(&path);
    assert!(file.load_error().is_none());
    assert!(file
        .store()
        .get("a.md")
        .expect("a.md")
        .is_set(MarkerKind::Bookmark, 2));
}

// ดาวของไฟล์ต้องอยู่รอดหลังบันทึกและเปิดใหม่ และรายการไฟล์ที่ติดดาวเรียงตาม path
#[test]
fn starred_files_persist_and_are_listed() {
    let path = unique_dir("star").join("markers.json");
    let mut file = MarkerFile::open(&path);
    let mut starred = Markers::default();
    starred.set_starred(true);
    file.store_mut().set("b.md", starred.clone());
    file.store_mut().set("a.md", starred);
    file.store_mut().set("c.md", Markers::default());
    file.save().expect("save");

    let reopened = MarkerFile::open(&path);
    assert!(reopened.store().get("a.md").expect("a.md").is_starred());
    assert_eq!(reopened.store().starred_paths(), vec!["a.md", "b.md"]);
}

// markers.json รุ่นเก่าที่ไม่มีช่อง starred ต้องเปิดได้ (ไม่ติดดาว)
#[test]
fn old_files_without_starred_field_still_load() {
    let path = unique_dir("old").join("markers.json");
    fs::write(
        &path,
        r#"{"files":{"a.md":{"bookmarks":[1],"breakpoints":[]}}}"#,
    )
    .unwrap();
    let file = MarkerFile::open(&path);
    assert!(file.load_error().is_none());
    assert!(!file.store().get("a.md").unwrap().is_starred());
}
