use base_view::filter::matches;
use serde_yaml::Value;

#[test]
fn string_leaf_can_match_true() {
    let filters: Value = serde_yaml::from_str("status = done").unwrap();
    let result = matches(&filters, &mut |expression| expression == "status = done");
    assert!(result.unwrap());
}

#[test]
fn string_leaf_can_match_false() {
    let filters: Value = serde_yaml::from_str("status = done").unwrap();
    let result = matches(&filters, &mut |_| false);
    assert!(!result.unwrap());
}

#[test]
fn and_returns_true_when_every_element_matches() {
    let filters: Value = serde_yaml::from_str("and: [first, second]").unwrap();
    let result = matches(&filters, &mut |_| true);
    assert!(result.unwrap());
}

#[test]
fn and_stops_after_first_false() {
    let filters: Value = serde_yaml::from_str("and: [first, second]").unwrap();
    let mut calls = 0;
    let result = matches(&filters, &mut |_| {
        calls += 1;
        false
    });
    assert!(!result.unwrap());
    assert_eq!(calls, 1);
}

#[test]
fn or_stops_after_first_true() {
    let filters: Value = serde_yaml::from_str("or: [first, second]").unwrap();
    let mut calls = 0;
    let result = matches(&filters, &mut |_| {
        calls += 1;
        true
    });
    assert!(result.unwrap());
    assert_eq!(calls, 1);
}

#[test]
fn not_negates_its_only_child() {
    let filters: Value = serde_yaml::from_str("not: [first]").unwrap();
    let result = matches(&filters, &mut |_| true);
    assert!(!result.unwrap());
}

#[test]
fn nested_and_or_not_filters_evaluate_recursively() {
    let filters: Value =
        serde_yaml::from_str("and: [first, {or: [second, {not: [third]}]}]").unwrap();
    let mut seen = Vec::new();
    // first = true, second = false → or ต้องไม่ short-circuit และต้องประเมิน not:[third] จริง
    let result = matches(&filters, &mut |expression| {
        seen.push(expression.to_owned());
        expression == "first"
    });
    assert!(result.unwrap());
    assert_eq!(seen, ["first", "second", "third"]);
}

#[test]
fn empty_and_group_is_true() {
    let filters: Value = serde_yaml::from_str("and: []").unwrap();
    let result = matches(&filters, &mut |_| panic!("empty and calls no leaves"));
    assert!(result.unwrap());
}

#[test]
fn empty_or_group_is_false() {
    let filters: Value = serde_yaml::from_str("or: []").unwrap();
    let result = matches(&filters, &mut |_| panic!("empty or calls no leaves"));
    assert!(!result.unwrap());
}

#[test]
fn unknown_group_key_returns_error() {
    let filters: Value = serde_yaml::from_str("xor: [first]").unwrap();
    let result = matches(&filters, &mut |_| true);
    assert!(result.is_err());
}

#[test]
fn non_string_leaf_returns_error() {
    let filters: Value = serde_yaml::from_str("42").unwrap();
    let result = matches(&filters, &mut |_| true);
    assert!(result.is_err());
}

#[test]
fn non_sequence_group_value_returns_error() {
    let filters: Value = serde_yaml::from_str("and: first").unwrap();
    let result = matches(&filters, &mut |_| true);
    assert!(result.is_err());
}

#[test]
fn not_rejects_empty_sequence() {
    let filters: Value = serde_yaml::from_str("not: []").unwrap();
    let result = matches(&filters, &mut |_| true);
    assert!(result.is_err());
}

#[test]
fn not_uses_nor_semantics_for_multiple_children() {
    let filters: Value = serde_yaml::from_str("not: [first, second]").unwrap();
    let result = matches(&filters, &mut |expression| expression == "first");
    assert!(!result.unwrap());

    let result = matches(&filters, &mut |expression| expression == "second");
    assert!(!result.unwrap());

    let result = matches(&filters, &mut |_| false);
    assert!(result.unwrap());
}
