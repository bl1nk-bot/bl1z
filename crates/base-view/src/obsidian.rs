//! Obsidian Bases (`.base`) syntax — โหลดตามสเปกจริงของ Obsidian
//!
//! top-level: `filters`, `formulas`, `properties`, `summaries`, `views`
//! แต่ละ view: `type`, `name`, `limit`, `filters`, `groupBy`, `groupOrder`,
//! `order`, `sort`, `summaries`. คอลัมน์ของตารางมาจาก `order`;
//! `properties` เก็บแค่ displayName
//!
//! อ้างอิง: https://obsidian.md/help/bases/syntax

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// ไฟล์ `.base` หนึ่งไฟล์ (YAML)
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BaseFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filters: Option<serde_yaml::Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub formulas: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, PropertyConfig>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub summaries: BTreeMap<String, String>,
    #[serde(default)]
    pub views: Vec<View>,
}

/// การตั้งค่าที่ใช้แสดงผลต่อ property (ไม่ใช้ใน filter/formula)
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyConfig {
    #[serde(
        default,
        rename = "displayName",
        skip_serializing_if = "Option::is_none"
    )]
    pub display_name: Option<String>,
}

/// view หนึ่งรายการใน `views:`
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct View {
    /// `table`, `cards`, `list`, `map`, `kanban` หรือชนิดที่ plugin เพิ่ม
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filters: Option<serde_yaml::Value>,
    #[serde(default, rename = "groupBy", skip_serializing_if = "Option::is_none")]
    pub group_by: Option<GroupBy>,
    #[serde(
        default,
        rename = "groupOrder",
        skip_serializing_if = "Option::is_none"
    )]
    pub group_order: Option<Vec<serde_yaml::Value>>,
    /// คอลัมน์/ลำดับ field ที่แสดง — ว่าง = ใช้ค่าเริ่มต้นของ renderer
    #[serde(default)]
    pub order: Vec<String>,
    #[serde(default)]
    pub sort: Vec<Sort>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub summaries: BTreeMap<String, String>,
    /// คีย์เสริมของ view type (plugin ของ Obsidian เพิ่มได้) — เก็บไว้ ไม่ตีความ
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_yaml::Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GroupBy {
    pub property: String,
    /// ASC หรือ DESC เท่านั้น (ค่าอื่น = error ไม่ใช่ ASC เงียบ ๆ)
    #[serde(
        default,
        deserialize_with = "deserialize_sort_direction",
        skip_serializing_if = "Option::is_none"
    )]
    pub direction: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sort {
    pub property: String,
    #[serde(
        default,
        deserialize_with = "deserialize_sort_direction",
        skip_serializing_if = "Option::is_none"
    )]
    pub direction: Option<String>,
}

fn deserialize_sort_direction<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let direction = Option::<String>::deserialize(deserializer)?;
    if let Some(value) = &direction {
        if !value.eq_ignore_ascii_case("asc") && !value.eq_ignore_ascii_case("desc") {
            return Err(serde::de::Error::custom(format!(
                "invalid sort direction: {value}"
            )));
        }
    }
    Ok(direction)
}

impl BaseFile {
    /// parse YAML ของ `.base`; ไฟล์ว่าง = base ที่ไม่มี view
    pub fn parse(yaml: &str) -> Result<Self, serde_yaml::Error> {
        serde_yaml::from_str(yaml)
    }

    /// `displayName` ที่หัวคอลัมน์ของวิวใช้: ดูคีย์ตามที่เขียนใน `order` (เช่น `note.formula.m`)
    /// ก่อน แล้วจึงดูชื่อคอลัมน์
    ///
    /// # Arguments
    ///
    /// * `view` - วิวที่กำลังแสดง
    /// * `column` - ชื่อคอลัมน์ที่ตัด `note.` แล้ว
    ///
    /// # Returns
    ///
    /// ชื่อที่ตั้งไว้ หรือ `None`
    ///
    /// # Examples
    ///
    /// ```
    /// let base = base_view::BaseFile::parse(
    ///     "properties:\n  note.formula.m:\n    displayName: M\nviews:\n  - type: table\n    name: T\n    order: [note.formula.m]\n",
    /// )
    /// .unwrap();
    /// assert_eq!(base.display_name(&base.views[0], "formula.m"), Some("M"));
    /// ```
    pub fn display_name(&self, view: &View, column: &str) -> Option<&str> {
        let written = view
            .order
            .iter()
            .find(|property| crate::project::note_property(property) == column);
        let prefixed = format!("note.{column}");
        let found = written
            .map(String::as_str)
            .into_iter()
            .chain([column, prefixed.as_str()])
            .find_map(|name| self.properties.get(name)?.display_name.as_deref());
        found
    }

    /// ชื่อคอลัมน์ของ view: `order` ตามลำดับ + displayName จาก `properties`
    ///
    /// ชื่อแบบ Obsidian `note.status` เป็นคอลัมน์ `status` (ช่องของแถวไม่มี `note.` นำหน้า)
    /// displayName หาได้ทั้งจากชื่อที่เขียนและชื่อที่ตัด `note.` แล้ว
    pub fn columns(&self, view: &View) -> Vec<(String, String)> {
        view.order
            .iter()
            .map(|property| {
                let key = crate::project::note_property(property);
                let prefixed = format!("note.{key}");
                let label = [property.as_str(), key, prefixed.as_str()]
                    .into_iter()
                    .find_map(|name| self.properties.get(name)?.display_name.clone())
                    .unwrap_or_else(|| key.to_owned());
                (key.to_owned(), label)
            })
            .collect()
    }
}
