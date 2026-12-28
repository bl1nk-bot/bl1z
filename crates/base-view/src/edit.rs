//! แก้ไฟล์ `.base` จากการคลิกในแอป โดยคงคีย์อื่นในไฟล์ไว้

use serde_yaml::{Mapping, Value};

/// เพิ่มหรือแก้คอลัมน์สูตรใน `.base` แล้วคืนข้อความ YAML ใหม่ทั้งไฟล์
///
/// shortcut: คอมเมนต์ใน YAML หายเมื่อเขียนกลับ (Obsidian ก็เขียนใหม่ทั้งไฟล์); ถ้าต้องคงไว้
/// ต้องเปลี่ยนเป็นตัวแก้ YAML ที่เก็บคอมเมนต์
///
/// # Arguments
///
/// * `source` - เนื้อหา `.base` เดิม
/// * `view_index` - วิวที่กำลังแสดง
/// * `name` - ชื่อสูตร (คอลัมน์คือ `formula.<name>`)
/// * `label` - ชื่อที่แสดง
/// * `expression` - สูตร
/// * `shown` - คอลัมน์ที่เห็นอยู่ ใช้ตั้ง `order` เมื่อวิวยังไม่กำหนด
/// * `new` - คอลัมน์ใหม่: ชื่อที่มีอยู่แล้วในไฟล์ = error ไม่เขียนทับ
///
/// # Returns
///
/// YAML ใหม่ หรือเหตุที่แก้ไม่ได้ (ชื่อหรือสูตรว่าง, สูตรผิดไวยากรณ์, ไฟล์ผิดรูป)
///
/// # Examples
///
/// ```
/// let yaml = "views:\n  - type: table\n    name: T\n    order: [price]\n";
/// let new = base_view::edit::set_formula(yaml, 0, "m", "Monthly", "price / 12", &[], true).unwrap();
/// let base = base_view::BaseFile::parse(&new).unwrap();
/// assert_eq!(base.formulas["m"], "price / 12");
/// assert_eq!(base.views[0].order, ["price", "formula.m"]);
/// ```
pub fn set_formula(
    source: &str,
    view_index: usize,
    name: &str,
    label: &str,
    expression: &str,
    shown: &[String],
    new: bool,
) -> Result<String, String> {
    if name.trim().is_empty() || expression.trim().is_empty() {
        return Err("name and formula are required".to_owned());
    }
    crate::expr::compile(expression).map_err(|error| error.to_string())?;
    let mut root: Value = serde_yaml::from_str(source).map_err(|error| error.to_string())?;
    if root.is_null() {
        root = Value::Mapping(Mapping::new());
    }
    let column = format!("formula.{name}");
    let top = mapping(&mut root)?;
    let formulas = mapping(entry(top, "formulas"))?;
    // ตรวจกับไฟล์ที่เพิ่งอ่าน ไม่ใช่ตารางที่โหลดไว้: ที่อื่นอาจเพิ่มชื่อนี้ไปแล้ว
    if new && formulas.contains_key(name) {
        return Err(format!("formula `{name}` already exists"));
    }
    formulas.insert(name.into(), expression.into());
    let label = label.trim();
    // คีย์ชื่อที่หัวคอลัมน์ใช้จริง: ตามที่ `order` เขียน (`note.formula.x`) ถ้าคีย์นั้นตั้งชื่อไว้
    let has_label = |key: &str| {
        top.get("properties")
            .and_then(|all| all.get(key))
            .is_some_and(|property| property.get("displayName").is_some())
    };
    let written = top
        .get("views")
        .and_then(|views| views.get(view_index))
        .and_then(|view| view.get("order")?.as_sequence())
        .and_then(|order| {
            order
                .iter()
                .filter_map(Value::as_str)
                .find(|item| crate::project::note_property(item) == column)
        });
    let key = written
        .filter(|key| has_label(key))
        .unwrap_or(&column)
        .to_owned();
    let labelled = has_label(&key);
    if label.is_empty() {
        if labelled {
            let property = entry(mapping(entry(top, "properties"))?, &key);
            mapping(property)?.remove("displayName");
        }
    } else if new || labelled || label != name {
        // แก้แค่สูตรของคอลัมน์ที่ไม่เคยตั้งชื่อ ต้องไม่ทำให้หัวคอลัมน์เปลี่ยน
        let property = entry(mapping(entry(top, "properties"))?, &key);
        mapping(property)?.insert("displayName".into(), label.into());
    }
    let view = top
        .get_mut("views")
        .and_then(Value::as_sequence_mut)
        .and_then(|views| views.get_mut(view_index))
        .ok_or("view not found")?;
    let order = entry(mapping(view)?, "order");
    if order.is_null() || order.as_sequence().is_some_and(Vec::is_empty) {
        *order = Value::Sequence(shown.iter().map(|key| key.as_str().into()).collect());
    }
    let order = order.as_sequence_mut().ok_or("order must be a list")?;
    let listed = order
        .iter()
        .filter_map(Value::as_str)
        .any(|item| crate::project::note_property(item) == column);
    if !listed {
        order.push(column.into());
    }
    let new = serde_yaml::to_string(&root).map_err(|error| error.to_string())?;
    let base = crate::BaseFile::parse(&new).map_err(|error| error.to_string())?;
    let mut empty = crate::Table {
        columns: Vec::new(),
        rows: Vec::new(),
    };
    let budget = crate::formula::TableBudget::new(crate::formula::TABLE_EVAL_LIMIT);
    let all: Vec<String> = base
        .formulas
        .keys()
        .map(|k| format!("formula.{k}"))
        .collect();
    crate::formula::apply(&mut empty, &base.formulas, &all, &budget)
        .map_err(|error| error.to_string())?;
    Ok(new)
}

fn entry<'a>(map: &'a mut Mapping, key: &str) -> &'a mut Value {
    map.entry(key.into()).or_insert(Value::Null)
}

fn mapping(value: &mut Value) -> Result<&mut Mapping, String> {
    if value.is_null() {
        *value = Value::Mapping(Mapping::new());
    }
    value
        .as_mapping_mut()
        .ok_or_else(|| "expected a mapping in .base".to_owned())
}

#[cfg(test)]
mod tests {
    use super::set_formula;

    #[test]
    fn editing_keeps_other_keys_and_does_not_duplicate_the_column() {
        let yaml = "filters: 'price > 0'\nformulas:\n  m: price\nviews:\n  - type: table\n    name: T\n    order: [formula.m]\n    cardSize: 3\n";
        let new = set_formula(yaml, 0, "m", "Per month", "price / 12", &[], false).unwrap();
        let base = crate::BaseFile::parse(&new).unwrap();
        assert_eq!(base.formulas["m"], "price / 12");
        assert_eq!(base.views[0].order, ["formula.m"]);
        assert!(base.filters.is_some() && base.views[0].extra.contains_key("cardSize"));
        assert_eq!(
            base.properties["formula.m"].display_name.as_deref(),
            Some("Per month")
        );
    }

    #[test]
    fn bad_formula_or_view_changes_nothing() {
        let yaml = "views:\n  - type: table\n    name: T\n";
        assert!(set_formula(yaml, 0, "m", "m", "price +", &[], true).is_err());
        assert!(set_formula(yaml, 3, "m", "m", "1", &[], true).is_err());
    }

    #[test]
    fn view_without_order_keeps_the_columns_on_screen() {
        for order in ["", "    order: []\n"] {
            let yaml = format!("views:\n  - type: table\n    name: T\n{order}");
            let new = set_formula(&yaml, 0, "m", "m", "1", &["price".to_owned()], true).unwrap();
            let base = crate::BaseFile::parse(&new).unwrap();
            assert_eq!(base.views[0].order, ["price", "formula.m"]);
        }
    }

    #[test]
    fn a_new_column_never_replaces_one_already_in_the_file() {
        let yaml = "formulas:\n  m: price\nviews:\n  - type: table\n    name: T\n";
        assert!(set_formula(yaml, 0, "m", "m", "1", &[], true).is_err());
    }

    #[test]
    fn display_name_changes_only_when_the_user_changes_it() {
        let label = |yaml: &str, name: &str| {
            crate::BaseFile::parse(yaml)
                .unwrap()
                .properties
                .get(name)
                .and_then(|p| p.display_name.clone())
        };
        let view = "views:\n  - type: table\n    name: T\n";
        let plain =
            format!("formulas:\n  m: '1'\nproperties:\n  price:\n    displayName: P\n{view}");
        // ไม่เคยตั้งชื่อ แล้วแก้แค่สูตร = ยังไม่มีชื่อ
        let kept = set_formula(&plain, 0, "m", "m", "2", &[], false).unwrap();
        assert_eq!(label(&kept, "formula.m"), None);
        let named = set_formula(&plain, 0, "m", "Monthly", "2", &[], false).unwrap();
        assert_eq!(label(&named, "formula.m").as_deref(), Some("Monthly"));
        // ลบชื่อในกล่อง = กลับไปไม่มีชื่อ ไม่ใช่หัวคอลัมน์ว่าง
        let cleared = set_formula(&named, 0, "m", " ", "2", &[], false).unwrap();
        assert_eq!(label(&cleared, "formula.m"), None);
    }

    #[test]
    fn note_prefixed_column_is_edited_in_place() {
        let yaml = "formulas:\n  m: '1'\nproperties:\n  note.formula.m:\n    displayName: Old\nviews:\n  - type: table\n    name: T\n    order: [note.formula.m]\n";
        let new = set_formula(yaml, 0, "m", "New", "2", &[], false).unwrap();
        let base = crate::BaseFile::parse(&new).unwrap();
        assert_eq!(base.views[0].order, ["note.formula.m"]);
        assert_eq!(base.display_name(&base.views[0], "formula.m"), Some("New"));
    }

    #[test]
    fn a_cycle_is_never_written() {
        let yaml = "formulas:\n  a: formula.b\nviews:\n  - type: table\n    name: T\n";
        assert!(set_formula(yaml, 0, "m", "m", "formula.m + 1", &[], true).is_err());
        assert!(set_formula(yaml, 0, "b", "b", "formula.a", &[], true).is_err());
    }
}
