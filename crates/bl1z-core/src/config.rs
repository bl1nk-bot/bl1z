//! ตำแหน่งไฟล์ตั้งค่าของแอป ใช้ร่วมกันระหว่าง GUI และ CLI

use std::path::PathBuf;

/// โฟลเดอร์ตั้งค่าของแอป
///
/// # Arguments
///
/// ไม่มี
///
/// # Returns
///
/// `$XDG_CONFIG_HOME/bl1z` หรือ `~/.config/bl1z`
///
/// # Examples
///
/// ```
/// assert!(bl1z_core::config::config_dir().ends_with("bl1z"));
/// ```
pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        // Windows ไม่มี HOME ใช้ USERPROFILE ไม่ให้การตั้งค่าตกในโฟลเดอร์ปัจจุบัน
        .or_else(|| {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|h| PathBuf::from(h).join(".config"))
        })
        .unwrap_or_else(|| PathBuf::from("."))
        .join("bl1z")
}

/// vault ที่แอปเปิดใช้อยู่ (`workspace.root` ใน `settings.json`)
///
/// # Arguments
///
/// ไม่มี
///
/// # Returns
///
/// `None` เมื่อยังไม่มีไฟล์หรือไม่ได้ตั้งค่า; error เมื่ออ่านไฟล์ไม่ได้หรือ JSON เสีย
///
/// # Examples
///
/// ```no_run
/// let root = bl1z_core::config::workspace_root().unwrap();
/// ```
pub fn workspace_root() -> Result<Option<PathBuf>, String> {
    let path = config_dir().join("settings.json");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
    };
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("invalid {}: {error}", path.display()))?;
    Ok(value["workspace"]["root"].as_str().map(PathBuf::from))
}
