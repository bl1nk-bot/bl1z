use std::fs;
use std::path::{Path, PathBuf};

use serde_yaml::{Mapping, Value};

#[derive(Debug, PartialEq, Eq)]
pub struct MigrationReport {
    pub migrated: Vec<PathBuf>,
}

#[derive(Debug)]
pub enum MigrationError {
    Corrupt {
        path: PathBuf,
        reason: String,
    },
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl std::fmt::Display for MigrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Corrupt { path, reason } => {
                write!(f, "legacy input is corrupt ({}): {reason}", path.display())
            }
            Self::Io { path, source } => write!(
                f,
                "legacy migration I/O error ({}): {source}",
                path.display()
            ),
        }
    }
}

impl std::error::Error for MigrationError {}

#[derive(Debug, Clone)]
pub struct LegacyMigration {
    root: PathBuf,
}

impl LegacyMigration {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn migrate(&self) -> Result<MigrationReport, MigrationError> {
        let mut migrated = Vec::new();
        for (source_name, destination_name) in [
            ("workspace-desktop.json", ".mylist/workspace.json"),
            ("types.json", ".mylist/types.json"),
            ("backlink.json", ".mylist/backlinks.json"),
        ] {
            if self.copy_json_if_needed(source_name, destination_name)? {
                migrated.push(PathBuf::from(source_name));
            }
        }
        self.migrate_dashboard(&mut migrated)?;
        Ok(MigrationReport { migrated })
    }

    fn copy_json_if_needed(
        &self,
        source_name: &str,
        destination_name: &str,
    ) -> Result<bool, MigrationError> {
        let source = self.root.join(source_name);
        if !source.is_file() {
            return Ok(false);
        }
        let raw = fs::read_to_string(&source).map_err(|source| MigrationError::Io {
            path: PathBuf::from(source_name),
            source,
        })?;
        serde_json::from_str::<serde_json::Value>(&raw).map_err(|source| {
            MigrationError::Corrupt {
                path: PathBuf::from(source_name),
                reason: source.to_string(),
            }
        })?;
        let destination = self.root.join(destination_name);
        if destination.exists() {
            return Ok(false);
        }
        let parent = destination
            .parent()
            .expect("canonical migration destination has parent");
        fs::create_dir_all(parent).map_err(|source| MigrationError::Io {
            path: PathBuf::from(destination_name),
            source,
        })?;
        fs::write(&destination, raw).map_err(|source| MigrationError::Io {
            path: PathBuf::from(destination_name),
            source,
        })?;
        Ok(true)
    }

    fn migrate_dashboard(&self, migrated: &mut Vec<PathBuf>) -> Result<(), MigrationError> {
        let source = self.root.join("dashboard.yaml");
        if !source.is_file() {
            return Ok(());
        }
        let raw = fs::read_to_string(&source).map_err(|source| MigrationError::Io {
            path: PathBuf::from("dashboard.yaml"),
            source,
        })?;
        let value: Value =
            serde_yaml::from_str(&raw).map_err(|source| MigrationError::Corrupt {
                path: PathBuf::from("dashboard.yaml"),
                reason: source.to_string(),
            })?;
        let destination = self.root.join(".mylist/bases/dashboard.base.yaml");
        if destination.exists() {
            return Ok(());
        }
        let normalized = normalize_dashboard(value);
        let output =
            serde_yaml::to_string(&normalized).map_err(|source| MigrationError::Corrupt {
                path: PathBuf::from("dashboard.yaml"),
                reason: source.to_string(),
            })?;
        fs::create_dir_all(
            destination
                .parent()
                .expect("canonical base destination has parent"),
        )
        .map_err(|source| MigrationError::Io {
            path: PathBuf::from(".mylist/bases"),
            source,
        })?;
        fs::write(destination, output).map_err(|source| MigrationError::Io {
            path: PathBuf::from(".mylist/bases/dashboard.base.yaml"),
            source,
        })?;
        migrated.push(PathBuf::from("dashboard.yaml"));
        Ok(())
    }
}

pub fn migrate_legacy(root: impl AsRef<Path>) -> Result<MigrationReport, MigrationError> {
    LegacyMigration::new(root.as_ref()).migrate()
}

fn normalize_dashboard(value: Value) -> Value {
    let Value::Mapping(mut root) = value else {
        return value;
    };

    if let Some(properties) = root.remove(Value::String("properties".into())) {
        root.insert(
            Value::String("properties".into()),
            normalize_properties(properties),
        );
    }
    if let Some(formulas) = root.remove(Value::String("formulas".into())) {
        let properties = root
            .entry(Value::String("properties".into()))
            .or_insert_with(|| Value::Mapping(Mapping::new()));
        if let Value::Mapping(properties) = properties {
            if let Value::Mapping(formulas) = formulas {
                for (name, expression) in formulas {
                    let mut declaration = Mapping::new();
                    declaration.insert(
                        Value::String("type".into()),
                        Value::String("formula".into()),
                    );
                    declaration.insert(Value::String("expression".into()), expression);
                    properties.insert(name, Value::Mapping(declaration));
                }
            }
        }
    }
    if let Some(filters) = root.remove(Value::String("filters".into())) {
        let query = root
            .entry(Value::String("query".into()))
            .or_insert_with(|| Value::Mapping(Mapping::new()));
        if let Value::Mapping(query) = query {
            query.insert(Value::String("filter".into()), filters);
        }
    }
    if let Some(views) = root.remove(Value::String("views".into())) {
        root.insert(Value::String("views".into()), normalize_views(views));
    }
    Value::Mapping(root)
}

fn normalize_properties(value: Value) -> Value {
    let Value::Mapping(properties) = value else {
        return value;
    };
    let mut output = Mapping::new();
    for (key, value) in properties {
        let Value::Mapping(mut declaration) = value else {
            output.insert(key, value);
            continue;
        };
        if let Some(display_name) = declaration.remove(Value::String("displayName".into())) {
            declaration.insert(Value::String("display_name".into()), display_name);
        }
        output.insert(key, Value::Mapping(declaration));
    }
    Value::Mapping(output)
}

fn normalize_views(value: Value) -> Value {
    let Value::Sequence(views) = value else {
        return value;
    };
    Value::Sequence(
        views
            .into_iter()
            .map(|value| {
                let Value::Mapping(mut view) = value else {
                    return value;
                };
                if let Some(kind) = view.remove(Value::String("type".into())) {
                    let kind = match kind.as_str() {
                        Some("cards") => Value::String("card".into()),
                        Some("board") => Value::String("kanban".into()),
                        _ => kind,
                    };
                    view.insert(Value::String("kind".into()), kind);
                }
                if let Some(group_by) = view.remove(Value::String("groupBy".into())) {
                    view.insert(Value::String("group_by".into()), group_by);
                }
                if let Some(limit) = view.remove(Value::String("limit".into())) {
                    view.insert(
                        Value::String("query".into()),
                        Value::Mapping({
                            let mut query = Mapping::new();
                            query.insert(Value::String("limit".into()), limit);
                            query
                        }),
                    );
                }
                Value::Mapping(view)
            })
            .collect(),
    )
}
