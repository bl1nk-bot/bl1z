use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub type PropertyValue = serde_yaml::Value;

#[derive(Debug, PartialEq)]
pub struct Document {
    pub path: PathBuf,
    pub filename: String,
    pub body: String,
    pub frontmatter: BTreeMap<String, PropertyValue>,
    pub links: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceSpec {
    Vault,
    Root(PathBuf),
}

#[derive(Debug, PartialEq)]
pub struct Dataset {
    pub documents: Vec<Document>,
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
    DestinationExists {
        path: PathBuf,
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
            Self::DestinationExists { path } => {
                write!(
                    formatter,
                    "restore destination already exists: {}",
                    path.display()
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

    pub fn list(&self, source: &SourceSpec) -> Result<Dataset, DocumentStoreError> {
        let relative_root = match source {
            SourceSpec::Vault => PathBuf::new(),
            SourceSpec::Root(path) => path.clone(),
        };
        self.validate_relative_path(&relative_root)?;

        let canonical_root = self
            .root
            .canonicalize()
            .map_err(|source| DocumentStoreError::Io {
                path: self.root.clone(),
                source,
            })?;
        let scan_root = self.root.join(&relative_root);
        if !scan_root
            .canonicalize()
            .map(|path| path.starts_with(&canonical_root))
            .unwrap_or(false)
        {
            return Err(DocumentStoreError::UnsafePath {
                path: relative_root,
                reason: "path escapes workspace root".to_owned(),
            });
        }
        let mut paths = Vec::new();
        collect_markdown_paths(&scan_root, &relative_root, &canonical_root, &mut paths)?;
        paths.sort();

        paths
            .into_iter()
            .map(|path| self.read(&path))
            .collect::<Result<Vec<_>, _>>()
            .map(|documents| Dataset { documents })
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

        let canonical_root = self.canonical_root()?;
        let canonical_parent = parent
            .canonicalize()
            .map_err(|source| DocumentStoreError::Io {
                path: document.path.clone(),
                source,
            })?;
        if !canonical_parent.starts_with(&canonical_root) {
            return Err(DocumentStoreError::UnsafePath {
                path: document.path.clone(),
                reason: "path escapes workspace root".to_owned(),
            });
        }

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
        let contents = if document.frontmatter.is_empty() {
            document.body.clone()
        } else {
            format!("---\n{yaml}---\n{}", document.body)
        };
        let filename = document
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| DocumentStoreError::UnsafePath {
                path: document.path.clone(),
                reason: "filename is not valid UTF-8".to_owned(),
            })?;
        let temporary_path = parent.join(format!(".{filename}.tmp"));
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

    pub fn trash(&self, relative_path: &Path) -> Result<PathBuf, DocumentStoreError> {
        self.validate_relative_path(relative_path)?;
        let source = self.root.join(relative_path);
        let canonical_root = self.canonical_root()?;
        let canonical_source = source
            .canonicalize()
            .map_err(|source| DocumentStoreError::Io {
                path: relative_path.to_path_buf(),
                source,
            })?;
        if !canonical_source.starts_with(&canonical_root) {
            return Err(DocumentStoreError::UnsafePath {
                path: relative_path.to_path_buf(),
                reason: "path escapes workspace root".to_owned(),
            });
        }
        if !source.is_file() {
            return Err(DocumentStoreError::Io {
                path: relative_path.to_path_buf(),
                source: std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "document is not a file",
                ),
            });
        }
        self.read(relative_path)?;

        let trash_root = self.root.join(".trash");
        fs::create_dir_all(&trash_root).map_err(|source| DocumentStoreError::Io {
            path: trash_root.clone(),
            source,
        })?;
        let canonical_trash_root =
            trash_root
                .canonicalize()
                .map_err(|source| DocumentStoreError::Io {
                    path: trash_root.clone(),
                    source,
                })?;
        if !canonical_trash_root.starts_with(&canonical_root) {
            return Err(DocumentStoreError::UnsafePath {
                path: trash_root,
                reason: "trash directory escapes workspace root".to_owned(),
            });
        }

        let entry = unique_trash_entry(&canonical_trash_root, relative_path);
        fs::create_dir(&entry).map_err(|source| DocumentStoreError::Io {
            path: entry.clone(),
            source,
        })?;
        let metadata_path = entry.join("metadata.yaml");
        let payload_path = entry.join("payload");
        let mut metadata = serde_yaml::Mapping::new();
        metadata.insert(
            serde_yaml::Value::String("path".to_owned()),
            serde_yaml::Value::String(relative_path.to_string_lossy().into_owned()),
        );
        metadata.insert(
            serde_yaml::Value::String("filename".to_owned()),
            serde_yaml::Value::String(
                relative_path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default()
                    .to_owned(),
            ),
        );
        let metadata_contents = serde_yaml::to_string(&serde_yaml::Value::Mapping(metadata))
            .map_err(|source| DocumentStoreError::Corrupt {
                path: relative_path.to_path_buf(),
                reason: source.to_string(),
            })?;
        if let Err(source) = fs::write(&metadata_path, metadata_contents) {
            let _ = fs::remove_dir_all(&entry);
            return Err(DocumentStoreError::Io {
                path: metadata_path,
                source,
            });
        }
        if let Err(source) = fs::rename(&source, &payload_path) {
            let _ = fs::remove_dir_all(&entry);
            return Err(DocumentStoreError::Io {
                path: relative_path.to_path_buf(),
                source,
            });
        }
        Ok(entry)
    }

    pub fn restore(&self, trash_entry: &Path) -> Result<(), DocumentStoreError> {
        let canonical_root = self.canonical_root()?;
        let trash_root = self.root.join(".trash");
        let canonical_trash_root =
            trash_root
                .canonicalize()
                .map_err(|source| DocumentStoreError::Io {
                    path: trash_root.clone(),
                    source,
                })?;
        if !canonical_trash_root.starts_with(&canonical_root) {
            return Err(DocumentStoreError::UnsafePath {
                path: trash_root,
                reason: "trash directory escapes workspace root".to_owned(),
            });
        }
        let entry = if trash_entry.is_absolute() {
            trash_entry.to_path_buf()
        } else {
            self.root.join(trash_entry)
        };
        let canonical_entry = entry
            .canonicalize()
            .map_err(|source| DocumentStoreError::Io {
                path: trash_entry.to_path_buf(),
                source,
            })?;
        if !canonical_entry.starts_with(&canonical_trash_root)
            || canonical_entry == canonical_trash_root
        {
            return Err(DocumentStoreError::UnsafePath {
                path: trash_entry.to_path_buf(),
                reason: "trash entry is outside .trash".to_owned(),
            });
        }
        let metadata_path = canonical_entry.join("metadata.yaml");
        let payload_path = canonical_entry.join("payload");
        let metadata_raw =
            fs::read_to_string(&metadata_path).map_err(|source| DocumentStoreError::Io {
                path: metadata_path.clone(),
                source,
            })?;
        let metadata: serde_yaml::Value =
            serde_yaml::from_str(&metadata_raw).map_err(|source| DocumentStoreError::Corrupt {
                path: metadata_path.clone(),
                reason: source.to_string(),
            })?;
        let original = metadata
            .get("path")
            .and_then(serde_yaml::Value::as_str)
            .ok_or_else(|| DocumentStoreError::Corrupt {
                path: metadata_path.clone(),
                reason: "trash metadata has no path".to_owned(),
            })?;
        let original = PathBuf::from(original);
        self.validate_relative_path(&original)?;
        let destination = self.root.join(&original);
        if fs::symlink_metadata(&destination).is_ok() {
            return Err(DocumentStoreError::DestinationExists { path: original });
        }
        let parent = destination
            .parent()
            .ok_or_else(|| DocumentStoreError::UnsafePath {
                path: original.clone(),
                reason: "restore destination has no parent directory".to_owned(),
            })?;
        fs::create_dir_all(parent).map_err(|source| DocumentStoreError::Io {
            path: original.clone(),
            source,
        })?;
        let canonical_parent = parent
            .canonicalize()
            .map_err(|source| DocumentStoreError::Io {
                path: original.clone(),
                source,
            })?;
        if !canonical_parent.starts_with(&canonical_root) {
            return Err(DocumentStoreError::UnsafePath {
                path: original,
                reason: "restore destination escapes workspace root".to_owned(),
            });
        }
        fs::rename(&payload_path, &destination).map_err(|source| DocumentStoreError::Io {
            path: destination.clone(),
            source,
        })?;
        fs::remove_dir_all(&canonical_entry).map_err(|source| DocumentStoreError::Io {
            path: canonical_entry,
            source,
        })?;
        Ok(())
    }

    fn canonical_root(&self) -> Result<PathBuf, DocumentStoreError> {
        self.root
            .canonicalize()
            .map_err(|source| DocumentStoreError::Io {
                path: self.root.clone(),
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

fn collect_markdown_paths(
    directory: &Path,
    relative_directory: &Path,
    canonical_root: &Path,
    paths: &mut Vec<PathBuf>,
) -> Result<(), DocumentStoreError> {
    let entries = fs::read_dir(directory).map_err(|source| DocumentStoreError::Io {
        path: relative_directory.to_path_buf(),
        source,
    })?;

    for entry in entries {
        let entry = entry.map_err(|source| DocumentStoreError::Io {
            path: relative_directory.to_path_buf(),
            source,
        })?;
        let filename = entry.file_name();
        let relative_path = relative_directory.join(&filename);
        let entry_path = entry.path();
        let metadata =
            fs::symlink_metadata(&entry_path).map_err(|source| DocumentStoreError::Io {
                path: relative_path.clone(),
                source,
            })?;

        if metadata.file_type().is_symlink() {
            let Ok(canonical_path) = entry_path.canonicalize() else {
                continue;
            };
            if !canonical_path.starts_with(canonical_root) {
                continue;
            }
            if canonical_path.is_file()
                && entry_path
                    .extension()
                    .is_some_and(|extension| extension == "md")
            {
                paths.push(relative_path);
            }
            continue;
        }

        if metadata.is_dir() {
            collect_markdown_paths(&entry_path, &relative_path, canonical_root, paths)?;
        } else if metadata.is_file()
            && entry_path
                .extension()
                .is_some_and(|extension| extension == "md")
        {
            paths.push(relative_path);
        }
    }

    Ok(())
}

fn unique_trash_entry(trash_root: &Path, relative_path: &Path) -> PathBuf {
    let filename = relative_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("document");
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let mut entry = trash_root.join(format!("{timestamp}-{filename}"));
    let mut suffix = 0;
    while entry.exists() {
        suffix += 1;
        entry = trash_root.join(format!("{timestamp}-{suffix}-{filename}"));
    }
    entry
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
