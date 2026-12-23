//! contract: บันทึกไฟล์แบบ atomic — เขียนลงไฟล์ชั่วคราวในโฟลเดอร์เดียวกันแล้วค่อยสลับเข้าที่
//! ไม่เปลี่ยนสิทธิ์ไฟล์ ไม่ทำลาย symlink และไม่ทิ้งไฟล์ชั่วคราว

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

// settings.json ที่ผู้ใช้ตั้งสิทธิ์ 0600 ไว้ ต้องยังเป็น 0600 หลังบันทึก (ไม่กลับเป็นค่า umask)
#[cfg(unix)]
#[test]
fn replace_keeps_the_file_mode() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir("mode");
    let path = dir.join("settings.json");
    std::fs::write(&path, b"old").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    atomic_file::replace(&path, b"new").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"new");
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(mode, 0o600);
}

// settings.json ที่เป็น symlink ไปไฟล์จริงที่อื่น: บันทึกแล้วต้องยังเป็น symlink
// และเนื้อหาใหม่อยู่ในไฟล์จริงปลายทาง (เหมือน fs::write เดิม)
#[cfg(unix)]
#[test]
fn replace_writes_through_a_symlink() {
    let dir = temp_dir("link");
    let real = dir.join("dotfiles-settings.json");
    std::fs::write(&real, b"old").unwrap();
    let link = dir.join("settings.json");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    atomic_file::replace(&link, b"new").unwrap();
    let still_link = std::fs::symlink_metadata(&link)
        .unwrap()
        .file_type()
        .is_symlink();
    let content = std::fs::read(&real).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(still_link);
    assert_eq!(content, b"new");
}

// บันทึกไฟล์เดียวกันพร้อมกันหลาย thread: ทุกครั้งสำเร็จ ไม่มีไฟล์ชั่วคราวค้าง
// และเนื้อหาสุดท้ายเป็นของครั้งใดครั้งหนึ่งครบทั้งไฟล์
#[test]
fn concurrent_replaces_all_succeed_without_leftovers() {
    let dir = temp_dir("race");
    let path = dir.join("markers.json");
    let threads: Vec<_> = (0..8)
        .map(|t| {
            let path = path.clone();
            std::thread::spawn(move || {
                for i in 0..50 {
                    atomic_file::replace(&path, format!("{t}-{i}").as_bytes()).expect("replace");
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    let names = entries(&dir);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(names, ["markers.json"]);
    // เนื้อหาสุดท้ายต้องเป็นของการเขียนครั้งใดครั้งหนึ่งครบทั้งก้อน ไม่ปนกัน
    assert!(
        (0..8).any(|t| (0..50).any(|i| text == format!("{t}-{i}"))),
        "{text}"
    );
}

// ชื่อไฟล์ 250 ตัวอักษร (ระบบไฟล์รับได้ถึง 255): บันทึกต้องสำเร็จเหมือน fs::write
// ไม่ใช่ล้มเพราะชื่อไฟล์ชั่วคราวยาวเกิน
#[test]
fn replace_accepts_a_long_file_name() {
    let dir = temp_dir("long-name");
    let path = dir.join(format!("{}.json", "m".repeat(245)));
    atomic_file::replace(&path, b"ok").unwrap();
    let content = std::fs::read(&path).unwrap();
    let names = entries(&dir);
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(content, b"ok");
    assert_eq!(names.len(), 1, "{names:?}");
}

// symlink ต่อกัน 40 ชั้นพอดี (ระบบปฏิบัติการตามได้ 40 ชั้น): บันทึกต้องเขียนไฟล์จริงปลายทาง
// ไม่ใช่รายงานว่าวนเกิน
#[cfg(unix)]
#[test]
fn replace_follows_a_chain_of_forty_symlinks() {
    let dir = temp_dir("forty-links");
    let real = dir.join("real.json");
    std::fs::write(&real, b"old").unwrap();
    let mut target = real.clone();
    for n in 0..40 {
        let link = dir.join(format!("link-{n}"));
        std::os::unix::fs::symlink(&target, &link).unwrap();
        target = link;
    }
    let result = atomic_file::replace(&target, b"new");
    let content = std::fs::read(&real).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    result.unwrap();
    assert_eq!(content, b"new");
}
