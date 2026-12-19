//! หาไฟล์จริงของ embed/รูปที่อ้างใน property หรือโน้ต (ไม่ผูก GPUI)
//!
//! ลำดับแบบ Obsidian: path สัมพัทธ์จาก vault ก่อน แล้วค่อยหาตามชื่อไฟล์ทั้ง vault
//! path ที่ออกนอก vault (`..`, absolute) ไม่ถูก resolve

use std::fs;
use std::path::{Component, Path, PathBuf};

/// หาไฟล์ของ `href` ภายใน vault `root`
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault
/// * `href` - ค่าที่ได้จาก [`crate::DisplayValue::Image`] เช่น `attachments/cover.png` หรือ `cover.png`
///
/// # Returns
///
/// path ของไฟล์ หรือ `None` เมื่อไม่พบหรือ `href` พยายามออกนอก vault
///
/// # Examples
///
/// ```
/// let root = std::env::temp_dir();
/// assert_eq!(base_view::asset::resolve_asset(&root, "../x.png"), None);
/// ```
pub fn resolve_asset(root: &Path, href: &str) -> Option<PathBuf> {
    let relative = Path::new(href);
    if relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return None;
    }
    let direct = root.join(relative);
    if direct.is_file() {
        return Some(direct);
    }
    // ชื่อไฟล์อย่างเดียว (wikilink `[[cover.png]]`) หาทั้ง vault ตามลำดับชื่อเพื่อผลคงที่
    let name = relative.file_name()?;
    if relative.components().count() != 1 {
        return None;
    }
    find_by_name(root, name)
}

fn find_by_name(dir: &Path, name: &std::ffi::OsStr) -> Option<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    entries.sort();
    // ไม่ตาม symlink ของโฟลเดอร์ กันวนซ้ำและกันหลุดออกนอก vault
    let (dirs, files): (Vec<PathBuf>, Vec<PathBuf>) = entries
        .into_iter()
        .partition(|path| fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_dir()));
    if let Some(found) = files
        .into_iter()
        .find(|path| path.file_name() == Some(name))
    {
        return Some(found);
    }
    dirs.iter().find_map(|sub| find_by_name(sub, name))
}
