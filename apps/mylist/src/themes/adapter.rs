//! จับคู่คีย์ธีม Zed (schema v0.2.0) เป็นคีย์ภายในของไลบรารี UI (ThemeSet)
//!
//! ไฟล์ธีมของแอปเป็นรูปแบบ Zed ล้วน ๆ ที่นี่เป็นแค่ขั้นอ่านก่อนส่งให้ไลบรารี (ธีม VSCode ยังไม่รองรับ)
//! ผลลัพธ์มีรูปร่างตามที่ไลบรารี UI ต้องการ จึงอยู่ฝั่งแอป ไม่ใช่ core
//! สีที่ Zed ไม่มีให้ จะถูกข้าม — ไลบรารี UI คำนวณค่าตั้งต้นให้เอง

use serde_json::{json, Map, Value};

/// คีย์สีของแอป ← คีย์ของ Zed (ลองตามลำดับ ตัวแรกที่เป็นสีถูกต้องชนะ)
///
/// คอมเมนต์ของแต่ละคีย์บอกจุดที่ใช้บนจอ ("ไลบรารี" = component ของ gpui-kit ที่แอปใช้)
/// ส่วนสีที่แอปวาดเองอ่านผ่าน `crate::palette::Palette` ที่เดียว
/// คีย์ที่ขาดหรือค่าเสีย ไลบรารีใช้สีของธีมเริ่มต้นเฉพาะคีย์นั้น
const COLOR_MAP: &[(&str, &[&str])] = &[
    // พื้นหลังหน้าต่างและแถบหัว, พื้นการ์ดใน kanban
    ("background", &["background", "editor.background"]),
    // ข้อความหลักทุกวิว, ข้อความใน editor และช่องค้นหา (ไลบรารี)
    ("foreground", &["text", "editor.foreground"]),
    // ขอบกล่องลอย (ค้นหา ธีม autocomplete find แผงข้าง), ขอบการ์ด/รายการ/คอลัมน์ kanban, เส้นบน map
    ("border", &["border"]),
    // กรอบโฟกัสของช่องพิมพ์ (ไลบรารี)
    ("ring", &["border.focused", "border"]),
    // กรอบช่องพิมพ์ค้นหา/find (ไลบรารี)
    ("input.border", &["border"]),
    // ยังไม่ใช้ในแอป (ไลบรารีใช้กับเมนู code action ซึ่งแอปไม่มี)
    (
        "accent.background",
        &["element.hover", "element.background"],
    ),
    // ยังไม่ใช้ในแอป (คู่กับ accent.background)
    ("accent.foreground", &["text"]),
    // ยังไม่ใช้ในแอป
    ("muted.background", &["surface.background"]),
    // ข้อความรอง: ไอคอนหัว, ป้ายวิวที่ไม่ได้เลือก, ข้อความแจ้งใต้ตาราง, ช่องว่าง "—", placeholder (ไลบรารี)
    ("muted.foreground", &["text.muted"]),
    // ยังไม่ใช้ในแอป
    (
        "panel.background",
        &["panel.background", "surface.background"],
    ),
    // พื้นกล่องลอย (ค้นหา ธีม autocomplete find แผงข้าง) และ notification มุมจอ (ไลบรารี)
    ("popover.background", &["elevated_surface.background"]),
    // ข้อความในกล่องลอย
    ("popover.foreground", &["text"]),
    // สีเน้น: โลโก้, ดาวที่ติดแล้ว, ป้ายวิวที่เลือก, ปุ่มรีสตาร์ทธีม, หัวคอลัมน์ kanban, จุดบน map
    ("primary.background", &["text.accent", "icon.accent"]),
    // ยังไม่ใช้ในแอป
    ("primary.foreground", &["editor.background", "background"]),
    // พื้นการ์ด gallery, พื้นคอลัมน์ kanban, พื้นรายการ list
    ("secondary.background", &["element.background"]),
    // ยังไม่ใช้ในแอป
    ("secondary.foreground", &["text"]),
    // ยังไม่ใช้ในแอป
    ("secondary.hover.background", &["element.hover"]),
    // ยังไม่ใช้ในแอป
    ("secondary.active.background", &["element.active"]),
    // ยังไม่ใช้ในแอป (รายการในแอปวาดเอง)
    ("list.background", &["editor.background", "background"]),
    // ยังไม่ใช้ในแอป
    ("list.active.background", &["element.selected"]),
    // ยังไม่ใช้ในแอป
    ("list.hover.background", &["ghost_element.hover"]),
    // ยังไม่ใช้ในแอป (แถบสลับวิววาดเองด้วย primary/selection)
    // พื้นที่ว่างต้องกลับไปใช้สีพื้นหลังหลัก ไม่ใช่สีแปลกปลอม
    (
        "tab_bar.background",
        &["tab_bar.background", "editor.background", "background"],
    ),
    // ยังไม่ใช้ในแอป
    (
        "tab.background",
        &[
            "tab.inactive_background",
            "tab_bar.background",
            "editor.background",
        ],
    ),
    // ยังไม่ใช้ในแอป
    (
        "tab.active.background",
        &["tab.active_background", "editor.background"],
    ),
    // ยังไม่ใช้ในแอป
    ("tab.foreground", &["text.muted"]),
    // ยังไม่ใช้ในแอป
    ("tab.active.foreground", &["text"]),
    // ยังไม่ใช้ในแอป
    ("title_bar.background", &["title_bar.background"]),
    // ยังไม่ใช้ในแอป
    ("status_bar.background", &["status_bar.background"]),
    // พื้นแถบข้างซ้าย
    (
        "sidebar.background",
        &["panel.background", "surface.background"],
    ),
    // ยังไม่ใช้ในแอป
    ("sidebar.border", &["border"]),
    // ข้อความเมนูในแถบข้างซ้าย
    ("sidebar.foreground", &["text"]),
    // ยังไม่ใช้ในแอป
    ("scrollbar.background", &["scrollbar.track.background"]),
    // ยังไม่ใช้ในแอป
    (
        "scrollbar.thumb.background",
        &["scrollbar.thumb.background"],
    ),
    // ยังไม่ใช้ในแอป
    (
        "scrollbar.thumb.hover.background",
        &["scrollbar.thumb.hover_background"],
    ),
    // ยังไม่ใช้ในแอป
    ("drop_target.background", &["drop_target.background"]),
    // จุด breakpoint ในแถบ Marks, ไอคอนของ notification error มุมจอ (ไลบรารี)
    ("danger.background", &["error"]),
    // ยังไม่ใช้ในแอป (ไอคอน notification ชนิด success; แอปส่งแค่ error)
    ("success.background", &["success"]),
    // ยังไม่ใช้ในแอป (ไอคอน notification ชนิด warning)
    ("warning.background", &["warning"]),
    // ยังไม่ใช้ในแอป (ไอคอน notification ชนิด info)
    ("info.background", &["info"]),
    // ยังไม่ใช้ในแอป (ลิงก์ในตารางขีดเส้นใต้ด้วยสีข้อความ)
    ("link", &["link_text.hover", "text.accent"]),
    // ยังไม่ใช้ในแอป
    ("list.active.border", &["border.selected"]),
    // ยังไม่ใช้ในแอป
    ("title_bar.border", &["border.variant"]),
    // พื้นแถวตาราง
    ("table.background", &["editor.background", "background"]),
    // พื้นหัวตารางและหัวกลุ่ม
    (
        "table.head.background",
        &["surface.background", "panel.background"],
    ),
    // ข้อความหัวตารางและหัวกลุ่ม
    ("table.head.foreground", &["text.muted", "text"]),
    // พื้นแถวตารางตอนชี้เมาส์
    (
        "table.hover.background",
        &["ghost_element.hover", "element.hover"],
    ),
    // เส้นคั่นแถวและคอลัมน์ของตาราง
    ("table.row.border", &["border.variant", "border"]),
    // สีโค้ดใน editor (ไลบรารี highlighter)
    ("base.red", &["terminal.ansi.red"]),
    ("base.green", &["terminal.ansi.green"]),
    ("base.blue", &["terminal.ansi.blue"]),
    ("base.yellow", &["terminal.ansi.yellow"]),
    // ยังไม่ใช้ในแอป
    ("base.magenta", &["terminal.ansi.magenta"]),
    // สีโค้ดใน editor (ไลบรารี highlighter)
    ("base.cyan", &["terminal.ansi.cyan"]),
    // ยังไม่ใช้ในแอป (สีสว่างของ base.*)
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
///
/// คืนคู่ (ThemeSet ในรูป JSON, ปัญหารายคีย์สำหรับ log) — คีย์ที่ค่าเสียถูกข้าม
/// ให้ไลบรารีใช้สีของธีมเริ่มต้นเฉพาะคีย์นั้น ส่วนคีย์อื่นของธีมยังใช้ได้
pub fn to_theme_set(zed: &Value) -> (Value, Vec<String>) {
    let mut problems = Vec::new();
    let themes: Vec<Value> = zed
        .get("themes")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .enumerate()
                .filter_map(|(index, theme)| {
                    // รายการที่ไม่ใช่ธีม (ไม่ใช่ object ที่มี `style`) ข้ามและรายงาน
                    // ไม่ปล่อยให้กลายเป็นธีม "Untitled" ในตัวเลือกธีม
                    if theme.get("style").and_then(Value::as_object).is_none() {
                        problems.push(format!(
                            "รายการธีมลำดับที่ {} ในไฟล์ไม่ใช่ธีม (ไม่มี `style`) จึงข้าม",
                            index + 1
                        ));
                        return None;
                    }
                    Some(convert_theme(theme, &mut problems))
                })
                .collect()
        })
        .unwrap_or_default();
    let set = json!({
        "name": zed.get("name").cloned().unwrap_or(json!("Zed theme")),
        "author": zed.get("author").cloned().unwrap_or(Value::Null),
        "themes": themes,
    });
    (set, problems)
}

/// ค่านี้เป็นสีที่ไลบรารีอ่านได้ไหม
fn is_color(value: &str) -> bool {
    gpui::component::try_parse_color(value).is_ok()
}

fn convert_theme(theme: &Value, problems: &mut Vec<String>) -> Value {
    let empty = Map::new();
    let style = theme
        .get("style")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let name = theme
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Untitled")
        .to_owned();
    let mut report = |what: String| problems.push(format!("ธีม `{name}`: {what} ใช้ค่าธีมเริ่มต้นแทน"));

    // คีย์ Zed ที่มีค่าแต่ไม่ใช่สี รายงานครั้งเดียวต่อคีย์ (ทุกที่ที่อ่านสีใช้ตัวนี้)
    let mut bad = std::collections::BTreeSet::new();
    let mut color_at = |label: &str, value: Option<&Value>| match value {
        Some(Value::String(color)) if is_color(color) => Some(color.clone()),
        Some(Value::Null) | None => None,
        Some(other) => {
            bad.insert(format!("`{label}` = {other}"));
            None
        }
    };
    let mut colors = Map::new();
    for (target, sources) in COLOR_MAP {
        if let Some(color) = sources
            .iter()
            .find_map(|key| color_at(key, style.get(*key)))
        {
            colors.insert((*target).into(), json!(color));
        }
    }
    // Zed ไม่มีคีย์ accent เดี่ยว มีแต่ `accents` (อาร์เรย์) — ใช้สีแรกเป็น primary ถ้ายังไม่มี
    if !colors.contains_key("primary.background") {
        let first = style.get("accents").and_then(|a| a.get(0));
        if let Some(color) = color_at("accents[0]", first) {
            colors.insert("primary.background".into(), json!(color));
        }
    }
    // เคอร์เซอร์/สีเลือกข้อความ มาจากผู้เล่นคนแรก
    if let Some(player) = style.get("players").and_then(|p| p.get(0)) {
        for (target, field) in [("caret", "cursor"), ("selection.background", "selection")] {
            if let Some(color) = color_at(&format!("players[0].{field}"), player.get(field)) {
                colors.insert(target.into(), json!(color));
            }
        }
    }
    for entry in bad {
        report(format!("คีย์ {entry} ไม่ใช่สี"));
    }

    // highlight: เก็บเฉพาะค่าที่ไลบรารีอ่านได้ ทีละคีย์ (syntax ทีละรายการ)
    let mut highlight = Map::new();
    for key in HIGHLIGHT_KEYS {
        let Some(value) = style.get(*key).filter(|v| !v.is_null()) else {
            continue;
        };
        if *key == "syntax" {
            let mut syntax = Map::new();
            let Some(entries) = value.as_object() else {
                report(format!("คีย์ `syntax` = {value} ไม่ใช่ object อ่านไม่ได้"));
                continue;
            };
            for (scope, entry) in entries {
                let candidate = json!({ "syntax": { scope: entry } });
                if highlight_parses(&candidate) {
                    syntax.insert(scope.clone(), entry.clone());
                } else {
                    report(format!("คีย์ `syntax.{scope}` = {entry} อ่านไม่ได้"));
                }
            }
            highlight.insert("syntax".into(), Value::Object(syntax));
        } else if highlight_parses(&json!({ *key: value })) {
            highlight.insert((*key).into(), value.clone());
        } else {
            report(format!("คีย์ `{key}` = {value} อ่านไม่ได้"));
        }
    }

    // ไลบรารีบังคับ `syntax` เมื่อมี highlight; ไม่มีอะไรเลย = ไม่ส่ง highlight (ใช้ของธีมเริ่มต้น)
    let highlight = if highlight.is_empty() {
        Value::Null
    } else {
        highlight.entry("syntax").or_insert_with(|| json!({}));
        Value::Object(highlight)
    };

    let mode = match theme.get("appearance").and_then(Value::as_str) {
        Some(mode @ ("light" | "dark")) => mode.to_owned(),
        other => {
            report(format!(
                "`appearance` = {other:?} ไม่ใช่ light/dark จึงใช้ dark"
            ));
            "dark".to_owned()
        }
    };

    json!({
        "name": name,
        "mode": mode,
        "colors": colors,
        "highlight": highlight,
    })
}

/// highlight ชิ้นนี้ไลบรารีอ่านได้ไหม (ลองอ่านเป็นธีมที่มีแค่ชิ้นนี้ + `syntax` ว่างที่ไลบรารีบังคับ)
fn highlight_parses(piece: &Value) -> bool {
    let mut highlight = json!({ "syntax": {} });
    for (key, value) in piece.as_object().into_iter().flatten() {
        highlight[key] = value.clone();
    }
    serde_json::from_value::<gpui::component::ThemeConfig>(json!({
        "name": "probe",
        "mode": "dark",
        "colors": {},
        "highlight": highlight,
    }))
    .is_ok()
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

    // ไฟล์ที่รายการธีมตัวที่สองไม่ใช่ธีม (เป็นข้อความเฉย ๆ) ต้องได้ธีมเดียว
    // และรายงานบอกว่ารายการลำดับที่ 2 ไม่ใช่ธีม ไม่ใช่กลายเป็นธีม "Untitled" ให้เลือก
    #[test]
    fn entry_that_is_not_a_theme_is_skipped_and_reported() {
        let mut zed = sample();
        zed["themes"]
            .as_array_mut()
            .expect("themes")
            .push(json!("oops"));
        let (out, problems) = to_theme_set(&zed);
        assert_eq!(out["themes"].as_array().expect("themes").len(), 1);
        assert!(
            problems.iter().any(|p| p.contains("ลำดับที่ 2")),
            "{problems:?}"
        );
    }

    // สีใน `accents` และ `players` ที่ไม่ใช่สีต้องถูกรายงานและไม่ถูกใช้ เหมือนคีย์สีอื่น
    #[test]
    fn accents_and_players_that_are_not_colors_are_reported() {
        let mut zed = sample();
        let style = &mut zed["themes"][0]["style"];
        style["accents"] = json!(["not-a-color"]);
        style["players"] = json!([{"cursor": "nope", "selection": "#ff000033"}]);
        let (out, problems) = to_theme_set(&zed);
        let colors = &out["themes"][0]["colors"];
        assert!(colors.get("primary.background").is_none(), "{colors}");
        assert!(colors.get("caret").is_none(), "{colors}");
        assert_eq!(colors["selection.background"], "#ff000033");
        assert!(
            problems.iter().any(|p| p.contains("accents")),
            "{problems:?}"
        );
        assert!(
            problems.iter().any(|p| p.contains("players")),
            "{problems:?}"
        );
    }

    // `syntax` ที่ไม่ใช่ object ต้องถูกรายงาน ไม่ใช่กลายเป็น object ว่างเงียบ ๆ
    #[test]
    fn syntax_that_is_not_an_object_is_reported() {
        let mut zed = sample();
        zed["themes"][0]["style"]["syntax"] = json!("bad");
        let (_, problems) = to_theme_set(&zed);
        assert!(
            problems.iter().any(|p| p.contains("syntax")),
            "{problems:?}"
        );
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
        let (out, _) = to_theme_set(&sample());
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
        let colors = &to_theme_set(&z).0["themes"][0]["colors"];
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
            to_theme_set(&z).0["themes"][0]["colors"]["primary.background"],
            "#00ff00ff"
        );
    }

    #[test]
    fn passes_syntax_through_and_skips_missing() {
        let (out, _) = to_theme_set(&sample());
        assert_eq!(
            out["themes"][0]["highlight"]["syntax"]["comment"]["color"],
            "#888888ff"
        );
        assert!(out["themes"][0]["colors"]
            .get("title_bar.background")
            .is_none());
    }
}
