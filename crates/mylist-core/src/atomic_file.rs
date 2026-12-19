//! บันทึกไฟล์แบบ atomic: เขียนไฟล์ชั่วคราวในโฟลเดอร์เดียวกัน sync แล้ว rename ทับ
//!
//! โปรเซสตายหรือไฟดับระหว่างเขียน ไฟล์เดิมยังอยู่ครบ (ไม่เหลือ JSON ครึ่งไฟล์)

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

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
/// `Ok(())` เมื่อไฟล์ใหม่อยู่ที่ `path` แล้ว (symlink = ที่ไฟล์จริงปลายทาง, สิทธิ์ไฟล์เดิมคงไว้);
/// error = ไฟล์เดิมไม่ถูกแตะ และลบไฟล์ชั่วคราวของ call นี้แล้ว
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
    // symlink = เขียนไฟล์จริงปลายทาง (เหมือน fs::write) ไม่ให้ rename ทับตัว symlink
    let target = follow_symlink(path)?;
    let parent = match target.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_owned());
    // สิทธิ์ไฟล์เดิม (เช่น 0600) ต้องอยู่ต่อ ไม่กลับเป็นค่า umask
    let mode = file_mode(&target);
    let (temp, mut file) = create_temp(&parent, &name, next_temp_number)?;
    let result = (|| {
        if let Some(mode) = mode {
            set_file_mode(&file, mode)?;
        }
        write(&mut file)?;
        file.sync_all()?;
        fs::rename(&temp, &target)
    })();
    if let Err(error) = result {
        // ไฟล์ชั่วคราวนี้ call นี้สร้างเองเท่านั้น จึงลบได้โดยไม่ไปโดนของ call อื่น
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    // rename สำเร็จ = ไฟล์ใหม่อยู่ที่ปลายทางแล้ว; sync โฟลเดอร์เป็นแค่ความทนไฟดับ
    // ล้มตรงนี้ไม่ใช่ "บันทึกไม่สำเร็จ" จึงบันทึกลง log แทนคืน error
    if let Err(error) = sync_directory(&parent) {
        crate::log::write(&format!(
            "atomic_file: sync โฟลเดอร์ {} ไม่สำเร็จหลังบันทึก {}: {error}",
            parent.display(),
            target.display()
        ));
    }
    Ok(())
}

/// path จริงที่จะเขียน: symlink ตามไปยังปลายทาง (ปลายทางยังไม่มีได้ เหมือน fs::write)
/// symlink วนกันเกิน 40 ชั้นเป็น error แบบเดียวกับระบบปฏิบัติการ
fn follow_symlink(path: &Path) -> std::io::Result<PathBuf> {
    let mut current = path.to_path_buf();
    for _ in 0..40 {
        match fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => {
                let link = fs::read_link(&current)?;
                current = match current.parent() {
                    Some(parent) if link.is_relative() => parent.join(link),
                    _ => link,
                };
            }
            _ => return Ok(current),
        }
    }
    Err(std::io::Error::other(format!(
        "symlink วนเกิน 40 ชั้น: {}",
        path.display()
    )))
}

/// ลำดับถัดไปที่ไม่ซ้ำกันในโปรเซสนี้ ใช้ต่อท้ายชื่อไฟล์ชั่วคราว
pub(crate) fn next_temp_number() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

/// ชื่อไฟล์ชั่วคราวลำดับที่ `n`: `.<ชื่อ>.<pid>-<n>.tmp`
pub(crate) fn temp_candidate(parent: &Path, name: &str, n: u64) -> PathBuf {
    parent.join(format!(".{name}.{}-{n}.tmp", std::process::id()))
}

/// สร้างไฟล์ชั่วคราวใหม่ในโฟลเดอร์ `parent` ด้วย create_new (ไม่เปิดไฟล์ที่มีอยู่แล้ว)
/// ชื่อชนกับไฟล์ที่มีอยู่ (ของ thread อื่นหรือที่ค้างจากโปรเซสเก่า) = ลองลำดับถัดไป
///
/// # Returns
///
/// path และไฟล์ที่ call นี้สร้างเอง (ลบได้โดยไม่โดนไฟล์ของคนอื่น)
pub(crate) fn create_temp(
    parent: &Path,
    name: &str,
    mut next: impl FnMut() -> u64,
) -> std::io::Result<(PathBuf, File)> {
    let mut last = None;
    for _ in 0..1000 {
        let temp = temp_candidate(parent, name, next());
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => return Ok((temp, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => last = Some(error),
            Err(error) => return Err(error),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("สร้างไฟล์ชั่วคราวไม่ได้")))
}

/// สิทธิ์ของไฟล์ (unix) หรือ None เมื่อไม่มีไฟล์/ไม่ใช่ unix
pub(crate) fn file_mode(path: &Path) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path)
            .ok()
            .map(|meta| meta.permissions().mode())
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

/// ตั้งสิทธิ์ของไฟล์ที่เปิดอยู่ (ไม่มีผลบนระบบที่ไม่ใช่ unix)
pub(crate) fn set_file_mode(file: &File, mode: u32) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(mode))
    }
    #[cfg(not(unix))]
    {
        let _ = (file, mode);
        Ok(())
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    // ชื่อไฟล์ชั่วคราวที่ชนกับไฟล์ที่มีอยู่แล้ว (เช่นของอีก thread) ต้องได้ชื่อใหม่
    // และไฟล์เดิมที่ชนต้องไม่ถูกแตะ (ไม่ถูกเขียนทับหรือลบ)
    #[test]
    fn temp_file_never_takes_an_existing_name() {
        let dir = std::env::temp_dir().join(format!("atomic-temp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let taken = temp_candidate(&dir, "a.json", 7);
        fs::write(&taken, b"other").unwrap();
        let mut numbers = [7, 8].into_iter();
        let (temp, _file) = create_temp(&dir, "a.json", || numbers.next().unwrap()).unwrap();
        assert_eq!(temp, temp_candidate(&dir, "a.json", 8));
        assert_eq!(fs::read(&taken).unwrap(), b"other");
        fs::remove_dir_all(&dir).unwrap();
    }
}
