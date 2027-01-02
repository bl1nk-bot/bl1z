//! ID คำสั่งของแอปและคีย์ลัดเริ่มต้น — แหล่งเดียวของ keymap และ `bl1z commands`/`hotkeys`

/// (id, คีย์ลัดเริ่มต้น, context ของคีย์ลัด)
pub const APP_COMMANDS: &[(&str, &str, Option<&str>)] = &[
    ("accept_or_indent", "tab", Some("Input")),
    ("accept_or_newline", "enter", Some("Input")),
    ("select_prev", "up", Some("Input")),
    ("select_next", "down", Some("Input")),
    ("toggle_breakpoint", "f9", Some("Input")),
    ("toggle_bookmark", "ctrl-f2", Some("Input")),
    ("next_bookmark", "f2", Some("Input")),
    ("prev_bookmark", "shift-f2", Some("Input")),
    ("accept_completion", "ctrl-enter", None),
    ("toggle_star", "ctrl-shift-s", None),
    ("toggle_table", "ctrl-t", Some("Editor")),
    ("open_daily", "ctrl-shift-d", Some("Editor")),
    ("toggle_find", "ctrl-f", Some("Editor")),
    ("save_document", "ctrl-s", Some("Editor")),
    ("toggle_preview", "ctrl-shift-v", Some("Editor")),
];
