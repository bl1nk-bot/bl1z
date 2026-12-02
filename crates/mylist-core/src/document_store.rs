use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub type PropertyValue = serde_yaml::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub target: String,
    pub alias: Option<String>,
    pub embed: bool,
}

#[derive(Debug, PartialEq)]
pub struct Document {
    pub path: PathBuf,
    pub filename: String,
    pub body: String,
    pub frontmatter: BTreeMap<String, PropertyValue>,
    pub links: Vec<Link>,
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

#[derive(Debug, PartialEq, Eq)]
pub enum CleanupStatus {
    Complete,
    Pending { entry: PathBuf, reason: String },
}

impl CleanupStatus {
    pub fn is_complete(&self) -> bool {
        matches!(self, Self::Complete)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct RestoreReceipt {
    pub destination: PathBuf,
    pub cleanup: CleanupStatus,
}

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
        let links = parse_links(&body);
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
            links,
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
            .and_then(|()| fs::rename(&temporary_path, &path))
            .and_then(|()| sync_directory(parent));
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
        })?;

        // Rename owns the one backlink policy: exact vault-relative Markdown and
        // Obsidian targets are rewritten; external URLs and unrelated text stay put.
        self.update_links_after_rename(from, to)?;
        Ok(())
    }

    fn update_links_after_rename(&self, from: &Path, to: &Path) -> Result<(), DocumentStoreError> {
        let old_with_extension = from.to_string_lossy();
        let old_without_extension = from
            .with_extension("")
            .to_string_lossy()
            .trim_end_matches('.')
            .to_owned();
        let new_with_extension = to.to_string_lossy();
        let new_without_extension = to
            .with_extension("")
            .to_string_lossy()
            .trim_end_matches('.')
            .to_owned();
        let old_basename = from
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let new_basename = to
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or_default();

        let documents = self.list(&SourceSpec::Vault)?.documents;
        for document in documents {
            let path = self.root.join(&document.path);
            let raw = fs::read_to_string(&path).map_err(|source| DocumentStoreError::Io {
                path: document.path.clone(),
                source,
            })?;
            let rewritten = rewrite_link_targets(
                &raw,
                &old_with_extension,
                &old_without_extension,
                &new_with_extension,
                &new_without_extension,
                old_basename,
                new_basename,
            );
            if rewritten != raw {
                let temporary_path =
                    path.with_file_name(format!(".{}.links.tmp", document.filename));
                let mut temporary = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&temporary_path)
                    .map_err(|source| DocumentStoreError::Io {
                        path: temporary_path.clone(),
                        source,
                    })?;
                let result = temporary
                    .write_all(rewritten.as_bytes())
                    .and_then(|()| temporary.sync_all())
                    .and_then(|()| fs::rename(&temporary_path, &path));
                if let Err(source) = result {
                    let _ = fs::remove_file(&temporary_path);
                    return Err(DocumentStoreError::Io {
                        path: document.path,
                        source,
                    });
                }
            }
        }
        Ok(())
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
        let metadata_temp_path = entry.join(".metadata.yaml.tmp");
        let metadata_write_result = (|| -> std::io::Result<()> {
            let mut metadata_temp = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&metadata_temp_path)?;
            metadata_temp.write_all(metadata_contents.as_bytes())?;
            metadata_temp.sync_all()?;
            fs::rename(&metadata_temp_path, &metadata_path)?;
            sync_directory(&entry)
        })();
        if let Err(source) = metadata_write_result {
            let _ = fs::remove_file(&metadata_temp_path);
            let _ = fs::remove_dir_all(&entry);
            return Err(DocumentStoreError::Io {
                path: metadata_path.clone(),
                source,
            });
        }
        if let Err(source) = fs::rename(&source, &payload_path) {
            return Err(DocumentStoreError::Io {
                path: relative_path.to_path_buf(),
                source,
            });
        }
        if let Some(source_parent) = source.parent() {
            sync_directory(source_parent).map_err(|source| DocumentStoreError::Io {
                path: relative_path.to_path_buf(),
                source,
            })?;
        }
        sync_directory(&entry).map_err(|source| DocumentStoreError::Io {
            path: entry.clone(),
            source,
        })?;
        sync_directory(&canonical_trash_root).map_err(|source| DocumentStoreError::Io {
            path: canonical_trash_root,
            source,
        })?;
        Ok(entry)
    }

    pub fn restore(&self, trash_entry: &Path) -> Result<RestoreReceipt, DocumentStoreError> {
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
        let canonical_entry = entry.canonicalize().map_err(|source| {
            if source.kind() == std::io::ErrorKind::NotFound {
                DocumentStoreError::Missing {
                    path: trash_entry.to_path_buf(),
                }
            } else {
                DocumentStoreError::Io {
                    path: trash_entry.to_path_buf(),
                    source,
                }
            }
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
        let metadata_raw = fs::read_to_string(&metadata_path).map_err(|source| {
            if source.kind() == std::io::ErrorKind::NotFound {
                DocumentStoreError::Missing {
                    path: metadata_path.clone(),
                }
            } else {
                DocumentStoreError::Io {
                    path: metadata_path.clone(),
                    source,
                }
            }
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
        fs::rename(&payload_path, &destination).map_err(|source| {
            if source.kind() == std::io::ErrorKind::NotFound {
                DocumentStoreError::Missing {
                    path: payload_path.clone(),
                }
            } else {
                DocumentStoreError::Io {
                    path: destination.clone(),
                    source,
                }
            }
        })?;
        sync_directory(parent).map_err(|source| DocumentStoreError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
        let cleanup = match fs::remove_dir_all(&canonical_entry) {
            Ok(()) => CleanupStatus::Complete,
            Err(source) => CleanupStatus::Pending {
                entry: canonical_entry,
                reason: source.to_string(),
            },
        };
        Ok(RestoreReceipt {
            destination: original,
            cleanup,
        })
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

fn parse_links(body: &str) -> Vec<Link> {
    let mut links = Vec::new();
    let mut cursor = 0;
    while cursor < body.len() {
        let wiki = body[cursor..]
            .find("[[")
            .map(|offset| (cursor + offset, true));
        let markdown = body[cursor..]
            .find("](")
            .map(|offset| (cursor + offset, false));
        let Some((start, is_wiki)) = [wiki, markdown]
            .into_iter()
            .flatten()
            .min_by_key(|(position, _)| *position)
        else {
            break;
        };

        if is_wiki {
            let content_start = start + 2;
            let Some(end_offset) = body[content_start..].find("]]") else {
                break;
            };
            let content = &body[content_start..content_start + end_offset];
            let (target, alias) = content
                .split_once('|')
                .map_or((content, None), |(target, alias)| (target, Some(alias)));
            if !target.is_empty() {
                links.push(Link {
                    target: target.to_owned(),
                    alias: alias.map(str::to_owned),
                    embed: start > 0 && body.as_bytes()[start - 1] == b'!',
                });
            }
            cursor = content_start + end_offset + 2;
        } else {
            let target_start = start + 2;
            let Some(end_offset) = body[target_start..].find(')') else {
                break;
            };
            let target = body[target_start..target_start + end_offset]
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .trim_matches('<');
            if is_internal_link(target) {
                links.push(Link {
                    target: target.trim_end_matches('>').to_owned(),
                    alias: previous_markdown_label(body, start),
                    embed: false,
                });
            }
            cursor = target_start + end_offset + 1;
        }
    }
    links
}

fn previous_markdown_label(body: &str, destination_start: usize) -> Option<String> {
    let prefix = &body[..destination_start];
    let label_start = prefix.rfind('[')? + 1;
    Some(prefix[label_start..].to_owned())
}

fn is_internal_link(target: &str) -> bool {
    !target.is_empty()
        && !target.starts_with('#')
        && !target.starts_with('/')
        && !target.contains("://")
        && !target.starts_with("mailto:")
}

fn rewrite_link_targets(
    raw: &str,
    old_with_extension: &str,
    old_without_extension: &str,
    new_with_extension: &str,
    new_without_extension: &str,
    old_basename: &str,
    new_basename: &str,
) -> String {
    let mut rewritten = String::with_capacity(raw.len());
    let mut cursor = 0;
    while cursor < raw.len() {
        let wiki = raw[cursor..]
            .find("[[")
            .map(|offset| (cursor + offset, true));
        let markdown = raw[cursor..]
            .find("](")
            .map(|offset| (cursor + offset, false));
        let Some((start, is_wiki)) = [wiki, markdown]
            .into_iter()
            .flatten()
            .min_by_key(|(position, _)| *position)
        else {
            rewritten.push_str(&raw[cursor..]);
            break;
        };
        rewritten.push_str(&raw[cursor..start]);
        let (open, close) = if is_wiki { (2, "]]") } else { (2, ")") };
        let content_start = start + open;
        let Some(end_offset) = raw[content_start..].find(close) else {
            rewritten.push_str(&raw[start..]);
            break;
        };
        rewritten.push_str(&raw[start..content_start]);
        let content = &raw[content_start..content_start + end_offset];
        let (target, suffix) = if is_wiki {
            content
                .split_once('|')
                .map_or((content, ""), |(target, suffix)| (target, suffix))
        } else {
            (content, "")
        };
        let replacement = match target {
            value if value == old_with_extension => new_with_extension,
            value if value == old_without_extension => new_without_extension,
            value if value == old_basename => new_basename,
            _ => target,
        };
        rewritten.push_str(replacement);
        if is_wiki && !suffix.is_empty() {
            rewritten.push('|');
            rewritten.push_str(suffix);
        }
        rewritten.push_str(close);
        cursor = content_start + end_offset + close.len();
    }
    rewritten
}

// On Unix, syncing the directory makes a completed rename durable across a
// crash. Other platforms retain atomic namespace semantics but do not promise
// directory fsync through this API.
#[cfg(unix)]
fn sync_directory(path: &Path) -> std::io::Result<()> {
    fs::File::open(path)?.sync_all()
}

#[cfg(not(unix))]
fn sync_directory(_path: &Path) -> std::io::Result<()> {
    Ok(())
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
