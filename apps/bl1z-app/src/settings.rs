//! ตั้งค่าแอปจาก `settings.json` (ไม่ hardcode)
//!
//! ตำแหน่งไฟล์: `$XDG_CONFIG_HOME/mylist/settings.json` หรือ `~/.config/mylist/`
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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorSettings {
    pub autocomplete: bool,
    pub font_size: f32,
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

impl Settings {
    /// `$XDG_CONFIG_HOME/mylist` หรือ `~/.config/mylist`
    pub fn config_dir() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("mylist")
    }

    pub fn path() -> PathBuf {
        Self::config_dir().join("settings.json")
    }

    /// โหลด; ไม่มีไฟล์/ไฟล์เสีย = ใช้ค่าดีฟอลต์โดยไม่เขียนไฟล์
    ///
    /// ค่าดีฟอลต์อยู่ในโค้ด ไม่ต้อง materialize ลง `settings.json`;
    /// ไฟล์เก็บเฉพาะค่าที่ผู้ใช้เปลี่ยน
    pub fn load() -> Self {
        match std::fs::read_to_string(Self::path()) {
            Ok(text) => serde_json::from_str::<Settings>(&text).unwrap_or_default(),
            Err(_) => Settings::default(),
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }

    pub fn is_dark(&self) -> bool {
        self.mode != "light"
    }
}

#[cfg(test)]
mod tests {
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
    fn omitted_scalar_fields_keep_settings_defaults() {
        let settings: Settings =
            serde_json::from_str(r#"{"workspace":{"restore":false}}"#).unwrap();
        assert_eq!(settings.theme, "Default Dark");
        assert_eq!(settings.mode, "dark");
        assert_eq!(settings.locale, "en");
        assert!(!settings.workspace.restore);
    }
}
