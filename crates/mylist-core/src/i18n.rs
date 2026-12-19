//! catalog i18n จาก YAML (ไม่ผูก UI)
//!
//! YAML ถูก flatten เป็น key แบบจุด (`menu.file`); key ที่หายจะตกไปที่
//! locale เริ่มต้น แล้วจึงคืน key เดิม

use std::collections::BTreeMap;
use std::fmt;

/// catalog อังกฤษที่ฝังมา
pub const BUILTIN_EN: &str = include_str!("../locales/en.yaml");
/// catalog ไทยที่ฝังมา
pub const BUILTIN_TH: &str = include_str!("../locales/th.yaml");
/// รหัส locale อังกฤษ
pub const LOCALE_EN: &str = "en";
/// รหัส locale ไทย
pub const LOCALE_TH: &str = "th";
/// locale สำรอง
pub const DEFAULT_LOCALE: &str = LOCALE_EN;

/// error ตอนโหลด catalog YAML
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum I18nError {
    /// parse YAML ไม่สำเร็จ
    Yaml(String),
}

impl fmt::Display for I18nError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            I18nError::Yaml(msg) => write!(f, "invalid locale YAML: {msg}"),
        }
    }
}

impl std::error::Error for I18nError {}

type Catalog = BTreeMap<String, String>;

/// catalog หลาย locale + locale ที่ใช้งาน
#[derive(Debug, Clone, Default)]
pub struct I18n {
    default_locale: String,
    locale: String,
    catalogs: BTreeMap<String, Catalog>,
}

impl I18n {
    /// catalog ว่าง โดยใช้ `default_locale`
    pub fn new(default_locale: impl Into<String>) -> Self {
        let default_locale = default_locale.into();
        Self {
            locale: default_locale.clone(),
            default_locale,
            catalogs: BTreeMap::new(),
        }
    }

    /// catalog `en`/`th` ที่ฝังมา โดยใช้ `preferred`
    pub fn with_builtin(preferred: impl Into<String>) -> Self {
        let mut i18n = Self::new(DEFAULT_LOCALE);
        i18n.add_catalog(LOCALE_EN, BUILTIN_EN)
            .expect("embedded en.yaml must be valid");
        i18n.add_catalog(LOCALE_TH, BUILTIN_TH)
            .expect("embedded th.yaml must be valid");
        i18n.set_locale(preferred);
        i18n
    }

    /// เพิ่มหรือแทน catalog ของ locale จาก YAML
    pub fn add_catalog(&mut self, locale: impl Into<String>, yaml: &str) -> Result<(), I18nError> {
        self.catalogs.insert(locale.into(), parse_catalog(yaml)?);
        Ok(())
    }

    /// ตั้ง locale ที่ใช้งาน (locale ที่ไม่รู้จักจะ fallback ตอน lookup)
    pub fn set_locale(&mut self, locale: impl Into<String>) {
        self.locale = locale.into();
    }

    /// locale ที่ใช้งานอยู่
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// locale ที่มี catalog อยู่ (เรียงแล้ว)
    pub fn available_locales(&self) -> Vec<String> {
        self.catalogs.keys().cloned().collect()
    }

    /// แปล `key`: locale ที่ใช้ → locale เริ่มต้น → คืน `key` เดิม
    pub fn t<'a>(&'a self, key: &'a str) -> &'a str {
        self.lookup(&self.locale, key)
            .or_else(|| self.lookup(&self.default_locale, key))
            .unwrap_or(key)
    }

    /// แปล `key` แล้วเติมช่อง `{ชื่อ}` ด้วยค่าใน `args` (ช่องที่ไม่มีค่าคงไว้ตามเดิม)
    ///
    /// # Arguments
    ///
    /// * `key` - key ของข้อความ
    /// * `args` - คู่ (ชื่อช่อง, ค่า)
    ///
    /// # Returns
    ///
    /// ข้อความที่เติมค่าแล้ว
    ///
    /// # Examples
    ///
    /// ```
    /// let mut i18n = mylist_core::I18n::new("en");
    /// i18n.add_catalog("en", "hello: \"Hi {name}\"\n").unwrap();
    /// assert_eq!(i18n.format("hello", &[("name", "Ann")]), "Hi Ann");
    /// ```
    pub fn format(&self, key: &str, args: &[(&str, &str)]) -> String {
        // อ่านข้อความแปลรอบเดียวจากซ้ายไปขวา ค่าที่เติมแล้วไม่ถูกอ่านซ้ำ
        // (ค่าที่หน้าตาเหมือน `{ชื่อ}` จึงคงตามที่ส่งมา)
        let mut out = String::new();
        let mut rest = self.t(key);
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            let Some(close) = after.find('}') else {
                rest = &rest[open..];
                break;
            };
            let name = &after[..close];
            // `{{name}}`: วงเล็บนอกเป็นตัวอักษรธรรมดา ให้เริ่มอ่านใหม่จาก `{` ตัวในสุด
            if let Some(inner) = name.rfind('{') {
                out.push_str(&rest[open..open + inner + 1]);
                rest = &rest[open + inner + 1..];
                continue;
            }
            match args.iter().find(|(wanted, _)| *wanted == name) {
                Some((_, value)) => out.push_str(value),
                None => out.push_str(&rest[open..open + close + 2]),
            }
            rest = &after[close + 1..];
        }
        // ส่วนที่เหลือ รวม `{` ที่ไม่มีวงเล็บปิด คงไว้ตามเดิม
        out.push_str(rest);
        out
    }

    /// key ทั้งหมดของ `locale` (เรียงแล้ว) ใช้ตรวจว่าทุกภาษามีข้อความครบ
    ///
    /// # Arguments
    ///
    /// * `locale` - รหัส locale เช่น `en`
    ///
    /// # Returns
    ///
    /// key ทั้งหมด หรือ list ว่างเมื่อไม่มี catalog ของ locale นั้น
    ///
    /// # Examples
    ///
    /// ```
    /// let i18n = mylist_core::I18n::with_builtin("en");
    /// assert!(i18n.keys("en").contains(&"command.undo".to_string()));
    /// ```
    pub fn keys(&self, locale: &str) -> Vec<String> {
        self.catalogs
            .get(locale)
            .map(|catalog| catalog.keys().cloned().collect())
            .unwrap_or_default()
    }

    fn lookup<'a>(&'a self, locale: &str, key: &str) -> Option<&'a str> {
        self.catalogs
            .get(locale)
            .and_then(|catalog| catalog.get(key))
            .map(String::as_str)
    }
}

fn parse_catalog(yaml: &str) -> Result<Catalog, I18nError> {
    let value: serde_yaml::Value =
        serde_yaml::from_str(yaml).map_err(|e| I18nError::Yaml(e.to_string()))?;
    let mut out = Catalog::new();
    flatten("", &value, &mut out);
    Ok(out)
}

fn flatten(prefix: &str, value: &serde_yaml::Value, out: &mut Catalog) {
    match value {
        serde_yaml::Value::Mapping(map) => {
            for (k, v) in map {
                let segment = key_to_string(k);
                let key = if prefix.is_empty() {
                    segment
                } else {
                    format!("{prefix}.{segment}")
                };
                flatten(&key, v, out);
            }
        }
        serde_yaml::Value::String(s) => {
            out.insert(prefix.to_string(), s.clone());
        }
        serde_yaml::Value::Number(n) => {
            out.insert(prefix.to_string(), n.to_string());
        }
        serde_yaml::Value::Bool(b) => {
            out.insert(prefix.to_string(), b.to_string());
        }
        _ => {}
    }
}

fn key_to_string(key: &serde_yaml::Value) -> String {
    key.as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{key:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalogs_share_the_same_key_set() {
        let en = parse_catalog(BUILTIN_EN).unwrap();
        let th = parse_catalog(BUILTIN_TH).unwrap();
        let mut en_keys: Vec<_> = en.keys().cloned().collect();
        let mut th_keys: Vec<_> = th.keys().cloned().collect();
        en_keys.sort();
        th_keys.sort();
        assert_eq!(en_keys, th_keys, "en/th key sets drifted apart");
    }
}
