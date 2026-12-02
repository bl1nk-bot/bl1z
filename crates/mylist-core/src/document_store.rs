use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

pub type PropertyValue = serde_yaml::Value;

#[derive(Debug, PartialEq)]
pub struct Document {
    pub path: PathBuf,
    pub filename: String,
    pub body: String,
    pub frontmatter: BTreeMap<String, PropertyValue>,
    pub links: Vec<String>,
}

#[derive(Debug)]
pub enum DocumentStoreError {
    Missing {
        path: PathBuf,
    },
    Corrupt {
        path: PathBuf,
        reason: String,
    },
    UnsafePath {
        path: PathBuf,
        reason: String,
    },
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl fmt::Display for DocumentStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { path } => write!(formatter, "document is missing: {}", path.display()),
            Self::Corrupt { path, reason } => {
                write!(
                    formatter,
                    "document is corrupt ({}): {}",
                    path.display(),
                    reason
                )
            }
            Self::UnsafePath { path, reason } => {
                write!(
                    formatter,
                    "unsafe document path ({}): {}",
                    path.display(),
                    reason
                )
            }
            Self::Io { path, source } => {
                write!(formatter, "I/O error ({}): {source}", path.display())
            }
        }
    }
}

impl std::error::Error for DocumentStoreError {}

#[derive(Debug, Clone)]
pub struct DocumentStore {
    root: PathBuf,
}

impl DocumentStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn read(&self, relative_path: &Path) -> Result<Document, DocumentStoreError> {
        self.validate_relative_path(relative_path)?;
        let path = self.root.join(relative_path);

        if !path.exists() {
            return Err(DocumentStoreError::Missing {
                path: relative_path.to_path_buf(),
            });
        }

        let canonical_root = self
            .root
            .canonicalize()
            .map_err(|source| DocumentStoreError::Io {
                path: self.root.clone(),
                source,
            })?;
        let canonical_path = path
            .canonicalize()
            .map_err(|source| DocumentStoreError::Io {
                path: relative_path.to_path_buf(),
                source,
            })?;
        if !canonical_path.starts_with(&canonical_root) {
            return Err(DocumentStoreError::UnsafePath {
                path: relative_path.to_path_buf(),
                reason: "path escapes workspace root".to_owned(),
            });
        }

        let raw = fs::read_to_string(&path).map_err(|source| DocumentStoreError::Io {
            path: relative_path.to_path_buf(),
            source,
        })?;
        let (frontmatter, body) = parse_markdown(relative_path, &raw)?;
        let filename = relative_path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| DocumentStoreError::UnsafePath {
                path: relative_path.to_path_buf(),
                reason: "filename is not valid UTF-8".to_owned(),
            })?
            .to_owned();

        Ok(Document {
            path: relative_path.to_path_buf(),
            filename,
            body,
            frontmatter,
            links: Vec::new(),
        })
    }

    pub fn write(&self, document: &Document) -> Result<(), DocumentStoreError> {
        self.validate_relative_path(&document.path)?;
        let path = self.root.join(&document.path);
        if path.exists() {
            self.read(&document.path)?;
        }

        let parent = path
            .parent()
            .ok_or_else(|| DocumentStoreError::UnsafePath {
                path: document.path.clone(),
                reason: "document has no parent directory".to_owned(),
            })?;
        fs::create_dir_all(parent).map_err(|source| DocumentStoreError::Io {
            path: document.path.clone(),
            source,
        })?;

        let mut mapping = serde_yaml::Mapping::new();
        for (key, value) in &document.frontmatter {
            mapping.insert(serde_yaml::Value::String(key.clone()), value.clone());
        }
        let yaml =
            serde_yaml::to_string(&serde_yaml::Value::Mapping(mapping)).map_err(|source| {
                DocumentStoreError::Corrupt {
                    path: document.path.clone(),
                    reason: source.to_string(),
                }
            })?;
        let contents = format!("---\n{yaml}---\n{}", document.body);
        let temporary_path = parent.join(format!(".{}.tmp", document.filename));
        let mut temporary = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary_path)
            .map_err(|source| DocumentStoreError::Io {
                path: temporary_path.clone(),
                source,
            })?;
        let write_result = temporary
            .write_all(contents.as_bytes())
            .and_then(|()| temporary.sync_all())
            .and_then(|()| fs::rename(&temporary_path, &path));
        if let Err(source) = write_result {
            let _ = fs::remove_file(&temporary_path);
            return Err(DocumentStoreError::Io {
                path: document.path.clone(),
                source,
            });
        }
        Ok(())
    }

    pub fn rename(&self, from: &Path, to: &Path) -> Result<(), DocumentStoreError> {
        self.validate_relative_path(from)?;
        self.validate_relative_path(to)?;
        self.read(from)?;

        let source_path = self.root.join(from);
        let destination_path = self.root.join(to);
        let destination_parent =
            destination_path
                .parent()
                .ok_or_else(|| DocumentStoreError::UnsafePath {
                    path: to.to_path_buf(),
                    reason: "destination has no parent directory".to_owned(),
                })?;
        fs::create_dir_all(destination_parent).map_err(|source| DocumentStoreError::Io {
            path: to.to_path_buf(),
            source,
        })?;

        let canonical_root = self
            .root
            .canonicalize()
            .map_err(|source| DocumentStoreError::Io {
                path: self.root.clone(),
                source,
            })?;
        let canonical_parent =
            destination_parent
                .canonicalize()
                .map_err(|source| DocumentStoreError::Io {
                    path: to.to_path_buf(),
                    source,
                })?;
        if !canonical_parent.starts_with(&canonical_root) {
            return Err(DocumentStoreError::UnsafePath {
                path: to.to_path_buf(),
                reason: "path escapes workspace root".to_owned(),
            });
        }

        if destination_path.exists() || fs::symlink_metadata(&destination_path).is_ok() {
            let canonical_destination =
                destination_path
                    .canonicalize()
                    .map_err(|source| DocumentStoreError::Io {
                        path: to.to_path_buf(),
                        source,
                    })?;
            if !canonical_destination.starts_with(&canonical_root) {
                return Err(DocumentStoreError::UnsafePath {
                    path: to.to_path_buf(),
                    reason: "path escapes workspace root".to_owned(),
                });
            }
            return Err(DocumentStoreError::Io {
                path: to.to_path_buf(),
                source: std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "destination already exists",
                ),
            });
        }

        fs::rename(source_path, destination_path).map_err(|source| DocumentStoreError::Io {
            path: from.to_path_buf(),
            source,
        })
    }

    fn validate_relative_path(&self, path: &Path) -> Result<(), DocumentStoreError> {
        let unsafe_reason = if path.is_absolute() {
            Some("absolute paths are not allowed")
        } else if path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
        {
            Some("parent traversal is not allowed")
        } else if path
            .components()
            .any(|component| matches!(component, Component::RootDir | Component::Prefix(_)))
        {
            Some("root or prefix components are not allowed")
        } else {
            None
        };

        if let Some(reason) = unsafe_reason {
            return Err(DocumentStoreError::UnsafePath {
                path: path.to_path_buf(),
                reason: reason.to_owned(),
            });
        }
        Ok(())
    }
}

fn parse_markdown(
    path: &Path,
    raw: &str,
) -> Result<(BTreeMap<String, PropertyValue>, String), DocumentStoreError> {
    let Some(after_opening) = raw
        .strip_prefix("---\n")
        .or_else(|| raw.strip_prefix("---\r\n"))
    else {
        return Ok((BTreeMap::new(), raw.to_owned()));
    };

    let mut closing_offset = None;
    let mut body_start = None;
    let mut cursor = 0;
    for line in after_opening.split_inclusive(['\n']) {
        let line_without_newline = line.trim_end_matches(['\r', '\n']);
        if line_without_newline == "---" || line_without_newline == "..." {
            closing_offset = Some(cursor);
            body_start = Some(cursor + line.len());
            break;
        }
        cursor += line.len();
    }

    let Some(closing_offset) = closing_offset else {
        return Err(DocumentStoreError::Corrupt {
            path: path.to_path_buf(),
            reason: "frontmatter has no closing delimiter".to_owned(),
        });
    };
    let body_start = body_start.expect("closing delimiter always has body offset");
    let yaml = &after_opening[..closing_offset];
    let value: serde_yaml::Value =
        serde_yaml::from_str(yaml).map_err(|source| DocumentStoreError::Corrupt {
            path: path.to_path_buf(),
            reason: source.to_string(),
        })?;
    let mapping = value
        .as_mapping()
        .ok_or_else(|| DocumentStoreError::Corrupt {
            path: path.to_path_buf(),
            reason: "frontmatter must be a YAML mapping".to_owned(),
        })?;

    let mut frontmatter = BTreeMap::new();
    for (key, value) in mapping {
        let key = key.as_str().ok_or_else(|| DocumentStoreError::Corrupt {
            path: path.to_path_buf(),
            reason: "frontmatter keys must be strings".to_owned(),
        })?;
        frontmatter.insert(key.to_owned(), value.clone());
    }

    Ok((frontmatter, after_opening[body_start..].to_owned()))
}
