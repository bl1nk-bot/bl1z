use std::fs;
use std::path::{Path, PathBuf};

use mylist_core::{migrate_legacy, LegacyMigration, MigrationError};

fn temp_vault(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("mylist-migration-{name}-{}", std::process::id()));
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
fn migrates_legacy_metadata_to_mylist_without_removing_sources() {
    let root = temp_vault("metadata");
    let dashboard = include_str!("../../../..//mylist-source/assets/dashboard.yaml");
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

    assert!(report
        .migrated
        .contains(&PathBuf::from("workspace-desktop.json")));
    assert_eq!(
        fs::read_to_string(root.join("dashboard.yaml")).unwrap(),
        dashboard
    );
    assert_eq!(
        fs::read_to_string(root.join("workspace-desktop.json")).unwrap(),
        workspace
    );
    assert_eq!(fs::read_to_string(root.join("types.json")).unwrap(), types);
    assert_eq!(
        fs::read_to_string(root.join("backlink.json")).unwrap(),
        backlinks
    );
    assert_eq!(
        fs::read_to_string(root.join("collection.json")).unwrap(),
        collection
    );
    assert_eq!(
        fs::read_to_string(root.join(".mylist/workspace.json")).unwrap(),
        workspace
    );
    assert_eq!(
        fs::read_to_string(root.join(".mylist/types.json")).unwrap(),
        types
    );
    assert_eq!(
        fs::read_to_string(root.join(".mylist/backlinks.json")).unwrap(),
        backlinks
    );

    let normalized = fs::read_to_string(root.join(".mylist/bases/dashboard.base.yaml")).unwrap();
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
        ".mylist/workspace.json",
        r#"{"open":["canonical.md"]}"#,
    );
    write_fixture(
        &root,
        "types.json",
        r#"{"types":{"item":{"properties":["id"]}}}"#,
    );
    write_fixture(
        &root,
        ".mylist/types.json",
        r#"{"types":{"custom":{"properties":["x"]}}}"#,
    );

    LegacyMigration::new(&root)
        .migrate()
        .expect("legacy migration");

    assert_eq!(
        fs::read_to_string(root.join(".mylist/workspace.json")).unwrap(),
        r#"{"open":["canonical.md"]}"#
    );
    assert_eq!(
        fs::read_to_string(root.join(".mylist/types.json")).unwrap(),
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
    assert!(!root.join(".mylist/types.json").exists());
}

#[test]
fn migration_skips_absent_legacy_files_without_inventing_schema() {
    let root = temp_vault("absent");

    let report = migrate_legacy(&root).expect("migration with no legacy files");

    assert!(report.migrated.is_empty());
    assert!(!root.join(".mylist").exists());
}
