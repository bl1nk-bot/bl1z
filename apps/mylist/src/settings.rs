//! ตั้งค่าแอปจาก `settings.json` (ไม่ hardcode)
//!
//! ตำแหน่งไฟล์: `$XDG_CONFIG_HOME/mylist/settings.json` หรือ `~/.config/mylist/`
//! ถ้าไม่มี จะเขียนค่าเริ่มต้นให้แล้วโหลดกลับ — ธีม/ภาษา/เอดิเตอร์/keymap/
//! workspace ทั้งหมดมาจากไฟล์นี้

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// ชื่อธีมใน registry เช่น "Default Dark", "Tokyo Night"
    pub theme: String,
    /// "dark" หรือ "light"
    pub mode: String,
    /// "en" หรือ "th"
    pub locale: String,
    pub editor: EditorSettings,
    /// keybinding ที่จะผูกตอนบูต (ค่อยผูกจริงเมื่อมี action)
    pub keymap: Vec<KeyBindingSpec>,
    pub workspace: WorkspaceSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorSettings {
    pub autocomplete: bool,
    pub font_size: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyBindingSpec {
    pub keystroke: String,
    pub action: String,
    pub context: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
            keymap: vec![
                KeyBindingSpec {
                    keystroke: "ctrl-enter".into(),
                    action: "accept_completion".into(),
                    context: None,
                },
                KeyBindingSpec {
                    keystroke: "ctrl-shift-s".into(),
                    action: "toggle_star".into(),
                    context: None,
                },
            ],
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

    /// โหลด; เขียนค่าเริ่มต้นเฉพาะเมื่อไฟล์ยังไม่มี (ไฟล์เสียไม่ถูกเขียนทับ)
    pub fn load() -> Self {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str::<Settings>(&text).unwrap_or_default(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let settings = Settings::default();
                let _ = settings.save();
                settings
            }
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
