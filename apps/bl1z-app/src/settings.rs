//! ตั้งค่าแอปจาก `settings.json` (ไม่ hardcode)
//!
//! ตำแหน่งไฟล์: `$XDG_CONFIG_HOME/bl1z/settings.json` หรือ `~/.config/bl1z/`
//! ไฟล์เก็บเฉพาะค่าที่ผู้ใช้เปลี่ยน; ค่าดีฟอลต์อยู่ในโค้ด (ไม่มีไฟล์ = ใช้ดีฟอลต์)

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// ชื่อธีมใน registry เช่น "Default Dark", "Tokyo Night"
    #[serde(skip_serializing_if = "is_default_theme")]
    pub theme: String,
    /// "dark" หรือ "light"
    #[serde(skip_serializing_if = "is_default_mode")]
    pub mode: String,
    /// "en" หรือ "th"
    #[serde(skip_serializing_if = "is_default_locale")]
    pub locale: String,
    #[serde(default, skip_serializing_if = "is_default_editor")]
    pub editor: EditorSettings,
    /// keybinding ที่ผู้ใช้ override (ค่าเริ่มต้นของแอปผูกใน keymap.rs)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keymap: Vec<KeyBindingSpec>,
    #[serde(default, skip_serializing_if = "is_default_workspace")]
    pub workspace: WorkspaceSettings,
    /// ฟอนต์ที่แอปใช้ (ค่าตั้ง — ไม่ hardcode ในโค้ดวิดเจ็ต)
    #[serde(default, skip_serializing_if = "is_default_fonts")]
    pub fonts: FontSettings,
    /// รูปแบบไอคอน UI (ไอคอนหลักไม่สนใจค่านี้ — outline เสมอ)
    #[serde(default, skip_serializing_if = "is_default_icons")]
    pub icons: IconSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorSettings {
    pub autocomplete: bool,
    pub font_size: f32,
}

/// นโยบายรูปแบบไอคอน UI — มีผลกับไอคอนที่ไม่ใช่ "ไอคอนหลัก" เท่านั้น
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconStyleSetting {
    /// ตามสถานะ: ปิด = outline, เลือก/เปิดอยู่ = filled
    #[default]
    Auto,
    /// เส้นทั้งหมด
    Outline,
    /// ทึบทั้งหมด (ยกเว้นไอคอนหลัก)
    Filled,
}

/// ค่าตั้งไอคอน
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IconSettings {
    pub style: IconStyleSetting,
}

/// บทบาทของฟอนต์ในแอป — ค่าเริ่มต้นคือฟอนต์ที่ฝังมากับไบนารี
///
/// `ui` = chrome ทั้งแอป, `editor` = เนื้อหาโน้ต, `mono` = โค้ด/ตารางที่ต้องกว้างเท่ากัน
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FontSettings {
    pub ui: String,
    pub editor: String,
    pub mono: String,
}

impl Default for FontSettings {
    fn default() -> Self {
        Self {
            ui: "Geist".into(),
            editor: "Geist".into(),
            mono: "Geist Mono".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyBindingSpec {
    pub keystroke: String,
    pub action: String,
    pub context: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceSettings {
    pub restore: bool,
    /// โฟลเดอร์ vault ที่ Search/Table ใช้อ่าน (relative/absolute); None = ปิด search
    pub root: Option<String>,
    /// ไฟล์ตาราง (.base/.csv/.tsv) relative จาก `root`; None = ไม่มีตาราง
    pub table: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "Default Dark".into(),
            mode: "dark".into(),
            locale: "en".into(),
            editor: EditorSettings::default(),
            keymap: Vec::new(),
            workspace: WorkspaceSettings::default(),
            fonts: FontSettings::default(),
            icons: IconSettings::default(),
        }
    }
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            autocomplete: true,
            font_size: 14.0,
        }
    }
}

impl Default for WorkspaceSettings {
    fn default() -> Self {
        Self {
            restore: true,
            root: None,
            table: None,
        }
    }
}

fn is_default_theme(value: &String) -> bool {
    value == "Default Dark"
}

fn is_default_mode(value: &String) -> bool {
    value == "dark"
}

fn is_default_locale(value: &String) -> bool {
    value == "en"
}

fn is_default_editor(value: &EditorSettings) -> bool {
    *value == EditorSettings::default()
}

fn is_default_workspace(value: &WorkspaceSettings) -> bool {
    *value == WorkspaceSettings::default()
}

fn is_default_fonts(value: &FontSettings) -> bool {
    *value == FontSettings::default()
}

fn is_default_icons(value: &IconSettings) -> bool {
    *value == IconSettings::default()
}

fn adopt_legacy_dir(base: &std::path::Path) -> std::io::Result<bool> {
    let legacy = base.join("mylist");
    let current = base.join("bl1z");
    if !legacy.is_dir() || std::fs::symlink_metadata(&current).is_ok() {
        return Ok(false);
    }
    std::fs::rename(&legacy, &current)?;
    Ok(true)
}

fn config_base() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|h| PathBuf::from(h).join(".config"))
        })
        .unwrap_or_else(|| PathBuf::from("."))
}

impl Settings {
    /// `$XDG_CONFIG_HOME/bl1z` หรือ `~/.config/bl1z` (แหล่งเดียว)
    pub fn config_dir() -> PathBuf {
        bl1z_core::config::config_dir()
    }

    /// ย้ายโฟลเดอร์ตั้งค่าเดิม `mylist` เป็น `bl1z` ครั้งเดียวตอนเริ่มแอป; คืน true ถ้าย้ายแล้ว
    pub fn adopt_legacy_config_dir() -> std::io::Result<bool> {
        adopt_legacy_dir(&config_base())
    }

    pub fn path() -> PathBuf {
        Self::config_dir().join("settings.json")
    }

    /// โหลด; ไม่มีไฟล์ = ใช้ค่าดีฟอลต์ (ไม่เขียนไฟล์)
    ///
    /// ไฟล์ที่ **อ่านไม่ได้หรือ JSON เสีย = error** ไม่ใช่ค่าดีฟอลต์เงียบ ๆ —
    /// ผู้ใช้ต้องรู้ว่าตั้งค่าถูกเพิกเฉย เพราะอ่านไม่ออก
    pub fn load() -> Result<Self, SettingsError> {
        let path = Self::path();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Settings::default());
            }
            Err(error) => return Err(SettingsError::Read { path, error }),
        };
        serde_json::from_str(&text).map_err(|error| SettingsError::Parse {
            path,
            line: error.line(),
            message: error.to_string(),
        })
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        // atomic: ปิดแอปหรือไฟดับกลางการเขียนต้องไม่ทิ้ง settings.json ครึ่งไฟล์ (issue 89)
        bl1z_core::atomic_file::replace(&path, text.as_bytes())
    }

    pub fn is_dark(&self) -> bool {
        self.mode != "light"
    }
}

/// อ่าน/แปลง settings.json ไม่ได้ — ต้องรายงานพร้อม path และบรรทัด
#[derive(Debug)]
pub enum SettingsError {
    Read {
        path: PathBuf,
        error: std::io::Error,
    },
    Parse {
        path: PathBuf,
        line: usize,
        message: String,
    },
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read { path, error } => {
                write!(formatter, "อ่าน settings ไม่ได้: {} ({error})", path.display())
            }
            Self::Parse {
                path,
                line,
                message,
            } => write!(
                formatter,
                "settings.json ผิดรูปแบบที่ {} บรรทัด {line}: {message}",
                path.display()
            ),
        }
    }
}

impl std::error::Error for SettingsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { error, .. } => Some(error),
            Self::Parse { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn legacy_config_folder_moves_once_to_bl1z() {
        let base = std::env::temp_dir().join(format!("bl1z-adopt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("mylist")).unwrap();
        std::fs::write(base.join("mylist/settings.json"), "{}").unwrap();

        assert!(super::adopt_legacy_dir(&base).unwrap());
        assert!(!base.join("mylist").exists());
        assert_eq!(
            std::fs::read_to_string(base.join("bl1z/settings.json")).unwrap(),
            "{}"
        );
        assert!(!super::adopt_legacy_dir(&base).unwrap());
        let _ = std::fs::remove_dir_all(&base);
    }

    use super::*;

    #[test]
    fn default_settings_serialize_to_an_empty_object() {
        let json = serde_json::to_string(&Settings::default()).unwrap();
        assert_eq!(json, "{}");
    }

    #[test]
    fn only_changed_values_are_serialized() {
        let settings = Settings {
            theme: "Tokyo Night".into(),
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(json, r#"{"theme":"Tokyo Night"}"#);
    }

    #[test]
    fn malformed_settings_file_is_an_error_not_a_silent_default() {
        let dir = std::env::temp_dir().join(format!("bl1z-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bl1z")).unwrap();
        std::fs::write(dir.join("bl1z/settings.json"), "{ not json").unwrap();
        // FIXME: Audit that the environment access only happens in single-threaded code.
        unsafe { std::env::set_var("XDG_CONFIG_HOME", &dir) };

        let result = Settings::load();
        // FIXME: Audit that the environment access only happens in single-threaded code.
        unsafe { std::env::remove_var("XDG_CONFIG_HOME") };
        let _ = std::fs::remove_dir_all(&dir);

        assert!(matches!(result, Err(SettingsError::Parse { .. })));
    }

    #[test]
    fn omitted_scalar_fields_keep_settings_defaults() {
        let settings: Settings =
            serde_json::from_str(r#"{"workspace":{"restore":false}}"#).unwrap();
        assert_eq!(settings.theme, "Default Dark");
        assert_eq!(settings.mode, "dark");
        assert_eq!(settings.locale, "en");
        assert!(!settings.workspace.restore);
    }
}
