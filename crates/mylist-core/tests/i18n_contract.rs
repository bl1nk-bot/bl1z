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
    i18n.add_catalog("en", "menu:\n  file: File\n  edit:\n    undo: Undo\n")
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

// ปุ่ม sidebar, ปุ่มติดดาว และแผงของมันต้องมีข้อความในแต่ละภาษาเอง (ไม่ hardcode ในแอป)
// โหลด catalog ทีละภาษา เพื่อไม่ให้ภาษาไทยที่ขาดคีย์ผ่านเพราะ fallback เป็นอังกฤษ
#[test]
fn sidebar_strings_exist_in_both_locales() {
    let keys = [
        "nav.search",
        "nav.agent",
        "nav.dashboard",
        "nav.starred",
        "nav.marks",
        "agent.none",
        "starred.empty",
        "starred.star",
        "starred.needs_file",
        "view.hidden",
    ];
    for (locale, catalog) in [
        ("en", mylist_core::i18n::BUILTIN_EN),
        ("th", mylist_core::i18n::BUILTIN_TH),
    ] {
        let mut i18n = I18n::new(locale);
        i18n.add_catalog(locale, catalog).unwrap();
        for key in keys {
            assert_ne!(i18n.t(key), key, "missing {key} in {locale}");
        }
    }
    assert_eq!(I18n::with_builtin("th").t("nav.starred"), "ติดดาว");
}

// ข้อความที่มีช่องแทนค่า เช่น `{file}` ต้องเติมค่าได้ และช่องที่ไม่ได้ส่งค่ามาคงไว้ให้เห็น
#[test]
fn format_fills_named_placeholders() {
    let mut i18n = I18n::new("en");
    i18n.add_catalog("en", "open_failed: \"Couldn't open {file} ({why})\"\n")
        .expect("valid yaml");
    assert_eq!(
        i18n.format("open_failed", &[("file", "a.md")]),
        "Couldn't open a.md ({why})"
    );
}

/// ชื่อช่องแทนค่า `{...}` ในข้อความ
fn placeholders(text: &str) -> Vec<String> {
    let mut names: Vec<String> = text
        .split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}').map(|(name, _)| name.to_owned()))
        .collect();
    names.sort();
    names
}

// ทุกข้อความที่แอปแสดงต้องมีทั้งอังกฤษและไทย และช่องแทนค่าตรงกัน
// (ขาดภาษาไหน = ผู้ใช้เห็นชื่อ key แทนข้อความ)
#[test]
fn english_and_thai_catalogs_have_the_same_keys_and_placeholders() {
    let en = I18n::with_builtin("en");
    let th = I18n::with_builtin("th");
    assert_eq!(en.keys("en"), th.keys("th"));
    for key in en.keys("en") {
        assert_eq!(
            placeholders(en.t(&key)),
            placeholders(th.t(&key)),
            "placeholders of {key}"
        );
    }
}
