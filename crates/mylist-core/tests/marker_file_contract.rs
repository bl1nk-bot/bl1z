//! contract: ไฟล์ markers.json ที่เสียต้องไม่ถูกกลืนเป็นค่าว่าง และต้องไม่ถูกเขียนทับ

use mylist_core::markers::{MarkerFile, MarkerKind, Markers};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// โฟลเดอร์ชั่วคราวที่ลบตัวเองเมื่อจบเทสต์ (ไม่ทิ้งขยะไว้ใน temp)
struct TempDir(PathBuf);

impl TempDir {
    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn unique_dir(name: &str) -> TempDir {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("mylist-marker-{name}-{nanos}"));
    fs::create_dir_all(&dir).expect("create temp dir");
    TempDir(dir)
}

#[test]
fn missing_file_opens_empty_and_saves() {
    let dir = unique_dir("missing");
    let path = dir.join("markers.json");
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
    let dir = unique_dir("broken");
    let path = dir.join("markers.json");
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
    let dir = unique_dir("valid");
    let path = dir.join("markers.json");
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
    let dir = unique_dir("star");
    let path = dir.join("markers.json");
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
    let dir = unique_dir("old");
    let path = dir.join("markers.json");
    fs::write(
        &path,
        r#"{"files":{"a.md":{"bookmarks":[1],"breakpoints":[]}}}"#,
    )
    .unwrap();
    let file = MarkerFile::open(&path);
    assert!(file.load_error().is_none());
    assert!(!file.store().get("a.md").unwrap().is_starred());
}

// แก้ไฟล์ที่เสียแล้ว การบันทึกครั้งต่อไปต้องสำเร็จโดยไม่ต้องเปิดแอปใหม่
// และ markers ในไฟล์ที่แก้แล้วต้องยังอยู่ร่วมกับ marker ที่เพิ่งตั้ง
#[test]
fn fixed_file_saves_again_and_keeps_its_markers() {
    let dir = unique_dir("fixed");
    let path = dir.join("markers.json");
    fs::write(&path, b"{ broken").expect("write broken file");
    let mut file = MarkerFile::open(&path);
    assert!(file.load_error().is_some());

    fs::write(
        &path,
        r#"{"files":{"a.md":{"bookmarks":[2],"breakpoints":[]}}}"#,
    )
    .expect("user fixes the file");
    let mut markers = Markers::default();
    markers.toggle(MarkerKind::Bookmark, 7);
    file.store_mut().set("b.md", markers);
    file.save().expect("save after the file was fixed");
    assert!(file.load_error().is_none());

    let reopened = MarkerFile::open(&path);
    let store = reopened.store();
    assert!(store
        .get("a.md")
        .expect("a.md kept")
        .is_set(MarkerKind::Bookmark, 2));
    assert!(store
        .get("b.md")
        .expect("b.md saved")
        .is_set(MarkerKind::Bookmark, 7));
}

// ไฟล์เสียตอนเปิดแอป ผู้ใช้เปิด a.md (แอปบันทึกรายการว่างของ a.md) แล้วตั้ง bookmark บรรทัด 9
// จากนั้นแก้ไฟล์ให้ถูก (ในไฟล์มี bookmark บรรทัด 3 ของ a.md) แล้วบันทึก
// a.md ต้องมีทั้งบรรทัด 3 (ของเดิมในไฟล์) และ 9 (ที่เพิ่งตั้ง) ไม่ใช่ของใหม่ทับของเดิม
#[test]
fn fixed_file_merges_markers_of_the_same_file() {
    let dir = unique_dir("merge");
    let path = dir.join("markers.json");
    fs::write(&path, b"{ broken").expect("write broken file");
    let mut file = MarkerFile::open(&path);
    let mut markers = Markers::default();
    markers.toggle(MarkerKind::Bookmark, 9);
    file.store_mut().set("a.md", markers);

    fs::write(
        &path,
        r#"{"files":{"a.md":{"bookmarks":[3],"breakpoints":[5]}}}"#,
    )
    .expect("user fixes the file");
    file.save().expect("save after the file was fixed");

    let reopened = MarkerFile::open(&path);
    let saved = reopened.store().get("a.md").expect("a.md kept").clone();
    assert!(saved.is_set(MarkerKind::Bookmark, 3));
    assert!(saved.is_set(MarkerKind::Bookmark, 9));
    assert!(saved.is_set(MarkerKind::Breakpoint, 5));
}

// ดาวของไฟล์ก็รวมแบบเดียวกัน: ดาวที่บันทึกไว้ในไฟล์และดาวที่เพิ่งติดตอนไฟล์เสียต้องอยู่ทั้งคู่
#[test]
fn fixed_file_keeps_saved_and_new_stars() {
    let dir = unique_dir("stars");
    let path = dir.join("markers.json");
    fs::write(&path, b"{ broken").expect("write broken file");
    let mut file = MarkerFile::open(&path);
    file.store_mut().set("a.md", Markers::default());
    let mut new_star = Markers::default();
    new_star.set_starred(true);
    file.store_mut().set("b.md", new_star.clone());
    file.store_mut().set("c.md", new_star);

    fs::write(
        &path,
        r#"{"files":{"a.md":{"bookmarks":[],"breakpoints":[],"starred":true},"c.md":{"bookmarks":[],"breakpoints":[]}}}"#,
    )
    .expect("user fixes the file");
    file.save().expect("save after the file was fixed");

    let reopened = MarkerFile::open(&path);
    for name in ["a.md", "b.md", "c.md"] {
        assert!(
            reopened.store().get(name).expect("entry kept").is_starred(),
            "{name} lost its star"
        );
    }
}
