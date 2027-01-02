use std::fs;
use std::path::{Path, PathBuf};

use bl1z_core::{LegacyMigration, MigrationError, migrate_legacy};

fn temp_vault(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("bl1z-migration-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create temporary vault");
    path
}

fn write_fixture(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("fixture parent")).expect("create fixture parent");
    fs::write(path, contents).expect("write fixture");
}

#[test]
fn moves_legacy_metadata_to_bl1z_and_removes_sources() {
    let root = temp_vault("metadata");
    let dashboard = include_str!("fixtures/dashboard.yaml");
    let workspace = r#"{"open":["notes/today.md"],"lastView":"dashboard","viewIndex":2}"#;
    let types = r#"{"types":{"item":{"properties":["id","kind","done","file.name"]}}}"#;
    let backlinks = r#"{"links":{"notes/today.md":["notes/plan.md"]}}"#;
    let collection =
        r#"{"items":[{"id":7,"text":"keep me"}],"cols":[],"notes":[],"next_id":8,"deep":false}"#;
    write_fixture(&root, "dashboard.yaml", dashboard);
    write_fixture(&root, "workspace-desktop.json", workspace);
    write_fixture(&root, "types.json", types);
    write_fixture(&root, "backlink.json", backlinks);
    write_fixture(&root, "collection.json", collection);

    let report = migrate_legacy(&root).expect("legacy migration");

    assert!(
        report
            .migrated
            .contains(&PathBuf::from("workspace-desktop.json"))
    );
    assert!(!root.join("dashboard.yaml").exists());
    assert!(!root.join("workspace-desktop.json").exists());
    assert!(!root.join("types.json").exists());
    assert!(!root.join("backlink.json").exists());
    assert_eq!(
        fs::read_to_string(root.join("collection.json")).unwrap(),
        collection
    );
    assert_eq!(
        fs::read_to_string(root.join(".bl1z/workspace.json")).unwrap(),
        workspace
    );
    assert_eq!(
        fs::read_to_string(root.join(".bl1z/types.json")).unwrap(),
        types
    );
    assert_eq!(
        fs::read_to_string(root.join(".bl1z/backlinks.json")).unwrap(),
        backlinks
    );

    let normalized = fs::read_to_string(root.join(".bl1z/bases/dashboard.base.yaml")).unwrap();
    assert!(normalized.contains("kind: card"));
    assert!(normalized.contains("kind: kanban"));
    assert!(normalized.contains("display_name:"));
    assert!(normalized.contains("group_by:"));
    assert!(!normalized.contains("displayName:"));
    assert!(!normalized.contains("groupBy:"));
}

#[test]
fn migration_preserves_existing_canonical_outputs() {
    let root = temp_vault("non-overwrite");
    write_fixture(&root, "workspace-desktop.json", r#"{"open":["legacy.md"]}"#);
    write_fixture(
        &root,
        ".bl1z/workspace.json",
        r#"{"open":["canonical.md"]}"#,
    );
    write_fixture(
        &root,
        "types.json",
        r#"{"types":{"item":{"properties":["id"]}}}"#,
    );
    write_fixture(
        &root,
        ".bl1z/types.json",
        r#"{"types":{"custom":{"properties":["x"]}}}"#,
    );

    LegacyMigration::new(&root)
        .migrate()
        .expect("legacy migration");

    assert_eq!(
        fs::read_to_string(root.join(".bl1z/workspace.json")).unwrap(),
        r#"{"open":["canonical.md"]}"#
    );
    assert_eq!(
        fs::read_to_string(root.join(".bl1z/types.json")).unwrap(),
        r#"{"types":{"custom":{"properties":["x"]}}}"#
    );
}

#[test]
fn migration_reports_corrupt_json_without_overwriting_source() {
    let root = temp_vault("corrupt");
    let original = "{not-json";
    write_fixture(&root, "types.json", original);

    let error = migrate_legacy(&root).expect_err("corrupt legacy JSON must be reported");

    assert!(matches!(error, MigrationError::Corrupt { .. }));
    assert_eq!(
        fs::read_to_string(root.join("types.json")).unwrap(),
        original
    );
    assert!(!root.join(".bl1z/types.json").exists());
}

#[test]
fn migration_skips_absent_legacy_files_without_inventing_schema() {
    let root = temp_vault("absent");

    let report = migrate_legacy(&root).expect("migration with no legacy files");

    assert!(report.migrated.is_empty());
    assert!(!root.join(".bl1z").exists());
}

#[cfg(unix)]
#[test]
fn migration_rejects_canonical_destination_symlink_escape() {
    use std::os::unix::fs::symlink;
    let root = temp_vault("destination-symlink");
    let outside = temp_vault("destination-symlink-outside");
    write_fixture(&root, "types.json", r#"{"types":{}}"#);
    symlink(&outside, root.join(".bl1z")).unwrap();

    let error = migrate_legacy(&root).expect_err("escaping canonical destination must be rejected");

    assert!(matches!(error, MigrationError::Corrupt { .. }));
    assert!(!outside.join("types.json").exists());
}

#[cfg(unix)]
#[test]
fn migration_rejects_legacy_source_symlink_escape() {
    use std::os::unix::fs::symlink;
    let root = temp_vault("source-symlink");
    let outside = temp_vault("source-symlink-outside");
    write_fixture(&outside, "types.json", r#"{"types":{}}"#);
    symlink(outside.join("types.json"), root.join("types.json")).unwrap();

    let error = migrate_legacy(&root).expect_err("escaping legacy source must be rejected");

    assert!(matches!(error, MigrationError::Corrupt { .. }));
    assert!(!root.join(".bl1z/types.json").exists());
}

#[test]
fn migration_normalizes_and_merges_dashboard_and_view_queries() {
    let root = temp_vault("query-merge");
    write_fixture(
        &root,
        "dashboard.yaml",
        include_str!("fixtures/dashboard.yaml"),
    );

    migrate_legacy(&root).expect("legacy migration");
    let normalized: serde_yaml::Value = serde_yaml::from_str(
        &fs::read_to_string(root.join(".bl1z/bases/dashboard.base.yaml")).unwrap(),
    )
    .unwrap();
    let root_map = normalized.as_mapping().unwrap();
    let query = root_map.get("query").unwrap().as_mapping().unwrap();
    assert!(query.get("filter").is_some());
    assert!(query.get("search").is_some());
    assert!(query.get("sort").is_some());
    let views = root_map.get("views").unwrap().as_sequence().unwrap();
    let first = views[0].as_mapping().unwrap();
    assert_eq!(first.get("kind").unwrap().as_str(), Some("card"));
    let view_query = first.get("query").unwrap().as_mapping().unwrap();
    assert!(view_query.get("filter").is_some());
    assert!(view_query.get("sort").is_some());
    assert_eq!(view_query.get("limit").unwrap().as_i64(), Some(10));
    assert_eq!(views[1].get("kind").unwrap().as_str(), Some("card"));
}

#[test]
fn migration_rejects_non_mapping_schema_sections_without_dropping_data() {
    for (name, field) in [
        ("properties", "properties"),
        ("formulas", "formulas"),
        ("query", "query"),
    ] {
        let root = temp_vault(&format!("non-mapping-{name}"));
        write_fixture(&root, "dashboard.yaml", &format!("{field}: []\n"));
        let error = migrate_legacy(&root).expect_err("invalid section must be corrupt");
        assert!(matches!(error, MigrationError::Corrupt { .. }));
        assert!(!root.join(".bl1z/bases/dashboard.base.yaml").exists());
    }
}

#[test]
fn migration_rejects_non_mapping_view_entries() {
    let root = temp_vault("non-mapping-view");
    write_fixture(&root, "dashboard.yaml", "views:\n  - broken\n");

    let error = migrate_legacy(&root).expect_err("invalid view must be corrupt");

    assert!(matches!(error, MigrationError::Corrupt { .. }));
}

#[test]
fn migration_rejects_formula_property_name_collision_before_writing_output() {
    let root = temp_vault("formula-property-collision");
    write_fixture(
        &root,
        "dashboard.yaml",
        "properties:\n  total:\n    type: text\nformulas:\n  total: price * quantity\n",
    );

    let error = migrate_legacy(&root).expect_err("formula collision must be corrupt");

    assert!(matches!(error, MigrationError::Corrupt { .. }));
    assert!(!root.join(".bl1z/bases/dashboard.base.yaml").exists());
}

#[test]
fn migration_preserves_existing_dashboard_output() {
    let root = temp_vault("dashboard-preserve");
    write_fixture(&root, "dashboard.yaml", "version: 1\n");
    let existing = "existing: true\n";
    write_fixture(&root, ".bl1z/bases/dashboard.base.yaml", existing);

    migrate_legacy(&root).expect("existing output should be preserved");

    assert_eq!(
        fs::read_to_string(root.join(".bl1z/bases/dashboard.base.yaml")).unwrap(),
        existing
    );
}

#[test]
fn renames_legacy_mylist_folder_to_bl1z_once() {
    let root = temp_vault("adopt");
    write_fixture(
        &root,
        ".mylist/workspace.json",
        r#"{"lastView":"dashboard"}"#,
    );

    migrate_legacy(&root).expect("migration with legacy folder");

    assert!(!root.join(".mylist").exists());
    assert_eq!(
        fs::read_to_string(root.join(".bl1z/workspace.json")).unwrap(),
        r#"{"lastView":"dashboard"}"#
    );
}
