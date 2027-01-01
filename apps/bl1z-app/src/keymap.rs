//! ผูก keybinding จาก `settings.keymap` (ชื่อ action → action จริง)
//!
//! action ที่ยังไม่มีในระบบจะถูกข้าม; keystroke ที่ parse ไม่ได้ก็ข้าม
//! (ไม่ให้ settings ที่ผิดทำให้แอป panic)

use crate::actions::{
    AcceptCompletion, AcceptOrIndent, AcceptOrNewline, NextBookmark, OpenDaily, PrevBookmark,
    SaveDocument, SelectNext, SelectPrev, ToggleBookmark, ToggleBreakpoint, ToggleFind,
    TogglePreview, ToggleStar, ToggleTable,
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
        ("f9", "toggle_breakpoint", Some("Input")),
        ("ctrl-f2", "toggle_bookmark", Some("Input")),
        ("f2", "next_bookmark", Some("Input")),
        ("shift-f2", "prev_bookmark", Some("Input")),
        ("ctrl-enter", "accept_completion", None),
        ("ctrl-shift-s", "toggle_star", None),
        ("ctrl-t", "toggle_table", Some("Editor")),
        ("ctrl-shift-d", "open_daily", Some("Editor")),
        ("ctrl-f", "toggle_find", Some("Editor")),
        ("ctrl-s", "save_document", Some("Editor")),
        ("ctrl-shift-v", "toggle_preview", Some("Editor")),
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
    if !matches!(
        action,
        "accept_completion"
            | "accept_or_indent"
            | "accept_or_newline"
            | "select_next"
            | "select_prev"
            | "toggle_bookmark"
            | "toggle_breakpoint"
            | "next_bookmark"
            | "prev_bookmark"
            | "toggle_star"
            | "toggle_table"
            | "toggle_find"
            | "save_document"
            | "toggle_preview"
            | "open_daily"
    ) {
        return None;
    }
    // shortcut: GPUI 0.3 ต้องใช้ &'static str — รั่วเฉพาะ action ที่รู้จัก (มีไม่กี่ตัว)
    let keystroke: &'static str = Box::leak(keystroke.to_owned().into_boxed_str());
    if Keystroke::parse(keystroke).is_err() {
        return None;
    }
    match action {
        "accept_completion" => Some(KeyBinding::new(keystroke, AcceptCompletion, context)),
        "accept_or_indent" => Some(KeyBinding::new(keystroke, AcceptOrIndent, context)),
        "accept_or_newline" => Some(KeyBinding::new(keystroke, AcceptOrNewline, context)),
        "select_next" => Some(KeyBinding::new(keystroke, SelectNext, context)),
        "select_prev" => Some(KeyBinding::new(keystroke, SelectPrev, context)),
        "toggle_bookmark" => Some(KeyBinding::new(keystroke, ToggleBookmark, context)),
        "toggle_breakpoint" => Some(KeyBinding::new(keystroke, ToggleBreakpoint, context)),
        "next_bookmark" => Some(KeyBinding::new(keystroke, NextBookmark, context)),
        "prev_bookmark" => Some(KeyBinding::new(keystroke, PrevBookmark, context)),
        "toggle_star" => Some(KeyBinding::new(keystroke, ToggleStar, context)),
        "toggle_table" => Some(KeyBinding::new(keystroke, ToggleTable, context)),
        "toggle_find" => Some(KeyBinding::new(keystroke, ToggleFind, context)),
        "save_document" => Some(KeyBinding::new(keystroke, SaveDocument, context)),
        "open_daily" => Some(KeyBinding::new(keystroke, OpenDaily, context)),
        "toggle_preview" => Some(KeyBinding::new(keystroke, TogglePreview, context)),
        _ => None,
    }
}
