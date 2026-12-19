//! จับคู่คีย์ธีม Zed (schema v0.2.0) เป็นคีย์ภายในของไลบรารี UI (ThemeSet)
//!
//! ไฟล์ธีมของแอปเป็นรูปแบบ Zed ล้วน ๆ ที่นี่เป็นแค่ขั้นอ่านก่อนส่งให้ไลบรารี (ธีม VSCode ยังไม่รองรับ)
//! ผลลัพธ์มีรูปร่างตามที่ไลบรารี UI ต้องการ จึงอยู่ฝั่งแอป ไม่ใช่ core
//! สีที่ Zed ไม่มีให้ จะถูกข้าม — ไลบรารี UI คำนวณค่าตั้งต้นให้เอง

use serde_json::{json, Map, Value};

/// คีย์สีของแอป ← คีย์ของ Zed (ลองตามลำดับ ตัวแรกที่มีค่าชนะ)
const COLOR_MAP: &[(&str, &[&str])] = &[
    ("background", &["background", "editor.background"]),
    ("foreground", &["text", "editor.foreground"]),
    ("border", &["border"]),
    ("ring", &["border.focused", "border"]),
    ("input.border", &["border"]),
    (
        "accent.background",
        &["element.hover", "element.background"],
    ),
    ("accent.foreground", &["text"]),
    ("muted.background", &["surface.background"]),
    ("muted.foreground", &["text.muted"]),
    (
        "panel.background",
        &["panel.background", "surface.background"],
    ),
    ("popover.background", &["elevated_surface.background"]),
    ("popover.foreground", &["text"]),
    ("primary.background", &["text.accent", "icon.accent"]),
    ("primary.foreground", &["editor.background", "background"]),
    ("secondary.background", &["element.background"]),
    ("secondary.foreground", &["text"]),
    ("secondary.hover.background", &["element.hover"]),
    ("secondary.active.background", &["element.active"]),
    ("list.background", &["editor.background", "background"]),
    ("list.active.background", &["element.selected"]),
    ("list.hover.background", &["ghost_element.hover"]),
    // พื้นที่ว่างต้องกลับไปใช้สีพื้นหลังหลัก ไม่ใช่สีแปลกปลอม
    (
        "tab_bar.background",
        &["tab_bar.background", "editor.background", "background"],
    ),
    (
        "tab.background",
        &[
            "tab.inactive_background",
            "tab_bar.background",
            "editor.background",
        ],
    ),
    (
        "tab.active.background",
        &["tab.active_background", "editor.background"],
    ),
    ("tab.foreground", &["text.muted"]),
    ("tab.active.foreground", &["text"]),
    ("title_bar.background", &["title_bar.background"]),
    ("status_bar.background", &["status_bar.background"]),
    (
        "sidebar.background",
        &["panel.background", "surface.background"],
    ),
    ("sidebar.border", &["border"]),
    ("sidebar.foreground", &["text"]),
    ("scrollbar.background", &["scrollbar.track.background"]),
    (
        "scrollbar.thumb.background",
        &["scrollbar.thumb.background"],
    ),
    (
        "scrollbar.thumb.hover.background",
        &["scrollbar.thumb.hover_background"],
    ),
    ("drop_target.background", &["drop_target.background"]),
    ("danger.background", &["error"]),
    ("success.background", &["success"]),
    ("warning.background", &["warning"]),
    ("info.background", &["info"]),
    ("link", &["link_text.hover", "text.accent"]),
    ("list.active.border", &["border.selected"]),
    ("title_bar.border", &["border.variant"]),
    ("base.red", &["terminal.ansi.red"]),
    ("base.green", &["terminal.ansi.green"]),
    ("base.blue", &["terminal.ansi.blue"]),
    ("base.yellow", &["terminal.ansi.yellow"]),
    ("base.magenta", &["terminal.ansi.magenta"]),
    ("base.cyan", &["terminal.ansi.cyan"]),
    ("base.red.light", &["terminal.ansi.bright_red"]),
    ("base.green.light", &["terminal.ansi.bright_green"]),
    ("base.blue.light", &["terminal.ansi.bright_blue"]),
    ("base.yellow.light", &["terminal.ansi.bright_yellow"]),
    ("base.magenta.light", &["terminal.ansi.bright_magenta"]),
    ("base.cyan.light", &["terminal.ansi.bright_cyan"]),
];

/// คีย์ของ Zed ที่ส่งผ่านไปส่วน highlight (editor/สถานะ git/syntax) ตรง ๆ
const HIGHLIGHT_KEYS: &[&str] = &[
    "editor.active_line.background",
    "editor.active_line_number",
    "editor.background",
    "editor.foreground",
    "editor.invisible",
    "editor.line_number",
    "syntax",
    "error",
    "error.background",
    "error.border",
    "warning",
    "warning.background",
    "warning.border",
    "info",
    "info.background",
    "info.border",
    "success",
    "success.background",
    "success.border",
    "hint",
    "hint.background",
    "hint.border",
    "conflict",
    "conflict.background",
    "conflict.border",
    "created",
    "created.background",
    "created.border",
    "deleted",
    "deleted.background",
    "deleted.border",
    "modified",
    "modified.background",
    "modified.border",
    "renamed",
    "renamed.background",
    "renamed.border",
    "ignored",
    "ignored.background",
    "ignored.border",
    "hidden",
    "hidden.background",
    "hidden.border",
    "predictive",
    "predictive.background",
    "predictive.border",
    "unreachable",
    "unreachable.background",
    "unreachable.border",
];

/// ไฟล์นี้เป็นธีมของ Zed ไหม (มี `style` + `appearance` ในธีมแรก)
pub fn is_theme_file(v: &Value) -> bool {
    v.get("themes")
        .and_then(Value::as_array)
        .and_then(|t| t.first())
        .is_some_and(|t| t.get("style").is_some() && t.get("appearance").is_some())
}

/// แปลงทั้งไฟล์ (หลายธีมในไฟล์เดียว) เป็นรูปแบบ ThemeSet ของแอป
pub fn to_theme_set(zed: &Value) -> Value {
    let themes: Vec<Value> = zed
        .get("themes")
        .and_then(Value::as_array)
        .map(|list| list.iter().map(convert_theme).collect())
        .unwrap_or_default();
    json!({
        "name": zed.get("name").cloned().unwrap_or(json!("Zed theme")),
        "author": zed.get("author").cloned().unwrap_or(Value::Null),
        "themes": themes,
    })
}

fn convert_theme(theme: &Value) -> Value {
    let empty = Map::new();
    let style = theme
        .get("style")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let text = |key: &str| style.get(key).and_then(Value::as_str);

    let mut colors = Map::new();
    for (target, sources) in COLOR_MAP {
        if let Some(color) = sources.iter().find_map(|k| text(k)) {
            colors.insert((*target).into(), json!(color));
        }
    }
    // Zed ไม่มีคีย์ accent เดี่ยว มีแต่ `accents` (อาร์เรย์) — ใช้สีแรกเป็น primary ถ้ายังไม่มี
    if !colors.contains_key("primary.background") {
        if let Some(color) = style
            .get("accents")
            .and_then(|a| a.get(0))
            .and_then(Value::as_str)
        {
            colors.insert("primary.background".into(), json!(color));
        }
    }
    // เคอร์เซอร์/สีเลือกข้อความ มาจากผู้เล่นคนแรก
    if let Some(player) = style.get("players").and_then(|p| p.get(0)) {
        for (target, field) in [("caret", "cursor"), ("selection.background", "selection")] {
            if let Some(color) = player.get(field).and_then(Value::as_str) {
                colors.insert(target.into(), json!(color));
            }
        }
    }

    let highlight: Map<String, Value> = HIGHLIGHT_KEYS
        .iter()
        .filter_map(|k| {
            style
                .get(*k)
                .filter(|v| !v.is_null())
                .map(|v| ((*k).into(), v.clone()))
        })
        .collect();

    json!({
        "name": theme.get("name").cloned().unwrap_or(json!("Untitled")),
        "mode": theme.get("appearance").cloned().unwrap_or(json!("dark")),
        "colors": colors,
        "highlight": highlight,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({
            "name": "Mine", "author": "me",
            "themes": [{
                "name": "Mine Dark", "appearance": "dark",
                "style": {
                    "background": "#111111ff",
                    "editor.background": "#222222ff",
                    "text": "#eeeeeeff",
                    "tab_bar.background": null,
                    "players": [{"cursor": "#ff0000ff", "selection": "#ff000033"}],
                    "syntax": {"comment": {"color": "#888888ff"}}
                }
            }]
        })
    }

    #[test]
    fn detects_zed_but_not_native() {
        assert!(is_theme_file(&sample()));
        assert!(!is_theme_file(
            &json!({"themes": [{"name": "x", "mode": "dark", "colors": {}}]})
        ));
    }

    #[test]
    fn maps_colors_and_falls_back_to_background() {
        let out = to_theme_set(&sample());
        let colors = &out["themes"][0]["colors"];
        assert_eq!(colors["background"], "#111111ff");
        assert_eq!(colors["foreground"], "#eeeeeeff");
        // tab_bar เป็น null → ต้องใช้สีพื้นหลังหลัก ไม่ใช่ค่าแปลกปลอม
        assert_eq!(colors["tab_bar.background"], "#222222ff");
        assert_eq!(colors["caret"], "#ff0000ff");
        assert_eq!(colors["selection.background"], "#ff000033");
        assert_eq!(out["themes"][0]["mode"], "dark");
    }

    // `background` (พื้นหลังแอป) ต้องชนะ `editor.background` และสี bright/link แยกจาก primary
    #[test]
    fn app_background_beats_editor_and_keeps_bright_and_link() {
        let mut z = sample();
        let style = &mut z["themes"][0]["style"];
        style["background"] = json!("#333333ff");
        style["terminal.ansi.bright_red"] = json!("#ff5555ff");
        style["text.accent"] = json!("#00ff00ff");
        style["link_text.hover"] = json!("#0000ffff");
        let colors = &to_theme_set(&z)["themes"][0]["colors"];
        assert_eq!(colors["background"], "#333333ff");
        assert_eq!(colors["base.red.light"], "#ff5555ff");
        assert_eq!(colors["primary.background"], "#00ff00ff");
        assert_eq!(colors["link"], "#0000ffff");
    }

    #[test]
    fn primary_falls_back_to_first_accent() {
        let mut z = sample();
        z["themes"][0]["style"]["accents"] = json!(["#00ff00ff", "#0000ffff"]);
        assert_eq!(
            to_theme_set(&z)["themes"][0]["colors"]["primary.background"],
            "#00ff00ff"
        );
    }

    #[test]
    fn passes_syntax_through_and_skips_missing() {
        let out = to_theme_set(&sample());
        assert_eq!(
            out["themes"][0]["highlight"]["syntax"]["comment"]["color"],
            "#888888ff"
        );
        assert!(out["themes"][0]["colors"]
            .get("title_bar.background")
            .is_none());
    }
}
