//! บันทึกไฟล์แบบ atomic: เขียนไฟล์ชั่วคราวในโฟลเดอร์เดียวกัน sync แล้ว rename ทับ
//!
//! โปรเซสตายหรือไฟดับระหว่างเขียน ไฟล์เดิมยังอยู่ครบ (ไม่เหลือ JSON ครึ่งไฟล์)

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// เขียนทับ `path` ด้วย `bytes` แบบ atomic
///
/// # Arguments
///
/// * `path` - ไฟล์ปลายทาง (โฟลเดอร์ต้องมีอยู่แล้ว)
/// * `bytes` - เนื้อหาใหม่ทั้งไฟล์
///
/// # Returns
///
/// `Ok(())` เมื่อไฟล์ใหม่อยู่ที่ `path` แล้ว; error = ไฟล์เดิมไม่ถูกแตะ
///
/// # Examples
///
/// ```
/// let dir = std::env::temp_dir().join(format!("atomic-doc-{}", std::process::id()));
/// std::fs::create_dir_all(&dir).unwrap();
/// let path = dir.join("a.json");
/// mylist_core::atomic_file::replace(&path, b"{}").unwrap();
/// assert_eq!(std::fs::read(&path).unwrap(), b"{}");
/// std::fs::remove_dir_all(dir).unwrap();
/// ```
pub fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    replace_with(path, |file| file.write_all(bytes))
}

/// เขียนทับ `path` แบบ atomic โดยให้ `write` เขียนลงไฟล์ชั่วคราว
///
/// # Arguments
///
/// * `path` - ไฟล์ปลายทาง (โฟลเดอร์ต้องมีอยู่แล้ว)
/// * `write` - เขียนเนื้อหาลงไฟล์ชั่วคราว คืน error = ยกเลิกทั้งหมด
///
/// # Returns
///
/// `Ok(())` เมื่อไฟล์ใหม่อยู่ที่ `path` แล้ว; error = ไฟล์เดิมไม่ถูกแตะ และลบไฟล์ชั่วคราวแล้ว
///
/// # Examples
///
/// ```
/// use std::io::Write;
/// let dir = std::env::temp_dir().join(format!("atomic-with-doc-{}", std::process::id()));
/// std::fs::create_dir_all(&dir).unwrap();
/// let path = dir.join("a.txt");
/// mylist_core::atomic_file::replace_with(&path, |file| file.write_all(b"hi")).unwrap();
/// assert_eq!(std::fs::read(&path).unwrap(), b"hi");
/// std::fs::remove_dir_all(dir).unwrap();
/// ```
pub fn replace_with(
    path: &Path,
    write: impl FnOnce(&mut File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let temp = temp_path(parent, path);
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        write(&mut file)?;
        file.sync_all()?;
        fs::rename(&temp, path)?;
        sync_directory(parent)
    })();
    if result.is_err() {
        // ไฟล์ชั่วคราวอาจไม่ถูกสร้าง (เปิดไม่ได้) หรือถูก rename ไปแล้ว: ไม่มีให้ลบไม่ใช่ error
        let _ = fs::remove_file(&temp);
    }
    result
}

/// ชื่อไฟล์ชั่วคราวที่ไม่ชนกัน: `.<ชื่อ>.<pid>-<เวลา>.tmp`
fn temp_path(parent: &Path, path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_owned());
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    parent.join(format!(".{name}.{}-{stamp}.tmp", std::process::id()))
}

/// sync รายการในโฟลเดอร์ลงดิสก์ (ให้ rename อยู่รอดไฟดับ) ไม่มีผลบนระบบที่ไม่ใช่ unix
#[cfg(unix)]
pub(crate) fn sync_directory(path: &Path) -> std::io::Result<()> {
    File::open(path)?.sync_all()
}

/// sync รายการในโฟลเดอร์ลงดิสก์ (ให้ rename อยู่รอดไฟดับ) ไม่มีผลบนระบบที่ไม่ใช่ unix
#[cfg(not(unix))]
pub(crate) fn sync_directory(_path: &Path) -> std::io::Result<()> {
    Ok(())
}
