//! ผูก keybinding จาก `settings.keymap` (ชื่อ action → action จริง)
//!
//! action ที่ยังไม่มีในระบบจะถูกข้าม; keystroke ที่ parse ไม่ได้ก็ข้าม
//! (ไม่ให้ settings ที่ผิดทำให้แอป panic)

use crate::actions::{AcceptCompletion, ToggleStar};
use crate::settings::Settings;
use gpui::{App, KeyBinding, Keystroke};

pub fn bind(cx: &mut App, settings: &Settings) {
    let mut bindings = Vec::new();
    for spec in &settings.keymap {
        if Keystroke::parse(&spec.keystroke).is_err() {
            continue;
        }
        let binding = match spec.action.as_str() {
            "accept_completion" => {
                KeyBinding::new(&spec.keystroke, AcceptCompletion, spec.context.as_deref())
            }
            "toggle_star" => KeyBinding::new(&spec.keystroke, ToggleStar, spec.context.as_deref()),
            _ => continue,
        };
        bindings.push(binding);
    }
    if !bindings.is_empty() {
        cx.bind_keys(bindings);
    }
}
