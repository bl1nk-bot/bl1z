//! contract: บันทึกไฟล์แบบ atomic — เขียนลงไฟล์ชั่วคราวในโฟลเดอร์เดียวกันแล้วค่อยสลับเข้าที่

use mylist_core::atomic_file;
use std::io::Write;
use std::path::PathBuf;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "mylist-atomic-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn entries(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// เขียนทับไฟล์เดิมได้เนื้อหาใหม่ทั้งก้อน และไม่เหลือไฟล์ชั่วคราวในโฟลเดอร์
#[test]
fn replace_writes_whole_content_and_leaves_no_temp_file() {
    let dir = temp_dir("ok");
    let path = dir.join("settings.json");
    std::fs::write(&path, "old").unwrap();
    atomic_file::replace(&path, b"{\"theme\":\"new\"}").unwrap();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "{\"theme\":\"new\"}"
    );
    assert_eq!(entries(&dir), ["settings.json"]);
    std::fs::remove_dir_all(dir).unwrap();
}

// การเขียนที่ล้มกลางทาง (เขียนไปครึ่งหนึ่งแล้ว error) ต้องคืน error,
// ไฟล์เดิมยังเหมือนเดิมทุกไบต์ และไม่เหลือไฟล์ชั่วคราว
#[test]
fn interrupted_write_keeps_the_original_file() {
    let dir = temp_dir("cut");
    let path = dir.join("settings.json");
    std::fs::write(&path, "{\"theme\":\"kept\"}").unwrap();
    let result = atomic_file::replace_with(&path, |file| {
        file.write_all(b"{\"theme\":")?;
        Err(std::io::Error::other("power cut"))
    });
    assert!(result.is_err());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "{\"theme\":\"kept\"}"
    );
    assert_eq!(entries(&dir), ["settings.json"]);
    std::fs::remove_dir_all(dir).unwrap();
}

// ไฟล์ที่ยังไม่มีถูกสร้างใหม่ได้ (โฟลเดอร์ต้องมีอยู่แล้ว)
#[test]
fn replace_creates_a_missing_file() {
    let dir = temp_dir("new");
    let path = dir.join("markers.json");
    atomic_file::replace(&path, b"{}").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
    std::fs::remove_dir_all(dir).unwrap();
}
