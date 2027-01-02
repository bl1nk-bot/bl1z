//! การกู้คืนข้อมูลในเครื่อง: สำเนาเนื้อหาเดิมก่อนถูกเขียนทับ
//!
//! เก็บที่ `<vault>/.bl1z/history/<path>.d/<เวลา ms>` เวอร์ชัน 1 = ใหม่สุด

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// shortcut: เก็บ 50 เวอร์ชันต่อไฟล์แบบสำเนาเต็ม ต้องเก็บแบบ delta เมื่อไฟล์ใหญ่ทำให้ vault บวม
const KEEP: usize = 50;

fn dir_of(root: &Path, relative: &Path) -> PathBuf {
    let mut name = root.join(".bl1z/history").join(relative).into_os_string();
    name.push(".d");
    PathBuf::from(name)
}

fn stamp(path: &Path) -> Option<u128> {
    path.file_name()?.to_str()?.parse().ok()
}

/// เวอร์ชันของไฟล์ ใหม่สุดก่อน
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
/// * `relative` - path ของไฟล์จากราก vault
///
/// # Returns
///
/// (เวลาเป็น ms ตั้งแต่ 1970, path ของสำเนา)
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// assert!(bl1z_core::history::versions(dir.path(), "a.md".as_ref()).is_empty());
/// ```
pub fn versions(root: &Path, relative: &Path) -> Vec<(u128, PathBuf)> {
    let mut found: Vec<_> = std::fs::read_dir(dir_of(root, relative))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((stamp(&e.path())?, e.path())))
        .collect();
    found.sort_by(|a, b| b.cmp(a));
    found
}

/// เก็บ `old` เป็นเวอร์ชันใหม่
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
/// * `relative` - path ของไฟล์จากราก vault
/// * `old` - เนื้อหาก่อนถูกเขียนทับ
/// * `min_age` - ข้ามเมื่อเวอร์ชันล่าสุดใหม่กว่านี้ (ใช้กับ autosave)
///
/// # Returns
///
/// `Ok(())` หรือ error ของระบบไฟล์
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// let dir = tempfile::tempdir().unwrap();
/// let file = std::path::Path::new("a.md");
/// bl1z_core::history::record(dir.path(), file, b"one", Duration::ZERO).unwrap();
/// bl1z_core::history::record(dir.path(), file, b"two", Duration::from_secs(60)).unwrap();
/// assert_eq!(bl1z_core::history::versions(dir.path(), file).len(), 1);
/// ```
pub fn record(root: &Path, relative: &Path, old: &[u8], min_age: Duration) -> std::io::Result<()> {
    let existing = versions(root, relative);
    let mut now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    if let Some((latest, path)) = existing.first() {
        if now.saturating_sub(*latest) < min_age.as_millis() || std::fs::read(path)? == old {
            return Ok(());
        }
        // สองการเขียนใน ms เดียวกันต้องไม่ทับกัน
        now = now.max(latest + 1);
    }
    let dir = dir_of(root, relative);
    std::fs::create_dir_all(&dir)?;
    crate::atomic_file::replace(&dir.join(now.to_string()), old)?;
    for (_, path) in existing.into_iter().skip(KEEP - 1) {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

/// ย้ายประวัติตามไฟล์ที่ถูกเปลี่ยนชื่อ
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
/// * `from` - path เดิม
/// * `to` - path ใหม่
///
/// # Returns
///
/// `Ok(())` รวมถึงกรณีไม่มีประวัติ
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// bl1z_core::history::rename(dir.path(), "a.md".as_ref(), "b.md".as_ref()).unwrap();
/// ```
pub fn rename(root: &Path, from: &Path, to: &Path) -> std::io::Result<()> {
    let (from, to) = (dir_of(root, from), dir_of(root, to));
    if !from.is_dir() || to.exists() {
        return Ok(());
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(from, to)
}

/// ไฟล์ทั้งหมดที่มีประวัติ
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
///
/// # Returns
///
/// path สัมพัทธ์จากราก vault เรียงตามชื่อ
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// assert!(bl1z_core::history::files(dir.path()).is_empty());
/// ```
pub fn files(root: &Path) -> Vec<PathBuf> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            match path
                .strip_prefix(base)
                .ok()
                .and_then(|p| p.to_str()?.strip_suffix(".d"))
            {
                Some(file) => out.push(PathBuf::from(file)),
                None => walk(base, &path, out),
            }
        }
    }
    let base = root.join(".bl1z/history");
    let mut out = Vec::new();
    walk(&base, &base, &mut out);
    out.sort();
    out
}
