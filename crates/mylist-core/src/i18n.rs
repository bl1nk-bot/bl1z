//! YAML-backed i18n catalogs (no UI dependency).
//!
//! YAML files flatten to dotted keys (`menu.file`); a missing key falls back to
//! the default locale, then to the key itself.

use std::collections::BTreeMap;
use std::fmt;

/// Embedded English catalog.
pub const BUILTIN_EN: &str = include_str!("../locales/en.yaml");
/// Embedded Thai catalog.
pub const BUILTIN_TH: &str = include_str!("../locales/th.yaml");
/// English locale identifier.
pub const LOCALE_EN: &str = "en";
/// Thai locale identifier.
pub const LOCALE_TH: &str = "th";
/// Fallback locale.
pub const DEFAULT_LOCALE: &str = LOCALE_EN;

/// Error loading a YAML catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum I18nError {
    /// YAML parse failure.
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

/// Locale catalogs plus the active locale.
#[derive(Debug, Clone, Default)]
pub struct I18n {
    default_locale: String,
    locale: String,
    catalogs: BTreeMap<String, Catalog>,
}

impl I18n {
    /// Empty catalogs with `default_locale` active.
    pub fn new(default_locale: impl Into<String>) -> Self {
        let default_locale = default_locale.into();
        Self {
            locale: default_locale.clone(),
            default_locale,
            catalogs: BTreeMap::new(),
        }
    }

    /// Embedded `en`/`th` catalogs with `preferred` active.
    pub fn with_builtin(preferred: impl Into<String>) -> Self {
        let mut i18n = Self::new(DEFAULT_LOCALE);
        i18n.add_catalog(LOCALE_EN, BUILTIN_EN)
            .expect("embedded en.yaml must be valid");
        i18n.add_catalog(LOCALE_TH, BUILTIN_TH)
            .expect("embedded th.yaml must be valid");
        i18n.set_locale(preferred);
        i18n
    }

    /// Add or replace a locale catalog from YAML.
    pub fn add_catalog(&mut self, locale: impl Into<String>, yaml: &str) -> Result<(), I18nError> {
        self.catalogs.insert(locale.into(), parse_catalog(yaml)?);
        Ok(())
    }

    /// Set the active locale (unknown locales fall back at lookup time).
    pub fn set_locale(&mut self, locale: impl Into<String>) {
        self.locale = locale.into();
    }

    /// The active locale.
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// Locales that currently have a catalog, sorted.
    pub fn available_locales(&self) -> Vec<String> {
        self.catalogs.keys().cloned().collect()
    }

    /// Translate `key`: active locale, then default locale, then `key` itself.
    pub fn t<'a>(&'a self, key: &'a str) -> &'a str {
        self.lookup(&self.locale, key)
            .or_else(|| self.lookup(&self.default_locale, key))
            .unwrap_or(key)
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
