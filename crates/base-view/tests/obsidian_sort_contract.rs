use base_view::obsidian::BaseFile;

#[test]
fn rejects_invalid_sort_direction() {
    let yaml = r#"
views:
  - type: table
    name: Example
    sort:
      - property: score
        direction: sideways
"#;

    assert!(BaseFile::parse(yaml).is_err());
}

#[test]
fn parses_sort_direction_case_insensitively() {
    for (direction, expected) in [
        ("ASC", "ASC"),
        ("asc", "asc"),
        ("DESC", "DESC"),
        ("desc", "desc"),
    ] {
        let yaml = format!(
            "views:\n  - type: table\n    name: Example\n    sort:\n      - property: score\n        direction: {direction}\n"
        );
        let base = BaseFile::parse(&yaml).unwrap();
        assert_eq!(base.views[0].sort[0].direction.as_deref(), Some(expected));
    }
}

#[test]
fn accepts_missing_or_null_sort_direction() {
    for sort in [
        "      - property: score\n",
        "      - property: score\n        direction: null\n",
    ] {
        let yaml = format!("views:\n  - type: table\n    name: Example\n    sort:\n{sort}");
        assert!(BaseFile::parse(&yaml).is_ok(), "sort: {sort}");
    }
}

#[test]
fn parses_valid_sort_directions_case_insensitively() {
    for direction in ["ASC", "asc", "DESC", "desc"] {
        let yaml = format!(
            "views:\n  - type: table\n    name: Example\n    sort:\n      - property: score\n        direction: {direction}\n"
        );
        assert!(BaseFile::parse(&yaml).is_ok(), "direction: {direction}");
    }
}
