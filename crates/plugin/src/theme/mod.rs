//! ปลั๊กอินชนิด `theme`: โฟลเดอร์ที่มี `plugin.yaml` (`kind: theme`) กับไฟล์ธีมรูปแบบ Zed (`.json`)

use std::path::PathBuf;

/// ไฟล์ธีมจากปลั๊กอินธีมที่เปิดใช้อยู่
///
/// # Arguments
///
/// ไม่มี
///
/// # Returns
///
/// (id ของปลั๊กอิน, path ของไฟล์ธีม) เรียงตาม id แล้วตามชื่อไฟล์
///
/// # Examples
///
/// ```
/// let files = plugin::theme::files();
/// assert!(files.iter().all(|(_, path)| path.extension().is_some_and(|e| e == "json")));
/// ```
pub fn files() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for (id, dir) in crate::formula::enabled_of_kind("theme") {
        let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|e| e == "json"))
            .collect();
        found.sort();
        out.extend(found.into_iter().map(|path| (id.clone(), path)));
    }
    out
}
