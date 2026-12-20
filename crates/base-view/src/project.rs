//! Projection operations: เรียงลำดับ จำกัดจำนวนแถว และจัดกลุ่มตาม
//! `views[].sort` / `limit` / `groupBy` / `groupOrder`
//!
//! ค่าว่าง/ไม่มี property อยู่ท้ายเสมอ ไม่ว่า direction จะเป็นอะไร

use crate::dataset::Row;
use crate::obsidian::{GroupBy, Sort};
use crate::Table;
use std::cmp::Ordering;

/// เรียงแถวตาม `sort` หลายคีย์ (คีย์แรกเป็นหลัก) โดยค่าว่างอยู่ท้ายเสมอ
/// และเปรียบเทียบตัวเลขก่อนข้อความเมื่อทั้งสองค่ามีชนิดเดียวกัน
pub fn apply_sort(table: &mut Table, sort: &[Sort]) {
    if sort.is_empty() {
        return;
    }
    table.rows.sort_by(|left, right| {
        for spec in sort {
            let descending = spec
                .direction
                .as_deref()
                .is_some_and(|direction| direction.eq_ignore_ascii_case("desc"));
            let property = note_property(&spec.property);
            let ordering = compare(
                left.cells.get(property).map(String::as_str),
                right.cells.get(property).map(String::as_str),
                descending,
            );
            if ordering != Ordering::Equal {
                return ordering;
            }
        }
        Ordering::Equal
    });
}

/// เก็บแถวแรกสุดไม่เกิน `limit` แถว; เมื่อไม่มี limit จะไม่ตัดแถว
pub fn apply_limit(table: &mut Table, limit: Option<usize>) {
    if let Some(limit) = limit {
        table.rows.truncate(limit);
    }
}

/// กลุ่มแถวที่มีค่า property ของ `groupBy` เท่ากัน (key ว่าง = ไม่มีค่า)
///
/// # Arguments
///
/// * `key` - ค่า `groupBy` ของกลุ่ม (ตัดช่องว่างหัวท้ายแล้ว; ว่าง = ไม่มีค่า)
/// * `rows` - แถวในกลุ่มตามลำดับเดิม
///
/// # Returns
///
/// คืนจาก [`group_rows`] ตามลำดับที่แสดง
///
/// # Examples
///
/// ```
/// use base_view::RowGroup;
/// let group = RowGroup { key: "todo".into(), rows: vec![] };
/// assert_eq!(group.key, "todo");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowGroup {
    pub key: String,
    pub rows: Vec<Row>,
}

/// ชื่อ property ในช่องของแถวจากชื่อที่ `.base` เขียน: `note.status` (แบบ Obsidian) คือ `status`
pub(crate) fn note_property(name: &str) -> &str {
    name.strip_prefix("note.").unwrap_or(name)
}

/// จัดกลุ่มแถวตาม `groupBy`; มี `group_order` = คืนเฉพาะกลุ่มที่ระบุ เรียงตามลำดับนั้น
/// (กลุ่มค่าว่างอยู่ตรงไหนก็ได้ตามที่ระบุ); ไม่มี `group_order` = เรียงตาม direction
/// (ค่าเริ่มต้น asc) และกลุ่มค่าว่างอยู่ท้ายเสมอ
/// แถวในกลุ่มคงลำดับเดิม (หลัง sort ของ view)
///
/// # Arguments
///
/// * `table` - ตารางหลัง filter/sort/limit
/// * `group_by` - property และ direction จาก `groupBy:` ของ view
/// * `group_order` - ค่าจาก `groupOrder:` (null = กลุ่มที่ไม่มีค่า, list ว่าง = ไม่แสดงกลุ่มใด)
///
/// # Returns
///
/// กลุ่มตามลำดับที่ต้องแสดง
///
/// # Examples
///
/// ```
/// use base_view::{dataset::Row, group_rows, GroupBy, Table};
/// use std::collections::BTreeMap;
/// let row = |s: &str| Row {
///     path: s.into(),
///     cells: BTreeMap::from([("status".into(), s.into())]),
/// };
/// let table = Table { columns: vec![], rows: vec![row("todo"), row("done")] };
/// let by = GroupBy { property: "status".into(), direction: None };
/// let keys: Vec<_> = group_rows(&table, &by, None).into_iter().map(|g| g.key).collect();
/// assert_eq!(keys, ["done", "todo"]);
/// ```
pub fn group_rows(
    table: &Table,
    group_by: &GroupBy,
    group_order: Option<&[serde_yaml::Value]>,
) -> Vec<RowGroup> {
    // index ของกลุ่มตาม key: จัดกลุ่มรอบเดียว ไม่สแกนกลุ่มทั้งหมดทุกแถว
    let mut groups: Vec<RowGroup> = Vec::new();
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for row in &table.rows {
        let key = row
            .cells
            .get(note_property(&group_by.property))
            .map(|value| value.trim().to_owned())
            .unwrap_or_default();
        match index.get(&key) {
            Some(&at) => groups[at].rows.push(row.clone()),
            None => {
                index.insert(key.clone(), groups.len());
                groups.push(RowGroup {
                    key,
                    rows: vec![row.clone()],
                });
            }
        }
    }

    // groupOrder (สเปก Obsidian): มีแล้วแสดงเฉพาะกลุ่มที่ระบุตามลำดับนั้น, null = กลุ่มไม่มีค่า
    if let Some(order) = group_order {
        // ค่าตัวเลขของ key แต่ละกลุ่ม คำนวณครั้งเดียว: ตัวเลขใน groupOrder ได้ทุกกลุ่มที่ค่าเท่ากัน
        // ("1" และ "1.0") โดยไม่ต้องไล่ทุกกลุ่มซ้ำต่อรายการ
        let mut by_number: std::collections::HashMap<NumberKey, Vec<usize>> =
            std::collections::HashMap::new();
        for (at, group) in groups.iter().enumerate() {
            if let Some(key) = NumberKey::parse(&group.key) {
                by_number.entry(key).or_default().push(at);
            }
        }
        let mut slots: Vec<Option<RowGroup>> = groups.into_iter().map(Some).collect();
        let mut picked: Vec<RowGroup> = Vec::new();
        for value in order {
            let at: Vec<usize> = match value {
                serde_yaml::Value::Null => index.get("").copied().into_iter().collect(),
                serde_yaml::Value::String(text) => {
                    index.get(text.trim()).copied().into_iter().collect()
                }
                serde_yaml::Value::Number(number) => NumberKey::from_yaml(number)
                    .and_then(|wanted| by_number.get(&wanted))
                    .cloned()
                    .unwrap_or_default(),
                serde_yaml::Value::Bool(flag) => index
                    .get(flag.to_string().as_str())
                    .copied()
                    .into_iter()
                    .collect(),
                _ => Vec::new(),
            };
            picked.extend(at.into_iter().filter_map(|at| slots.get_mut(at)?.take()));
        }
        return picked;
    }

    let descending = group_by
        .direction
        .as_deref()
        .is_some_and(|direction| direction.eq_ignore_ascii_case("desc"));
    groups.sort_by(|left, right| compare(Some(&left.key), Some(&right.key), descending));
    groups
}

/// ค่าตัวเลขของ key กลุ่มสำหรับเทียบกับ groupOrder: จำนวนเต็มเก็บแบบแม่นยำ (เลขใหญ่ที่ f64
/// แยกไม่ออกยังเป็นคนละค่า) ทศนิยมที่ไม่มีเศษ (`1.0`) นับเป็นจำนวนเต็มเดียวกับ `1`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum NumberKey {
    Integer(i128),
    Float(u64),
}

impl NumberKey {
    fn parse(text: &str) -> Option<Self> {
        match text.parse::<i128>() {
            Ok(integer) => Some(Self::Integer(integer)),
            Err(_) => text.parse::<f64>().ok().map(Self::from_float),
        }
    }

    fn from_yaml(number: &serde_yaml::Number) -> Option<Self> {
        if let Some(integer) = number.as_i64() {
            return Some(Self::Integer(i128::from(integer)));
        }
        if let Some(integer) = number.as_u64() {
            return Some(Self::Integer(i128::from(integer)));
        }
        number.as_f64().map(Self::from_float)
    }

    fn from_float(number: f64) -> Self {
        // ±2^127 คือช่วงที่ i128 เก็บได้ ทศนิยมที่ไม่มีเศษในช่วงนั้นแปลงได้ตรงค่า
        if number.is_finite() && number.fract() == 0.0 && number.abs() < 1.7e38 {
            Self::Integer(number as i128)
        } else {
            Self::Float((number + 0.0).to_bits())
        }
    }
}

/// จัดกลุ่มแบบ [`group_rows`] แล้วเหลือใน `table` เฉพาะแถวที่กลุ่มแสดง
///
/// `groupOrder` ซ่อนกลุ่มที่ไม่ได้ระบุ: แถวที่ถูกซ่อนต้องไม่อยู่ในตาราง ไม่งั้นสรุปท้ายคอลัมน์
/// นับแถวที่มองไม่เห็น และ `groupOrder: []` ไม่แสดงกลุ่มใดเลย
///
/// # Arguments
///
/// * `table` - ตารางหลัง filter/sort/limit (ฟังก์ชันนี้ตัดให้เหลือเฉพาะแถวที่เห็น)
/// * `group_by` - property และ direction จาก `groupBy:` ของ view
/// * `group_order` - ค่าจาก `groupOrder:` ของ view
///
/// # Returns
///
/// กลุ่มตามลำดับที่ต้องแสดง (เหมือน [`group_rows`])
///
/// # Examples
///
/// ```
/// use base_view::{dataset::Row, group_table, GroupBy, Table};
/// use std::collections::BTreeMap;
/// let row = |s: &str| Row {
///     path: s.into(),
///     cells: BTreeMap::from([("status".into(), s.into())]),
/// };
/// let mut table = Table { columns: vec![], rows: vec![row("todo"), row("done")] };
/// let by = GroupBy { property: "status".into(), direction: None };
/// let order = vec![serde_yaml::Value::from("todo")];
/// let groups = group_table(&mut table, &by, Some(&order));
/// assert_eq!(groups.len(), 1);
/// assert_eq!(table.rows.len(), 1);
/// ```
pub fn group_table(
    table: &mut Table,
    group_by: &GroupBy,
    group_order: Option<&[serde_yaml::Value]>,
) -> Vec<RowGroup> {
    let groups = group_rows(table, group_by, group_order);
    if group_order.is_some() {
        table.rows = groups
            .iter()
            .flat_map(|group| group.rows.iter().cloned())
            .collect();
    }
    groups
}

fn compare(left: Option<&str>, right: Option<&str>, descending: bool) -> Ordering {
    let left = left.unwrap_or_default().trim();
    let right = right.unwrap_or_default().trim();

    match (left.is_empty(), right.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            let ordering = compare_values(left, right);
            if descending {
                ordering.reverse()
            } else {
                ordering
            }
        }
    }
}

fn compare_values(left: &str, right: &str) -> Ordering {
    // จัดตัวเลขก่อนข้อความ และวาง NaN ไว้ท้าย
    #[derive(Clone, Copy)]
    enum Value<'a> {
        Number(f64),
        Text(&'a str),
        Nan,
    }

    fn classify(value: &str) -> Value<'_> {
        match value.parse::<f64>() {
            Ok(number) if number.is_nan() => Value::Nan,
            Ok(number) => Value::Number(number),
            Err(_) => Value::Text(value),
        }
    }

    let left = classify(left);
    let right = classify(right);
    let rank = |value: Value<'_>| match value {
        Value::Number(_) => 0,
        Value::Text(_) => 1,
        Value::Nan => 2,
    };

    match rank(left).cmp(&rank(right)) {
        Ordering::Equal => match (left, right) {
            (Value::Number(left), Value::Number(right)) => {
                left.partial_cmp(&right).unwrap_or(Ordering::Equal)
            }
            (Value::Text(left), Value::Text(right)) => {
                left.to_lowercase().cmp(&right.to_lowercase())
            }
            (Value::Nan, Value::Nan) => Ordering::Equal,
            _ => unreachable!("equal ranks have matching value classes"),
        },
        ordering => ordering,
    }
}
