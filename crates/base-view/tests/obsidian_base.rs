use base_view::obsidian::BaseFile;

const SAMPLE: &str = r#"
filters:
  or:
    - file.hasTag("tag")
    - and:
        - file.hasTag("book")
        - file.hasLink("Textbook")
    - not:
        - file.hasTag("book")
formulas:
  formatted_price: 'if(price, price.toFixed(2) + " dollars")'
properties:
  status:
    displayName: Status
  formula.formatted_price:
    displayName: Price
views:
  - type: table
    name: "My table"
    limit: 10
    groupBy:
      property: note.age
      direction: DESC
    filters:
      and:
        - 'status != "done"'
    order:
      - file.name
      - file.ext
      - note.age
      - formula.ppu
    sort:
      - property: file.mtime
        direction: DESC
"#;

#[test]
fn parses_the_official_example_shape() {
    let base = BaseFile::parse(SAMPLE).expect("valid .base");
    assert_eq!(base.views.len(), 1);
    assert_eq!(base.formulas.len(), 1);
    assert!(base.filters.is_some());

    let view = &base.views[0];
    assert_eq!(view.kind, "table");
    assert_eq!(view.name, "My table");
    assert_eq!(view.limit, Some(10));
    assert_eq!(view.order.len(), 4);
    assert_eq!(view.sort[0].property, "file.mtime");
    assert_eq!(view.sort[0].direction.as_deref(), Some("DESC"));
    assert_eq!(view.group_by.as_ref().unwrap().property, "note.age");
}

#[test]
fn columns_follow_order_and_use_display_names() {
    let base = BaseFile::parse(SAMPLE).unwrap();
    let columns = base.columns(&base.views[0]);
    let names: Vec<&str> = columns.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(names, ["file.name", "file.ext", "note.age", "formula.ppu"]);
    // displayName ใช้กับ property ที่ประกาศไว้เท่านั้น
    assert_eq!(columns[0].1, "file.name");
}

#[test]
fn empty_file_is_an_empty_base() {
    let base = BaseFile::parse("").unwrap();
    assert!(base.views.is_empty());
}

#[test]
fn unknown_key_is_rejected_not_silently_ignored() {
    // คีย์นอกสเปก Obsidian ต้อง error — จะเพิ่มได้ต่อเมื่อตัดสินใจรายตัว
    let yaml = "views:\n  - type: table\n    name: T\n    columns: [file.name]\n";
    let err = BaseFile::parse(yaml).expect_err("columns is not an Obsidian key");
    assert!(err.to_string().contains("unknown field"), "{err}");
}
