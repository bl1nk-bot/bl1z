//! ฟังก์ชันเฉพาะ Obsidian Bases ที่ลงทะเบียนเข้า registry ของ bl1z
//!
//! bl1z เป็นเจ้าของ runtime; ไฟล์นี้แค่เพิ่มฟังก์ชันที่ต้องรู้จัก `file` ของ Bases
//! เรียกแบบ method ได้: `file.hasTag("x")` = `hasTag(file, "x")`

use bl1z::error::ErrorKind;
use bl1z::functions::BuiltinFunction;
use bl1z::{FormulaError, FunctionRegistry, Value};

/// arity ที่ bl1z ใช้หมายถึงรับกี่อาร์กิวเมนต์ก็ได้
const VARIADIC: usize = 999;

/// ลงทะเบียน `hasTag`, `hasLink`, `inFolder` เข้า registry ให้ expression ของ Bases เรียกได้
/// (ใช้ภายใน crate ผ่าน [`crate::expr::registry`] เท่านั้น จึงไม่ใช่ API สาธารณะ)
///
/// # Arguments
///
/// * `registry` - registry ของ bl1z ที่จะเพิ่มฟังก์ชัน
///
/// # Returns
///
/// ไม่มี (เพิ่มเข้า `registry` โดยตรง)
pub(crate) fn register(registry: &mut FunctionRegistry) {
    // แทน date(y, m, d) ของ bl1z เพื่อรับ date("2026-08-15") แบบ Bases ด้วย
    registry.register(BuiltinFunction {
        name: "date".to_owned(),
        arity: VARIADIC,
        call: |args, registry| match args {
            [value @ Value::DateTime(_)] => Ok(value.clone()),
            [text] => {
                bl1z::builtins::date::parse_timestamp(text_arg("date", text)?).map(Value::DateTime)
            }
            [_, _, _] => (bl1z::builtins::date::date().call)(args, registry),
            _ => Err(FormulaError::new(
                ErrorKind::FunctionError,
                "E503",
                "date ต้องการ 1 หรือ 3 อาร์กิวเมนต์",
                None,
            )),
        },
    });
    registry.register(BuiltinFunction {
        name: "toString".to_owned(),
        arity: 1,
        call: |args, _| Ok(Value::String(crate::formula::value_to_cell(&args[0]))),
    });
    registry.register(BuiltinFunction {
        name: "hasTag".to_owned(),
        // variadic: `file.hasTag("a", "b")` จริงเมื่อมี tag ใดก็ได้ (สเปก Obsidian)
        arity: VARIADIC,
        call: |args, _| {
            if args.len() < 2 {
                return Err(FormulaError::new(
                    ErrorKind::FunctionError,
                    "E503",
                    "hasTag ต้องการอย่างน้อยหนึ่ง tag",
                    None,
                ));
            }
            // ตรวจชนิดทุกอาร์กิวเมนต์ก่อนค้น ผลจึงไม่ขึ้นกับว่าแถวนี้มี tag แรกหรือไม่
            let wanted: Vec<&str> = args[1..]
                .iter()
                .map(|arg| text_arg("hasTag", arg).map(|text| text.trim_start_matches('#')))
                .collect::<Result<_, _>>()?;
            let tags = file_list(&args[0], "tags");
            Ok(Value::Bool(wanted.iter().any(|wanted| {
                tags.iter().any(|tag| {
                    let tag = tag.trim_start_matches('#');
                    tag == *wanted || tag.starts_with(&format!("{wanted}/"))
                })
            })))
        },
    });
    registry.register(BuiltinFunction {
        name: "hasLink".to_owned(),
        arity: 2,
        call: |args, _| {
            let wanted = link_name(text_arg("hasLink", &args[1])?);
            // เทียบทั้งข้อความลิงก์ตามที่เขียน และ path ในคลังที่ลิงก์ชี้ไปจริง
            // (`[[./b]]` จาก notes/a.md ตรงกับ "notes/b.md")
            // `/b.md` คือไฟล์ที่ root ของคลัง จึงเทียบ path เต็มเท่านั้น ไม่เทียบชื่อไฟล์
            let rooted = wanted.starts_with('/');
            let wanted_path = wanted.trim_start_matches('/');
            Ok(Value::Bool(
                file_list(&args[0], "outlinks")
                    .iter()
                    .any(|link| link_name(link) == wanted)
                    || file_list(&args[0], "outlink_paths").iter().any(|path| {
                        let path = link_name(path);
                        // ชื่อเปล่า ("b") เทียบกับชื่อไฟล์ของ path ที่ลิงก์ชี้ไป
                        path == wanted_path
                            || (!rooted
                                && !wanted_path.contains('/')
                                && path.rsplit('/').next() == Some(wanted_path))
                    }),
            ))
        },
    });
    registry.register(BuiltinFunction {
        name: "inFolder".to_owned(),
        arity: 2,
        call: |args, _| {
            let wanted = text_arg("inFolder", &args[1])?.trim_matches('/');
            // ไม่มี file หรือไม่มี folder = ไม่อยู่ในโฟลเดอร์ใด
            let Value::Map(map) = &args[0] else {
                return Ok(Value::Bool(false));
            };
            let Some(Value::String(folder)) = map.get("folder") else {
                return Ok(Value::Bool(false));
            };
            let folder = folder.trim_matches('/');
            // "" หรือ "/" = root ของ vault ซึ่งครอบทุกไฟล์
            Ok(Value::Bool(
                wanted.is_empty() || folder == wanted || folder.starts_with(&format!("{wanted}/")),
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
