//! Contract tests for the YAML-backed i18n catalog.
//!
//! These pin the public surface: loading embedded YAML locales, switching the
//! active locale, falling back to the default locale, and returning the key
//! itself when nothing matches.

use mylist_core::i18n::I18n;

#[test]
fn embedded_english_lookup() {
    let i18n = I18n::with_builtin("en");
    assert_eq!(i18n.locale(), "en");
    assert_eq!(i18n.t("command.undo"), "Undo");
}

#[test]
fn embedded_thai_lookup() {
    let i18n = I18n::with_builtin("th");
    assert_eq!(i18n.locale(), "th");
    assert_eq!(i18n.t("command.undo"), "เลิกทำ");
}

#[test]
fn nested_yaml_keys_are_flattened_with_dots() {
    let mut i18n = I18n::new("en");
    i18n.add_catalog(
        "en",
        "menu:\n  file: File\n  edit:\n    undo: Undo\n",
    )
    .expect("valid yaml");
    assert_eq!(i18n.t("menu.file"), "File");
    assert_eq!(i18n.t("menu.edit.undo"), "Undo");
}

#[test]
fn missing_key_falls_back_to_default_locale() {
    let mut i18n = I18n::new("en");
    i18n.add_catalog("en", "only_in_en: value\n")
        .expect("valid yaml");
    i18n.add_catalog("th", "something_else: อื่น\n")
        .expect("valid yaml");
    i18n.set_locale("th");
    assert_eq!(i18n.t("only_in_en"), "value");
}

#[test]
fn unknown_key_returns_the_key() {
    let i18n = I18n::with_builtin("th");
    assert_eq!(i18n.t("does.not.exist"), "does.not.exist");
}

#[test]
fn available_locales_lists_embedded_builtins() {
    let i18n = I18n::with_builtin("en");
    let locales = i18n.available_locales();
    assert!(locales.contains(&"en".to_string()));
    assert!(locales.contains(&"th".to_string()));
}

#[test]
fn invalid_yaml_is_reported() {
    let mut i18n = I18n::new("en");
    assert!(i18n.add_catalog("en", "key: [unterminated").is_err());
}
