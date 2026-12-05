use serde_json::Value;
use std::{fs, path::PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn canonical_json_and_yaml_fixture_are_the_same_instance() {
    let json: Value = serde_json::from_str(
        &fs::read_to_string(repo_root().join("schemas/examples/mylist-base.example.json")).unwrap(),
    )
    .unwrap();
    let yaml: serde_yaml::Value = serde_yaml::from_str(
        &fs::read_to_string(repo_root().join("schemas/examples/mylist-base.example.yaml")).unwrap(),
    )
    .unwrap();
    assert_eq!(json, serde_json::to_value(yaml).unwrap());
}
