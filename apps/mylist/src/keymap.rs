//! ผูก keybinding จาก `settings.keymap` (ชื่อ action → action จริง)
//!
//! action ที่ยังไม่มีในระบบจะถูกข้าม; keystroke ที่ parse ไม่ได้ก็ข้าม
//! (ไม่ให้ settings ที่ผิดทำให้แอป panic)

use crate::actions::{
    AcceptCompletion, AcceptOrIndent, AcceptOrNewline, SelectNext, SelectPrev, ToggleStar,
};
use crate::settings::Settings;
use gpui::{App, KeyBinding, Keystroke};

pub fn bind(cx: &mut App, settings: &Settings) {
    let mut bindings = Vec::new();

    // ค่าเริ่มต้นของแอป (เพิ่มก่อน เพื่อให้ settings override ได้)
    for (keystroke, action, context) in [
        ("tab", "accept_or_indent", Some("Input")),
        ("enter", "accept_or_newline", Some("Input")),
        ("up", "select_prev", Some("Input")),
        ("down", "select_next", Some("Input")),
        ("ctrl-enter", "accept_completion", None),
    ] {
        if let Some(binding) = binding_for(keystroke, action, context) {
            bindings.push(binding);
        }
    }

    for spec in &settings.keymap {
        if let Some(binding) = binding_for(&spec.keystroke, &spec.action, spec.context.as_deref()) {
            bindings.push(binding);
        }
    }

    if !bindings.is_empty() {
        cx.bind_keys(bindings);
    }
}

fn binding_for(keystroke: &str, action: &str, context: Option<&str>) -> Option<KeyBinding> {
    if Keystroke::parse(keystroke).is_err() {
        return None;
    }
    match action {
        "accept_completion" => Some(KeyBinding::new(keystroke, AcceptCompletion, context)),
        "accept_or_indent" => Some(KeyBinding::new(keystroke, AcceptOrIndent, context)),
        "accept_or_newline" => Some(KeyBinding::new(keystroke, AcceptOrNewline, context)),
        "select_next" => Some(KeyBinding::new(keystroke, SelectNext, context)),
        "select_prev" => Some(KeyBinding::new(keystroke, SelectPrev, context)),
        "toggle_star" => Some(KeyBinding::new(keystroke, ToggleStar, context)),
        _ => None,
    }
}
