//! ฟังก์ชันเฉพาะ Obsidian Bases ที่ลงทะเบียนเข้า registry ของ bl1z
//!
//! bl1z เป็นเจ้าของ runtime; ไฟล์นี้แค่เพิ่มฟังก์ชันที่ต้องรู้จัก `file` ของ Bases
//! เรียกแบบ method ได้: `file.hasTag("x")` = `hasTag(file, "x")`

use bl1z::error::ErrorKind;
use bl1z::functions::BuiltinFunction;
use bl1z::{FormulaError, FunctionRegistry, Value};

/// ลงทะเบียน `hasTag`, `hasLink`, `inFolder`
pub fn register(registry: &mut FunctionRegistry) {
    registry.register(BuiltinFunction {
        name: "hasTag".to_owned(),
        arity: 2,
        call: |args, _| {
            let wanted = text_arg("hasTag", &args[1])?;
            let wanted = wanted.trim_start_matches('#');
            Ok(Value::Bool(file_list(&args[0], "tags").iter().any(|tag| {
                let tag = tag.trim_start_matches('#');
                tag == wanted || tag.starts_with(&format!("{wanted}/"))
            })))
        },
    });
    registry.register(BuiltinFunction {
        name: "hasLink".to_owned(),
        arity: 2,
        call: |args, _| {
            let wanted = link_name(text_arg("hasLink", &args[1])?);
            Ok(Value::Bool(
                file_list(&args[0], "outlinks")
                    .iter()
                    .any(|link| link_name(link) == wanted),
            ))
        },
    });
    registry.register(BuiltinFunction {
        name: "inFolder".to_owned(),
        arity: 2,
        call: |args, _| {
            let wanted = text_arg("inFolder", &args[1])?.trim_end_matches('/');
            let folder = match &args[0] {
                Value::Map(map) => match map.get("folder") {
                    Some(Value::String(folder)) => folder.as_str(),
                    _ => "",
                },
                _ => "",
            };
            Ok(Value::Bool(
                folder == wanted || folder.starts_with(&format!("{wanted}/")),
            ))
        },
    });
}

fn text_arg<'a>(function: &str, value: &'a Value) -> Result<&'a str, FormulaError> {
    match value {
        Value::String(text) => Ok(text),
        other => Err(FormulaError::new(
            ErrorKind::FunctionError,
            "E501",
            &format!("{function} ต้องการ String แต่ได้ {}", other.type_name()),
            None,
        )),
    }
}

/// list ของ field ใน map `file` (ไม่ใช่ map หรือไม่มี field = ว่าง)
fn file_list<'a>(file: &'a Value, field: &str) -> Vec<&'a str> {
    let Value::Map(map) = file else {
        return Vec::new();
    };
    match map.get(field) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| match item {
                Value::String(text) => Some(text.as_str()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// ชื่อลิงก์ที่เทียบกันได้: ตัด `[[ ]]`, alias หลัง `|`, และ `.md`
fn link_name(link: &str) -> &str {
    let link = link.trim().trim_start_matches("[[").trim_end_matches("]]");
    let link = link.split('|').next().unwrap_or(link);
    link.strip_suffix(".md").unwrap_or(link)
}
