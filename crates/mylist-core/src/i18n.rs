//! YAML-backed i18n catalogs.
//!
//! Locale resources are YAML files that are flattened into dotted keys
//! (`menu.file`) when loaded. This module has **no UI dependency** — it only
//! maps `(locale, key)` to a string so the app layer owns rendering while core
//! owns the catalogs. Nested mappings become dotted paths; string, number and
//! boolean leaves are accepted.

use std::collections::BTreeMap;
use std::fmt;

/// The embedded English catalog.
pub const BUILTIN_EN: &str = include_str!("../locales/en.yaml");
/// The embedded Thai catalog.
pub const BUILTIN_TH: &str = include_str!("../locales/th.yaml");
/// Locale identifier for English.
pub const LOCALE_EN: &str = "en";
/// Locale identifier for Thai.
pub const LOCALE_TH: &str = "th";
/// The default locale used when a requested locale has no matching key.
pub const DEFAULT_LOCALE: &str = LOCALE_EN;

/// Errors produced while loading a YAML catalog.
///
/// # Examples
///
/// ```
/// use mylist_core::I18n;
///
/// let mut i18n = I18n::new("en");
/// // Malformed YAML is reported instead of panicking.
/// assert!(i18n.add_catalog("en", "key: [unterminated").is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum I18nError {
    /// The YAML could not be parsed.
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

/// A resolved set of locale catalogs plus the active locale.
///
/// # Examples
///
/// ```
/// use mylist_core::I18n;
///
/// let i18n = I18n::with_builtin("th");
/// assert_eq!(i18n.locale(), "th");
/// assert_eq!(i18n.t("command.undo"), "เลิกทำ");
/// ```
#[derive(Debug, Clone, Default)]
pub struct I18n {
    default_locale: String,
    locale: String,
    catalogs: BTreeMap<String, Catalog>,
}

impl I18n {
    /// Create an empty catalog set with `default_locale` active.
    ///
    /// # Arguments
    ///
    /// * `default_locale` — locale used as the fallback for missing keys.
    ///
    /// # Returns
    ///
    /// An [`I18n`] with no catalogs loaded and `default_locale` active.
    ///
    /// # Examples
    ///
    /// ```
    /// use mylist_core::I18n;
    ///
    /// let i18n = I18n::new("en");
    /// assert_eq!(i18n.locale(), "en");
    /// assert!(i18n.available_locales().is_empty());
    /// ```
    pub fn new(default_locale: impl Into<String>) -> Self {
        let default_locale = default_locale.into();
        Self {
            locale: default_locale.clone(),
            default_locale,
            catalogs: BTreeMap::new(),
        }
    }

    /// Build with the embedded `en`/`th` catalogs and `preferred` selected.
    ///
    /// # Arguments
    ///
    /// * `preferred` — locale to activate (unknown locales fall back to `en`).
    ///
    /// # Returns
    ///
    /// An [`I18n`] holding the embedded English and Thai catalogs.
    ///
    /// # Examples
    ///
    /// ```
    /// use mylist_core::I18n;
    ///
    /// let i18n = I18n::with_builtin("th");
    /// assert_eq!(i18n.t("command.undo"), "เลิกทำ");
    /// ```
    pub fn with_builtin(preferred: impl Into<String>) -> Self {
        let mut i18n = Self::new(DEFAULT_LOCALE);
        i18n.add_catalog(LOCALE_EN, BUILTIN_EN)
            .expect("embedded en.yaml must be valid");
        i18n.add_catalog(LOCALE_TH, BUILTIN_TH)
            .expect("embedded th.yaml must be valid");
        i18n.set_locale(preferred);
        i18n
    }

    /// Add or replace the catalog for `locale` from a YAML string.
    ///
    /// # Arguments
    ///
    /// * `locale` — locale identifier (e.g. `"en"`, `"th"`).
    /// * `yaml` — a YAML document; nested mappings flatten to dotted keys.
    ///
    /// # Returns
    ///
    /// `Ok(())` on success, or [`I18nError::Yaml`] if the YAML is malformed.
    ///
    /// # Examples
    ///
    /// ```
    /// use mylist_core::I18n;
    ///
    /// let mut i18n = I18n::new("en");
    /// i18n.add_catalog("en", "menu:\n  file: File\n").unwrap();
    /// assert_eq!(i18n.t("menu.file"), "File");
    /// ```
    pub fn add_catalog(&mut self, locale: impl Into<String>, yaml: &str) -> Result<(), I18nError> {
        self.catalogs.insert(locale.into(), parse_catalog(yaml)?);
        Ok(())
    }

    /// Switch the active locale.
    ///
    /// # Arguments
    ///
    /// * `locale` — new active locale; unknown locales fall back to the default
    ///   at lookup time rather than erroring.
    pub fn set_locale(&mut self, locale: impl Into<String>) {
        self.locale = locale.into();
    }

    /// The currently active locale.
    ///
    /// # Returns
    ///
    /// The active locale identifier.
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// All locales that currently have a catalog.
    ///
    /// # Returns
    ///
    /// A sorted list of locale identifiers.
    ///
    /// # Examples
    ///
    /// ```
    /// use mylist_core::I18n;
    ///
    /// let i18n = I18n::with_builtin("en");
    /// assert!(i18n.available_locales().contains(&"th".to_string()));
    /// ```
    pub fn available_locales(&self) -> Vec<String> {
        self.catalogs.keys().cloned().collect()
    }

    /// Translate `key` for the active locale.
    ///
    /// Falls back to the default locale, then returns `key` itself so a missing
    /// entry stays visible instead of panicking.
    ///
    /// # Arguments
    ///
    /// * `key` — dotted key, e.g. `"command.undo"`.
    ///
    /// # Returns
    ///
    /// The translated string for the active locale, the default-locale string,
    /// or `key` when neither catalog has it.
    ///
    /// # Examples
    ///
    /// ```
    /// use mylist_core::I18n;
    ///
    /// let i18n = I18n::with_builtin("en");
    /// assert_eq!(i18n.t("command.redo"), "Redo");
    /// // Missing keys surface as themselves.
    /// assert_eq!(i18n.t("missing.key"), "missing.key");
    /// ```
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

/// Parse a YAML document into a flat `dotted.key -> value` map.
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
