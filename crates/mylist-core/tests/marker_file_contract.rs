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
    file.save_markers("a.md", markers).expect("save new file");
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

    assert!(
        file.save_markers("b.md", Markers::default()).is_err(),
        "saving over a broken file must fail"
    );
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
    file.save_markers("b.md", starred.clone())
        .expect("save b.md");
    file.save_markers("a.md", starred).expect("save a.md");
    file.save_markers("c.md", Markers::default())
        .expect("save c.md");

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
    file.save_markers("b.md", markers)
        .expect("save after the file was fixed");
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
    assert!(
        file.save_markers("a.md", markers).is_err(),
        "file still broken"
    );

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
    // ไฟล์ยังเสีย: บันทึกไม่ได้ แต่ markers ที่ตั้งยังอยู่ในหน่วยความจำรอรวม
    assert!(file.save_markers("a.md", Markers::default()).is_err());
    let mut new_star = Markers::default();
    new_star.set_starred(true);
    assert!(file.save_markers("b.md", new_star.clone()).is_err());
    assert!(file.save_markers("c.md", new_star).is_err());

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

// ตัวแก้ไขถือ markers ของไฟล์ที่เปิดอยู่เป็นสำเนาของตัวเอง: ไฟล์เสียตอนเปิด ผู้ใช้ตั้งบรรทัด 9
// แล้วแก้ไฟล์ให้ถูก (ในไฟล์มีบรรทัด 3) การบันทึกครั้งแรกต้องคืนชุดที่รวมแล้ว (3, 9)
// ให้ตัวแก้ไขเก็บต่อ ครั้งถัดไปที่ตั้งบรรทัด 12 แล้วบันทึก บรรทัด 3 ต้องยังอยู่ในไฟล์
#[test]
fn saving_open_file_markers_hands_back_the_merged_set() {
    let dir = unique_dir("handback");
    let path = dir.join("markers.json");
    fs::write(&path, b"{ broken").expect("write broken file");
    let mut file = MarkerFile::open(&path);
    let mut open = Markers::default();
    open.toggle(MarkerKind::Bookmark, 9);
    fs::write(
        &path,
        r#"{"files":{"a.md":{"bookmarks":[3],"breakpoints":[]}}}"#,
    )
    .expect("user fixes the file");

    open = file.save_markers("a.md", open).expect("first save");
    assert!(
        open.is_set(MarkerKind::Bookmark, 3),
        "merged set handed back"
    );
    open.toggle(MarkerKind::Bookmark, 12);
    file.save_markers("a.md", open).expect("second save");

    let saved = MarkerFile::open(&path)
        .store()
        .get("a.md")
        .cloned()
        .expect("a.md kept");
    assert_eq!(saved.lines(MarkerKind::Bookmark), vec![3, 9, 12]);
}

// ไฟล์เปิดได้ปกติ แต่ระหว่างแอปเปิดอยู่ไฟล์เสีย (โปรแกรมอื่นเขียนพัง): การบันทึกครั้งถัดไป
// ต้องล้มพร้อม error ที่บอกชื่อไฟล์ และไฟล์ที่เสียต้องไม่ถูกเขียนทับ
#[test]
fn file_broken_after_open_is_never_overwritten() {
    let dir = unique_dir("broken-later");
    let path = dir.join("markers.json");
    fs::write(
        &path,
        r#"{"files":{"a.md":{"bookmarks":[2],"breakpoints":[]}}}"#,
    )
    .expect("write valid file");
    let mut file = MarkerFile::open(&path);
    assert!(file.load_error().is_none());

    let broken = b"{ broken by another program";
    fs::write(&path, broken).expect("file breaks while the app runs");
    let error = file
        .save_markers("b.md", Markers::default())
        .expect_err("saving over a file that broke must fail");
    assert!(error.to_string().contains("markers.json"), "{error}");
    assert_eq!(fs::read(&path).expect("read back"), broken);
}

// ไฟล์เสียตอนเปิด ผู้ใช้แก้ให้อ่านได้ (มี bookmark 3) แต่การเขียนครั้งแรกล้ม (ชื่อไฟล์ยาวจน
// ไฟล์ชั่วคราวสร้างไม่ได้): การรวมกับไฟล์ต้องยังค้างอยู่ บันทึกครั้งถัดไปที่ตัวแก้ไขส่งชุดเดิม
// (ไม่มี 3) ต้องยังรวม bookmark 3 เข้ามา ไม่ใช่ทิ้งไป
#[test]
fn recovery_stays_pending_until_a_write_succeeds() {
    let dir = unique_dir("recover-fail");
    // ชื่อ 250 ตัวอ่านได้ แต่ชื่อไฟล์ชั่วคราว (ยาวกว่า 255) สร้างไม่ได้ = เขียนล้มแม้เป็น root
    let path = dir.join(&format!("{}.json", "m".repeat(245)));
    fs::write(&path, b"{ broken").expect("write broken file");
    let mut file = MarkerFile::open(&path);
    fs::write(
        &path,
        r#"{"files":{"a.md":{"bookmarks":[3],"breakpoints":[]}}}"#,
    )
    .expect("user fixes the file");

    let mut open = Markers::default();
    open.toggle(MarkerKind::Bookmark, 9);
    file.save_markers("a.md", open.clone())
        .expect_err("the write must fail");
    assert!(file.load_error().is_some(), "recovery still pending");
    file.save_markers("a.md", open)
        .expect_err("the write still fails");
    let held = file.store().get("a.md").cloned().expect("a.md held");
    assert_eq!(held.lines(MarkerKind::Bookmark), vec![3, 9]);
}

// ไฟล์เปิดได้ปกติ (bookmark 3) ผู้ใช้เอา 3 ออกตอนไฟล์เสียชั่วคราว แล้วไฟล์กลับมาเหมือนเดิม:
// การบันทึกครั้งถัดไปต้องเก็บการเอาออกไว้ ไม่ดึง 3 กลับมาจากไฟล์
#[test]
fn removal_made_while_file_was_broken_is_kept() {
    let dir = unique_dir("broken-removal");
    let path = dir.join("markers.json");
    let original = r#"{"files":{"a.md":{"bookmarks":[3],"breakpoints":[]}}}"#;
    fs::write(&path, original).expect("write valid file");
    let mut file = MarkerFile::open(&path);
    let mut open = file.store().get("a.md").cloned().expect("a.md");
    open.toggle(MarkerKind::Bookmark, 3);

    fs::write(&path, b"{ broken for a moment").expect("file breaks");
    file.save_markers("a.md", open.clone())
        .expect_err("broken file is not overwritten");
    fs::write(&path, original).expect("file comes back");
    file.save_markers("a.md", open)
        .expect("save after it came back");

    let saved = MarkerFile::open(&path)
        .store()
        .get("a.md")
        .cloned()
        .unwrap_or_default();
    assert!(saved.lines(MarkerKind::Bookmark).is_empty(), "{saved:?}");
}
