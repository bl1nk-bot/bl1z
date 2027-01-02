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
    for &(action, keystroke, context) in bl1z_core::app_commands::APP_COMMANDS {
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

/// action ของ command id (ชุดเดียวกับที่ผูกคีย์ลัด) สำหรับ `bl1z command id=`
pub fn action_for(id: &str) -> Option<Box<dyn gpui::Action>> {
    Some(match id {
        "accept_completion" => Box::new(AcceptCompletion),
        "accept_or_indent" => Box::new(AcceptOrIndent),
        "accept_or_newline" => Box::new(AcceptOrNewline),
        "select_next" => Box::new(SelectNext),
        "select_prev" => Box::new(SelectPrev),
        "toggle_bookmark" => Box::new(ToggleBookmark),
        "toggle_breakpoint" => Box::new(ToggleBreakpoint),
        "next_bookmark" => Box::new(NextBookmark),
        "prev_bookmark" => Box::new(PrevBookmark),
        "toggle_star" => Box::new(ToggleStar),
        "toggle_table" => Box::new(ToggleTable),
        "toggle_find" => Box::new(ToggleFind),
        "save_document" => Box::new(SaveDocument),
        "toggle_preview" => Box::new(TogglePreview),
        "open_daily" => Box::new(OpenDaily),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    // ทุก command id ที่ CLI ประกาศต้องรันได้จริง
    #[test]
    fn every_listed_command_has_an_action() {
        for (id, ..) in bl1z_core::app_commands::APP_COMMANDS {
            assert!(super::action_for(id).is_some(), "{id}");
        }
    }
}
