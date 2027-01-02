use crate::atomic_file::sync_directory;
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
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
    /// ไฟล์ที่ข้ามไปเพราะส่วนหัวอ่านไม่ได้
    pub skipped: Vec<PathBuf>,
}
/// หลักฐานว่าไฟล์บนดิสก์เป็นเวอร์ชันเดียวกับที่เราเปิดมา
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint {
    pub modified: Option<std::time::SystemTime>,
    pub len: u64,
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
    /// ไฟล์บนดิสก์เปลี่ยนไปหลังเปิด (มีคน/เครื่องมืออื่นแก้) — ไม่เขียนทับ
    Conflict {
        path: PathBuf,
    },
}
impl fmt::Display for DocumentStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { path } => write!(f, "document is missing: {}", path.display()),
            Self::Corrupt { path, reason } => {
                write!(f, "document is corrupt ({}): {}", path.display(), reason)
            }
            Self::UnsafePath { path, reason } => {
                write!(f, "unsafe document path ({}): {}", path.display(), reason)
            }
            Self::DestinationExists { path } => {
                write!(f, "destination already exists: {}", path.display())
            }
            Self::Io { path, source } => write!(f, "I/O error ({}): {source}", path.display()),
            Self::Conflict { path } => write!(
                f,
                "document changed on disk since it was opened: {}",
                path.display()
            ),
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

    /// มีไฟล์ `relative` ที่ [`DocumentStore::read`] เปิดได้ใน workspace หรือไม่ (ใช้กฎกัน path เดียวกัน)
    ///
    /// # Arguments
    ///
    /// * `relative` - path ของไฟล์จากราก workspace
    ///
    /// # Returns
    ///
    /// `true` เมื่อเป็นไฟล์ที่อยู่ใน workspace จริง; `false` เมื่อไม่มี เป็นโฟลเดอร์
    /// หรือ path ออกนอก workspace (`../`, path เต็ม, symlink ที่ชี้ออกไป)
    ///
    /// # Examples
    ///
    /// ```
    /// use bl1z_core::DocumentStore;
    /// use std::path::Path;
    ///
    /// let dir = std::env::temp_dir().join(format!("has-file-doc-{}", std::process::id()));
    /// std::fs::create_dir_all(dir.join("vault")).unwrap();
    /// std::fs::write(dir.join("vault/a.md"), "").unwrap();
    /// std::fs::write(dir.join("outside.md"), "").unwrap();
    /// let store = DocumentStore::new(dir.join("vault"));
    /// assert!(store.has_file(Path::new("a.md")));
    /// assert!(!store.has_file(Path::new("../outside.md")));
    /// assert!(!store.has_file(Path::new("missing.md")));
    /// std::fs::remove_dir_all(&dir).unwrap();
    /// ```
    pub fn has_file(&self, relative: &Path) -> bool {
        self.checked_existing_path(relative)
            .is_ok_and(|path| path.is_file())
    }

    pub fn read(&self, relative: &Path) -> Result<Document, DocumentStoreError> {
        self.validate_relative_path(relative)?;
        let safe = self.checked_existing_path(relative)?;
        let raw = fs::read_to_string(&safe).map_err(|source| DocumentStoreError::Io {
            path: relative.to_path_buf(),
            source,
        })?;
        let (frontmatter, body) = parse_markdown(relative, &raw)?;
        let links = parse_links(&body);
        let filename = relative
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| self.unsafe_path(relative, "filename is not valid UTF-8"))?
            .to_owned();
        Ok(Document {
            path: relative.to_path_buf(),
            filename,
            body,
            frontmatter,
            links,
        })
    }

    /// ไฟล์ Markdown ทั้งหมดใน vault (ข้ามโฟลเดอร์และไฟล์ที่ขึ้นต้นด้วย `.`)
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// path สัมพัทธ์จากราก vault เรียงตามชื่อ โดยไม่อ่านเนื้อหาไฟล์
    ///
    /// # Examples
    ///
    /// ```
    /// let dir = tempfile::tempdir().unwrap();
    /// std::fs::write(dir.path().join("a.md"), "").unwrap();
    /// let store = bl1z_core::DocumentStore::new(dir.path());
    /// assert_eq!(store.markdown_files().unwrap().len(), 1);
    /// ```
    pub fn markdown_files(&self) -> Result<Vec<PathBuf>, DocumentStoreError> {
        let root = self.canonical_root()?;
        let mut paths = Vec::new();
        collect_markdown_paths(&root, Path::new(""), &root, &mut paths)?;
        paths.retain(|path| {
            !path
                .components()
                .any(|part| part.as_os_str().to_string_lossy().starts_with('.'))
        });
        paths.sort();
        Ok(paths)
    }

    /// อ่านเนื้อหาดิบทั้งไฟล์ (รวม frontmatter)
    ///
    /// # Arguments
    ///
    /// * `relative` - path จากราก vault
    ///
    /// # Returns
    ///
    /// ข้อความในไฟล์ หรือ error เมื่อไม่มีไฟล์หรือ path ออกนอก vault
    ///
    /// # Examples
    ///
    /// ```
    /// let dir = tempfile::tempdir().unwrap();
    /// std::fs::write(dir.path().join("a.md"), "hi").unwrap();
    /// let store = bl1z_core::DocumentStore::new(dir.path());
    /// assert_eq!(store.read_text("a.md".as_ref()).unwrap(), "hi");
    /// ```
    pub fn read_text(&self, relative: &Path) -> Result<String, DocumentStoreError> {
        self.validate_relative_path(relative)?;
        let safe = self.checked_existing_path(relative)?;
        fs::read_to_string(safe).map_err(|source| DocumentStoreError::Io {
            path: relative.to_path_buf(),
            source,
        })
    }

    /// เขียนเนื้อหาดิบทั้งไฟล์แบบ atomic สร้างโฟลเดอร์แม่ให้
    ///
    /// # Arguments
    ///
    /// * `relative` - path จากราก vault
    /// * `text` - เนื้อหาใหม่ทั้งไฟล์
    /// * `overwrite` - `false` = มีไฟล์อยู่แล้วเป็น error
    ///
    /// # Returns
    ///
    /// `Ok(())` หรือ error โดยไฟล์เดิมไม่ถูกแตะ
    ///
    /// # Examples
    ///
    /// ```
    /// let dir = tempfile::tempdir().unwrap();
    /// let store = bl1z_core::DocumentStore::new(dir.path());
    /// store.write_text("n/a.md".as_ref(), "hi", false).unwrap();
    /// assert!(store.write_text("n/a.md".as_ref(), "x", false).is_err());
    /// assert!(store.write_text("../a.md".as_ref(), "x", true).is_err());
    /// ```
    pub fn write_text(
        &self,
        relative: &Path,
        text: &str,
        overwrite: bool,
    ) -> Result<(), DocumentStoreError> {
        self.validate_relative_path(relative)?;
        let io = |source| DocumentStoreError::Io {
            path: relative.to_path_buf(),
            source,
        };
        let path = self.root.join(relative);
        if fs::symlink_metadata(&path).is_ok() {
            self.checked_existing_path(relative)?;
            if !overwrite {
                return Err(DocumentStoreError::DestinationExists {
                    path: relative.to_path_buf(),
                });
            }
        } else {
            let parent = self.checked_parent_for_create(relative)?;
            fs::create_dir_all(parent).map_err(io)?;
            self.checked_parent_for_create(relative)?;
        }
        self.snapshot(relative, text.as_bytes(), std::time::Duration::ZERO);
        crate::atomic_file::replace(&path, text.as_bytes()).map_err(io)
    }

    pub fn list(&self, source: &SourceSpec) -> Result<Dataset, DocumentStoreError> {
        let relative = match source {
            SourceSpec::Vault => PathBuf::new(),
            SourceSpec::Root(p) => p.clone(),
        };
        self.validate_relative_path(&relative)?;
        let scan = self.checked_existing_path(&relative)?;
        let root = self.canonical_root()?;
        let mut paths = Vec::new();
        collect_markdown_paths(&scan, &relative, &root, &mut paths)?;
        paths.sort();

        let (mut documents, mut skipped) = (Vec::new(), Vec::new());
        for path in paths {
            match self.read(&path) {
                Ok(document) => documents.push(document),
                Err(error @ DocumentStoreError::Corrupt { .. }) => {
                    crate::log::write(&error.to_string());
                    skipped.push(path);
                }
                Err(error) => return Err(error),
            }
        }
        Ok(Dataset { documents, skipped })
    }

    /// ลายนิ้วมือของไฟล์บนดิสก์ — ใช้ตรวจว่าไฟล์ถูกแก้จากข้างนอกก่อนเขียนทับ
    pub fn fingerprint(&self, relative: &Path) -> Option<Fingerprint> {
        let metadata = fs::metadata(self.root.join(relative)).ok()?;
        Some(Fingerprint {
            modified: metadata.modified().ok(),
            len: metadata.len(),
        })
    }

    /// เขียนโดยยืนยันว่าไฟล์บนดิสก์ยังเหมือนตอนเปิด (`expected`)
    ///
    /// `None` = ไม่ตรวจ (ใช้ตอนสร้างไฟล์ใหม่หรือผู้เรียกไม่ได้เปิดมาก่อน)
    pub fn write_checked(
        &self,
        document: &Document,
        expected: Option<Fingerprint>,
    ) -> Result<(), DocumentStoreError> {
        if let Some(expected) = expected {
            let current = self.fingerprint(&document.path);
            if current != Some(expected) {
                return Err(DocumentStoreError::Conflict {
                    path: document.path.clone(),
                });
            }
        }
        self.write_keeping(document, std::time::Duration::from_secs(300))
    }

    pub fn write(&self, document: &Document) -> Result<(), DocumentStoreError> {
        self.write_keeping(document, std::time::Duration::ZERO)
    }

    /// เก็บเนื้อหาเดิมก่อนเขียนทับ; เก็บไม่ได้ = ลง log แล้วเขียนต่อ (งานใหม่ของผู้ใช้ต้องไม่หาย)
    fn snapshot(&self, relative: &Path, new: &[u8], min_age: std::time::Duration) {
        let Ok(old) = fs::read(self.root.join(relative)) else {
            return;
        };
        if old == new {
            return;
        }
        if let Err(error) = crate::history::record(&self.root, relative, &old, min_age) {
            crate::log::write(&format!("history: {}: {error}", relative.display()));
        }
    }

    fn write_keeping(
        &self,
        document: &Document,
        min_age: std::time::Duration,
    ) -> Result<(), DocumentStoreError> {
        self.validate_relative_path(&document.path)?;
        if document
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .is_none()
        {
            return Err(self.unsafe_path(&document.path, "filename is not valid UTF-8"));
        }
        let path = self.root.join(&document.path);
        let existing_frontmatter = match fs::symlink_metadata(&path) {
            // ไฟล์เดิมต้องผ่านการตรวจความปลอดภัยและอ่านได้ก่อนถูกเขียนทับ
            // (สิทธิ์ไฟล์เดิมคงไว้โดย atomic_file)
            Ok(_) => {
                let safe = self.checked_existing_path(&document.path)?;
                self.read(&document.path)?;
                let raw = fs::read_to_string(&safe).map_err(|source| DocumentStoreError::Io {
                    path: document.path.clone(),
                    source,
                })?;
                let (parsed, _) = parse_markdown(&document.path, &raw)?;
                raw_frontmatter_block(&raw).map(|block| (block.to_owned(), parsed))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(source) => {
                return Err(DocumentStoreError::Io {
                    path: document.path.clone(),
                    source,
                });
            }
        };
        let parent = self.checked_parent_for_create(&document.path)?;
        fs::create_dir_all(&parent).map_err(|source| DocumentStoreError::Io {
            path: document.path.clone(),
            source,
        })?;
        self.checked_parent_for_create(&document.path)?;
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
        let yaml_block = match &existing_frontmatter {
            // ค่า property ไม่เปลี่ยน → คงบล็อกเดิมเป๊ะ (comment + ลำดับ key อยู่ครบ)
            Some((block, parsed)) if *parsed == document.frontmatter => block.clone(),
            _ if document.frontmatter.is_empty() => String::new(),
            Some((block, parsed)) => patch_frontmatter(block, parsed, &document.frontmatter)
                .unwrap_or_else(|| format!("---\n{yaml}---\n")),
            None => format!("---\n{yaml}---\n"),
        };
        // บล็อกเดิมอาจไม่มี \n ปิดท้าย (ไฟล์ที่จบที่ delimiter) — ต้องกันไม่ให้ไปติดกับ body
        let mut contents = yaml_block;
        if !contents.is_empty() && !contents.ends_with('\n') {
            contents.push('\n');
        }
        contents.push_str(&document.body);
        self.snapshot(&document.path, contents.as_bytes(), min_age);
        crate::atomic_file::replace(&path, contents.as_bytes()).map_err(|source| {
            DocumentStoreError::Io {
                path: document.path.clone(),
                source,
            }
        })?;
        Ok(())
    }

    pub fn rename(&self, from: &Path, to: &Path) -> Result<(), DocumentStoreError> {
        self.validate_relative_path(from)?;
        self.validate_relative_path(to)?;
        self.reject_non_symlink_regular_file(from)?;
        let source = self.checked_existing_path(from)?;
        self.read(from)?;
        let destination = self.root.join(to);
        let parent = self.checked_parent_for_create(to)?;
        fs::create_dir_all(&parent).map_err(|source| DocumentStoreError::Io {
            path: to.to_path_buf(),
            source,
        })?;
        self.checked_parent_for_create(to)?;
        if fs::symlink_metadata(&destination).is_ok() {
            if let Ok(canonical) = destination.canonicalize()
                && !canonical.starts_with(self.canonical_root()?)
            {
                return Err(self.unsafe_path(to, "path escapes workspace root"));
            }
            return Err(DocumentStoreError::DestinationExists {
                path: to.to_path_buf(),
            });
        }
        // อ่าน backlink ทั้งหมดก่อนย้ายไฟล์ เป็น preflight โดยเจตนา:
        // backlink ที่เสียต้องไม่ทำให้ rename กลายเป็นเอกสารต้นทางหาย
        // อ่านข้อความดิบ: โน้ตอื่นที่ส่วนหัวเสียต้องไม่ทำให้เปลี่ยนชื่อไม่ได้
        let mut replacements = Vec::new();
        let mut source_replacement = None;
        for relative in self.markdown_files()? {
            let is_source = relative == from;
            let path = if is_source {
                source.clone()
            } else {
                self.checked_existing_path(&relative)?
            };
            let raw = fs::read_to_string(&path).map_err(|source| DocumentStoreError::Io {
                path: relative.clone(),
                source,
            })?;
            let rewritten = rewrite_document_links(&raw, &relative, from, to, &self.root)?;
            if rewritten != raw {
                if is_source {
                    source_replacement = Some((to.to_path_buf(), destination.clone(), rewritten));
                } else {
                    replacements.push((relative, path, rewritten));
                }
            }
        }
        if let Some(replacement) = source_replacement {
            replacements.push(replacement);
        }
        for (relative, _, rewritten) in &replacements {
            let before_move = if relative == to { from } else { relative };
            self.snapshot(before_move, rewritten.as_bytes(), std::time::Duration::ZERO);
        }
        atomic_move_no_replace(&source, &destination).map_err(|source_error| {
            if source_error.kind() == std::io::ErrorKind::AlreadyExists {
                DocumentStoreError::DestinationExists {
                    path: to.to_path_buf(),
                }
            } else {
                DocumentStoreError::Io {
                    path: from.to_path_buf(),
                    source: source_error,
                }
            }
        })?;
        if let Err(error) = self.apply_replacements(&replacements) {
            let _ = fs::rename(&destination, &source);
            return Err(error);
        }
        // ณ จุดนี้ move และการแทน backlink commit ไปแล้ว directory sync ล้มเหลวจึง
        // คืนเป็น "ยังไม่เกิด" ไม่ได้: caller อาจ retry แล้วเจอ `Missing` ทั้งที่ rename สำเร็จ
        // durability เป็น best-effort ตรงนี้ ระบบไฟล์ยังรายงาน move ที่ commit แล้วให้ caller
        // ไอคอนที่เลือกไว้ตามไฟล์ไปด้วย
        let (old, new) = (from.to_string_lossy(), to.to_string_lossy());
        let moved = crate::state::icons(&self.root).and_then(|all| match all.get(old.as_ref()) {
            Some(icon) => crate::state::set_icon(&self.root, &new, Some(icon))
                .and_then(|()| crate::state::set_icon(&self.root, &old, None)),
            None => Ok(()),
        });
        if let Err(error) = moved {
            crate::log::write(&error);
        }
        if let Err(error) = crate::history::rename(&self.root, from, to) {
            crate::log::write(&format!("history: {}: {error}", from.display()));
        }
        let _ = sync_directory(source.parent().unwrap_or(&self.root));
        if destination.parent() != source.parent() {
            let _ = sync_directory(destination.parent().unwrap_or(&self.root));
        }
        Ok(())
    }

    fn apply_replacements(
        &self,
        replacements: &[(PathBuf, PathBuf, String)],
    ) -> Result<(), DocumentStoreError> {
        for (relative, path, rewritten) in replacements {
            crate::atomic_file::replace(path, rewritten.as_bytes()).map_err(|source| {
                DocumentStoreError::Io {
                    path: relative.clone(),
                    source,
                }
            })?;
        }
        Ok(())
    }

    pub fn trash(&self, relative: &Path) -> Result<PathBuf, DocumentStoreError> {
        self.validate_relative_path(relative)?;
        self.reject_non_symlink_regular_file(relative)?;
        let source = self.checked_existing_path(relative)?;
        if !source.is_file() {
            return Err(self.io_error(
                relative,
                std::io::ErrorKind::InvalidInput,
                "document is not a file",
            ));
        }
        self.read(relative)?;
        let root = self.canonical_root()?;
        self.checked_parent_for_create(Path::new(".trash/entry"))?;
        fs::create_dir_all(self.root.join(".trash")).map_err(|source| DocumentStoreError::Io {
            path: self.root.join(".trash"),
            source,
        })?;
        let trash_root = self.checked_existing_path(Path::new(".trash"))?;
        if !trash_root.starts_with(&root) {
            return Err(self.unsafe_path(
                Path::new(".trash"),
                "trash directory escapes workspace root",
            ));
        }
        let entry = unique_trash_entry(&trash_root, relative);
        fs::create_dir(&entry).map_err(|source| DocumentStoreError::Io {
            path: entry.clone(),
            source,
        })?;
        let metadata_path = entry.join("metadata.yaml");
        let payload_path = entry.join("payload");
        let mut metadata = serde_yaml::Mapping::new();
        metadata.insert(
            serde_yaml::Value::String("path".into()),
            serde_yaml::Value::String(relative.to_string_lossy().into_owned()),
        );
        metadata.insert(
            serde_yaml::Value::String("filename".into()),
            serde_yaml::Value::String(
                relative
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .into(),
            ),
        );
        let text =
            serde_yaml::to_string(&serde_yaml::Value::Mapping(metadata)).map_err(|source| {
                DocumentStoreError::Corrupt {
                    path: relative.to_path_buf(),
                    reason: source.to_string(),
                }
            })?;
        let result = crate::atomic_file::replace(&metadata_path, text.as_bytes());
        if let Err(source) = result {
            let _ = fs::remove_dir_all(&entry);
            return Err(DocumentStoreError::Io {
                path: metadata_path,
                source,
            });
        }
        if let Err(source) = fs::rename(&source, &payload_path) {
            let _ = fs::remove_dir_all(&entry);
            return Err(DocumentStoreError::Io {
                path: relative.to_path_buf(),
                source,
            });
        }
        if let Some(parent) = source.parent() {
            sync_directory(parent).map_err(|source| DocumentStoreError::Io {
                path: relative.to_path_buf(),
                source,
            })?;
        }
        sync_directory(&entry).map_err(|source| DocumentStoreError::Io {
            path: entry.clone(),
            source,
        })?;
        sync_directory(&trash_root).map_err(|source| DocumentStoreError::Io {
            path: trash_root,
            source,
        })?;
        Ok(entry)
    }

    pub fn restore(&self, trash_entry: &Path) -> Result<RestoreReceipt, DocumentStoreError> {
        let root = self.canonical_root()?;
        let trash_root_path = self.root.join(".trash");
        let trash_root = self.checked_existing_path(Path::new(".trash"))?;
        if !trash_root.starts_with(&root) {
            return Err(self.unsafe_path(
                Path::new(".trash"),
                "trash directory escapes workspace root",
            ));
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
        if !canonical_entry.starts_with(&trash_root) || canonical_entry == trash_root {
            return Err(self.unsafe_path(trash_entry, "trash entry is outside .trash"));
        }
        let metadata_path = canonical_entry.join("metadata.yaml");
        let payload_path = canonical_entry.join("payload");
        reject_symlink(&metadata_path, &metadata_path)?;
        reject_regular_file(&payload_path, &payload_path)?;
        let raw = fs::read_to_string(&metadata_path)
            .map_err(|source| missing_or_io(&metadata_path, source))?;
        let metadata: serde_yaml::Value =
            serde_yaml::from_str(&raw).map_err(|source| DocumentStoreError::Corrupt {
                path: metadata_path.clone(),
                reason: source.to_string(),
            })?;
        let original = metadata
            .get("path")
            .and_then(serde_yaml::Value::as_str)
            .ok_or_else(|| DocumentStoreError::Corrupt {
                path: metadata_path.clone(),
                reason: "trash metadata has no path".into(),
            })?;
        let original = PathBuf::from(original);
        self.validate_relative_path(&original)?;
        let destination = self.root.join(&original);
        if fs::symlink_metadata(&destination).is_ok() {
            return Err(DocumentStoreError::DestinationExists { path: original });
        }
        let parent = self.checked_parent_for_create(&original)?;
        fs::create_dir_all(&parent).map_err(|source| DocumentStoreError::Io {
            path: original.clone(),
            source,
        })?;
        self.checked_parent_for_create(&original)?;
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
        sync_directory(&parent).map_err(|source| DocumentStoreError::Io {
            path: parent.clone(),
            source,
        })?;
        let cleanup = match fs::remove_dir_all(&canonical_entry) {
            Ok(()) => CleanupStatus::Complete,
            Err(source) => CleanupStatus::Pending {
                entry: canonical_entry,
                reason: source.to_string(),
            },
        };
        let _ = trash_root_path;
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
    fn unsafe_path(&self, path: &Path, reason: &str) -> DocumentStoreError {
        DocumentStoreError::UnsafePath {
            path: path.to_path_buf(),
            reason: reason.into(),
        }
    }
    fn io_error(&self, path: &Path, kind: std::io::ErrorKind, text: &str) -> DocumentStoreError {
        DocumentStoreError::Io {
            path: path.to_path_buf(),
            source: std::io::Error::new(kind, text),
        }
    }
    fn validate_relative_path(&self, path: &Path) -> Result<(), DocumentStoreError> {
        let reason = if path.is_absolute() {
            Some("absolute paths are not allowed")
        } else if path.components().any(|c| matches!(c, Component::ParentDir)) {
            Some("parent traversal is not allowed")
        } else if path
            .components()
            .any(|c| matches!(c, Component::RootDir | Component::Prefix(_)))
        {
            Some("root or prefix components are not allowed")
        } else {
            None
        };
        reason.map_or(Ok(()), |r| Err(self.unsafe_path(path, r)))
    }
    fn checked_existing_path(&self, relative: &Path) -> Result<PathBuf, DocumentStoreError> {
        self.validate_relative_path(relative)?;
        let path = self.root.join(relative);
        let canonical = path.canonicalize().map_err(|source| {
            if source.kind() == std::io::ErrorKind::NotFound {
                DocumentStoreError::Missing {
                    path: relative.to_path_buf(),
                }
            } else {
                DocumentStoreError::Io {
                    path: relative.to_path_buf(),
                    source,
                }
            }
        })?;
        if !canonical.starts_with(self.canonical_root()?) {
            return Err(self.unsafe_path(relative, "path escapes workspace root"));
        }
        Ok(canonical)
    }
    fn reject_non_symlink_regular_file(&self, relative: &Path) -> Result<(), DocumentStoreError> {
        reject_regular_file(&self.root.join(relative), relative)
    }

    fn checked_parent_for_create(&self, relative: &Path) -> Result<PathBuf, DocumentStoreError> {
        self.validate_relative_path(relative)?;
        let parent = self
            .root
            .join(relative)
            .parent()
            .ok_or_else(|| self.unsafe_path(relative, "path has no parent directory"))?
            .to_path_buf();
        let root = self.canonical_root()?;
        let mut candidate = parent.clone();
        while fs::symlink_metadata(&candidate).is_err() {
            candidate = candidate
                .parent()
                .ok_or_else(|| self.unsafe_path(relative, "path has no existing ancestor"))?
                .to_path_buf();
        }
        let canonical = candidate
            .canonicalize()
            .map_err(|source| DocumentStoreError::Io {
                path: relative.to_path_buf(),
                source,
            })?;
        if !canonical.starts_with(&root) {
            return Err(self.unsafe_path(relative, "path escapes workspace root"));
        }
        Ok(parent)
    }
}

fn collect_markdown_paths(
    directory: &Path,
    relative: &Path,
    root: &Path,
    paths: &mut Vec<PathBuf>,
) -> Result<(), DocumentStoreError> {
    for item in fs::read_dir(directory).map_err(|source| DocumentStoreError::Io {
        path: relative.to_path_buf(),
        source,
    })? {
        let item = item.map_err(|source| DocumentStoreError::Io {
            path: relative.to_path_buf(),
            source,
        })?;
        let p = item.path();
        let r = relative.join(item.file_name());
        let m = fs::symlink_metadata(&p).map_err(|source| DocumentStoreError::Io {
            path: r.clone(),
            source,
        })?;
        if m.file_type().is_symlink() {
            if let Ok(c) = p.canonicalize()
                && c.starts_with(root)
                && c.is_file()
                && p.extension().is_some_and(|e| e == "md")
            {
                paths.push(r);
            }
        } else if m.is_dir() {
            collect_markdown_paths(&p, &r, root, paths)?;
        } else if m.is_file() && p.extension().is_some_and(|e| e == "md") {
            paths.push(r);
        }
    }
    Ok(())
}
fn unique_trash_entry(root: &Path, relative: &Path) -> PathBuf {
    let name = relative
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("document");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let mut n = 0;
    loop {
        let suffix = if n == 0 {
            stamp.to_string()
        } else {
            format!("{stamp}-{n}")
        };
        let p = root.join(format!("{suffix}-{name}"));
        if fs::symlink_metadata(&p).is_err() {
            return p;
        }
        n += 1;
    }
}
fn missing_or_io(path: &Path, source: std::io::Error) -> DocumentStoreError {
    if source.kind() == std::io::ErrorKind::NotFound {
        DocumentStoreError::Missing {
            path: path.to_path_buf(),
        }
    } else {
        DocumentStoreError::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}
fn reject_symlink(path: &Path, display: &Path) -> Result<(), DocumentStoreError> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => Err(DocumentStoreError::UnsafePath {
            path: display.to_path_buf(),
            reason: "trash metadata and payload must not be symlinks".into(),
        }),
        Ok(_) => Ok(()),
        Err(source) => Err(missing_or_io(path, source)),
    }
}
fn reject_regular_file(path: &Path, display: &Path) -> Result<(), DocumentStoreError> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() || !m.is_file() => {
            Err(DocumentStoreError::UnsafePath {
                path: display.to_path_buf(),
                reason: "path must be a regular file, not a symlink or directory".into(),
            })
        }
        Ok(_) => Ok(()),
        Err(source) => Err(missing_or_io(path, source)),
    }
}
fn atomic_move_no_replace(source: &Path, destination: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        match fs::hard_link(source, destination) {
            Ok(()) => match fs::remove_file(source) {
                Ok(()) => Ok(()),
                Err(error) => {
                    let _ = fs::remove_file(destination);
                    Err(error)
                }
            },
            Err(e) => Err(e),
        }
    }
    #[cfg(not(unix))]
    {
        if fs::symlink_metadata(destination).is_ok() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "destination already exists",
            ));
        }
        fs::rename(source, destination)
    }
}
fn parse_links(body: &str) -> Vec<Link> {
    let mut out = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    for line in body.lines() {
        let trimmed = line.trim_start().as_bytes();
        let marker = trimmed.first().copied();
        let run = trimmed.iter().take_while(|&&b| Some(b) == marker).count();
        if matches!(marker, Some(b'`' | b'~')) && run >= 3 {
            match fence {
                Some((kind, length)) if kind == marker.unwrap() && run >= length => fence = None,
                None => fence = Some((marker.unwrap(), run)),
                _ => {}
            }
            continue;
        }
        if fence.is_none() {
            scan_tokens(line, |target, alias, embed| {
                if is_internal_link(target) {
                    out.push(Link {
                        target: target.to_owned(),
                        alias: alias.map(str::to_owned),
                        embed,
                    });
                }
            });
        }
    }
    out
}
fn scan_tokens(line: &str, mut visit: impl FnMut(&str, Option<&str>, bool)) {
    let mut i = 0;
    let bytes = line.as_bytes();
    let mut code_delim = 0;
    while i < line.len() {
        if bytes[i] == b'`' {
            let start = i;
            while i < line.len() && bytes[i] == b'`' {
                i += 1;
            }
            let run = i - start;
            if code_delim == 0 {
                code_delim = run;
            } else if code_delim == run {
                code_delim = 0;
            }
            continue;
        }
        if code_delim != 0 {
            i += line[i..].chars().next().unwrap().len_utf8();
            continue;
        }
        let embed = i > 0 && bytes[i - 1] == b'!';
        if line[i..].starts_with("[[")
            && let Some(end) = line[i + 2..].find("]]")
        {
            let c = &line[i + 2..i + 2 + end];
            let (t, a) = c.split_once('|').map_or((c, None), |(x, y)| (x, Some(y)));
            if !t.is_empty() {
                visit(t, a, embed);
            }
            i += end + 4;
            continue;
        }
        if line[i..].starts_with("](")
            && let Some(end) = line[i + 2..].find(')')
        {
            let c = &line[i + 2..i + 2 + end];
            let t = c
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .trim_matches('<');
            if is_internal_link(t) {
                let label = previous_markdown_label(line, i);
                visit(t, label, false);
            }
            i += end + 3;
            continue;
        }
        i += line[i..].chars().next().unwrap().len_utf8();
    }
}

fn is_internal_link(t: &str) -> bool {
    !t.is_empty()
        && !t.starts_with('#')
        && !t.starts_with('/')
        && !t.contains("://")
        && !t.starts_with("mailto:")
}

fn previous_markdown_label(body: &str, destination_start: usize) -> Option<&str> {
    let prefix = &body[..destination_start];
    let label_start = prefix.rfind('[')? + 1;
    let label = &prefix[label_start..];
    let has_unescaped_close = label.char_indices().any(|(index, ch)| {
        ch == ']'
            && label[..index]
                .bytes()
                .rev()
                .take_while(|&byte| byte == b'\\')
                .count()
                % 2
                == 0
    });
    (!has_unescaped_close).then_some(label)
}

fn rewrite_document_links(
    raw: &str,
    document: &Path,
    from: &Path,
    to: &Path,
    root: &Path,
) -> Result<String, DocumentStoreError> {
    let (prefix, body) = split_frontmatter(raw);
    let mut result = String::with_capacity(raw.len());
    result.push_str(prefix);
    let mut fence: Option<(u8, usize)> = None;
    for line in body.split_inclusive('\n') {
        let trim = line.trim_start().as_bytes();
        let marker = trim.first().copied();
        let run = trim.iter().take_while(|&&b| Some(b) == marker).count();
        if matches!(marker, Some(b'`' | b'~')) && run >= 3 {
            match fence {
                Some((kind, length)) if kind == marker.unwrap() && run >= length => fence = None,
                None => fence = Some((marker.unwrap(), run)),
                _ => {}
            }
            result.push_str(line);
            continue;
        }
        if fence.is_some() {
            result.push_str(line);
            continue;
        }
        result.push_str(&rewrite_line(line, document, from, to, root));
    }
    Ok(result)
}
fn split_frontmatter(raw: &str) -> (&str, &str) {
    if !(raw.starts_with("---\n") || raw.starts_with("---\r\n")) {
        return ("", raw);
    }
    let newline = if raw.starts_with("---\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let start = 3 + newline.len();
    if let Some(pos) = raw[start..].find(&format!("{newline}---")) {
        let end = start + pos + newline.len() + 3;
        let body = if raw[end..].starts_with(newline) {
            end + newline.len()
        } else {
            end
        };
        (&raw[..body], &raw[body..])
    } else {
        ("", raw)
    }
}
fn rewrite_line(line: &str, document: &Path, from: &Path, to: &Path, root: &Path) -> String {
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    let mut code_delim = 0;
    while i < line.len() {
        if line.as_bytes()[i] == b'`' {
            let start = i;
            while i < line.len() && line.as_bytes()[i] == b'`' {
                i += 1;
            }
            let run = i - start;
            out.push_str(&line[start..i]);
            if code_delim == 0 {
                code_delim = run;
            } else if code_delim == run {
                code_delim = 0;
            }
            continue;
        }
        if code_delim != 0 {
            let ch = line[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let ch = line[i..].chars().next().unwrap();
        if !ch.is_ascii() {
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        if line[i..].starts_with("[[")
            && let Some(e) = line[i + 2..].find("]]")
        {
            let c = &line[i + 2..i + 2 + e];
            let (target, tail) = c.split_once('|').map_or((c, ""), |(a, b)| (a, b));
            let nt = rewritten_target(target, document, from, to, root, true);
            out.push_str("[[");
            out.push_str(&nt);
            if !tail.is_empty() {
                out.push('|');
                out.push_str(tail);
            }
            out.push_str("]]");
            i += e + 4;
            continue;
        }
        if line[i..].starts_with("](")
            && let Some(e) = line[i + 2..].find(')')
        {
            let c = &line[i + 2..i + 2 + e];
            let (dest, rest) = split_destination(c);
            let nd = rewritten_target(dest, document, from, to, root, false);
            out.push_str("](");
            if dest.starts_with('<') {
                out.push('<');
                out.push_str(&nd);
                out.push('>');
            } else {
                out.push_str(&nd);
            }
            out.push_str(rest);
            out.push(')');
            i += e + 3;
            continue;
        }
        out.push(line.as_bytes()[i] as char);
        i += 1;
    }
    out
}
fn split_destination(c: &str) -> (&str, &str) {
    let trimmed = c.trim_start();
    if let Some(stripped) = trimmed.strip_prefix('<')
        && let Some(e) = stripped.find('>')
    {
        return (&trimmed[..e + 2], &trimmed[e + 2..]);
    }
    let end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
    (&trimmed[..end], &trimmed[end..])
}
fn rewritten_target(
    target: &str,
    document: &Path,
    from: &Path,
    to: &Path,
    root: &Path,
    wiki: bool,
) -> String {
    let (base, frag) = target.split_once('#').map_or((target, ""), |(a, b)| (a, b));
    let clean = base.trim_matches('<');
    let from_no = from.with_extension("");
    let old = if wiki {
        clean == from.to_string_lossy()
            || clean == from_no.to_string_lossy()
            || (clean == from.file_stem().and_then(|x| x.to_str()).unwrap_or("")
                && basename_is_unambiguous(root, from))
    } else {
        let candidate = if clean.starts_with("../") {
            document.parent().unwrap_or(Path::new("")).join(clean)
        } else {
            PathBuf::from(clean)
        };
        normalize(&candidate) == normalize(from)
            || normalize(&PathBuf::from(clean)) == normalize(from)
    };
    if !old {
        return target.to_owned();
    }
    let newbase = if wiki && !clean.contains('/') {
        to.file_stem()
            .and_then(|x| x.to_str())
            .unwrap_or_default()
            .to_owned()
    } else if wiki {
        to.with_extension("").to_string_lossy().into_owned()
    } else {
        to.to_string_lossy().into_owned()
    };
    if frag.is_empty() {
        newbase
    } else {
        format!("{newbase}#{frag}")
    }
}
fn basename_is_unambiguous(root: &Path, path: &Path) -> bool {
    let stem = path
        .file_stem()
        .and_then(|x| x.to_str())
        .unwrap_or_default();
    let mut count = 0;
    fn walk(d: &Path, stem: &str, count: &mut u32) {
        if let Ok(es) = fs::read_dir(d) {
            for e in es.flatten() {
                let p = e.path();
                let Ok(metadata) = fs::symlink_metadata(&p) else {
                    continue;
                };
                if metadata.is_dir() {
                    walk(&p, stem, count)
                } else if metadata.is_file()
                    && p.extension().is_some_and(|x| x == "md")
                    && p.file_stem().and_then(|x| x.to_str()) == Some(stem)
                {
                    *count += 1;
                }
            }
        }
    }
    walk(root, stem, &mut count);
    count == 1
}
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            x => out.push(x.as_os_str()),
        }
    }
    out
}

/// บล็อก frontmatter ดิบของไฟล์เดิม (รวม `---` เปิด/ปิด) — ใช้คงรูปแบบเดิมตอนเขียนกลับ
///
/// เขียนกลับด้วยการประกอบ YAML ใหม่จาก BTreeMap จะเสีย comment และลำดับ key
/// ของผู้ใช้ จึงใช้บล็อกเดิมเมื่อค่าที่อ่านได้ยังเท่ากับค่าที่จะเขียน
/// ขอบเขตของบล็อก frontmatter: (จุดเริ่ม yaml, จุดเริ่ม body, จุดจบทั้งบล็อกรวม delimiter)
///
/// ที่เดียวที่รู้กฎ `---` / `...` และ CRLF — ตัวอ่านกับตัวเขียนบล็อกดิบใช้ร่วมกัน
pub(crate) fn frontmatter_bounds(raw: &str) -> Option<(usize, usize, usize)> {
    let prefix_len = if raw.starts_with("---\n") {
        4
    } else if raw.starts_with("---\r\n") {
        5
    } else {
        return None;
    };
    let after = &raw[prefix_len..];
    let mut cursor = 0;
    for line in after.split_inclusive(['\n']) {
        let clean = line.trim_end_matches(['\r', '\n']);
        if clean == "---" || clean == "..." {
            let yaml_end = prefix_len + cursor;
            let block_end = yaml_end + line.len();
            return Some((prefix_len, yaml_end, block_end));
        }
        cursor += line.len();
    }
    None
}

/// แก้บล็อก frontmatter เฉพาะ key ที่เปลี่ยน คง comment และลำดับที่ผู้ใช้เขียนไว้
///
/// คืน `None` เมื่อรูปแบบซับซ้อนเกินจะแก้ทีละบรรทัดได้ถูก (ผู้เรียกเขียนบล็อกใหม่ทั้งหมด)
fn patch_frontmatter(
    block: &str,
    old: &BTreeMap<String, PropertyValue>,
    new: &BTreeMap<String, PropertyValue>,
) -> Option<String> {
    let mut lines: Vec<String> = block.lines().map(str::to_owned).collect();
    let end = lines.iter().rposition(|line| line == "---")?;
    let mut closing = lines.split_off(end);
    let entry = |key: &str, value: &PropertyValue| -> Option<Vec<String>> {
        let mut one = serde_yaml::Mapping::new();
        one.insert(serde_yaml::Value::String(key.to_owned()), value.clone());
        let text = serde_yaml::to_string(&serde_yaml::Value::Mapping(one)).ok()?;
        Some(text.lines().map(str::to_owned).collect())
    };
    // บรรทัดของ key: บรรทัดแรกและบรรทัดต่อที่เยื้องเข้าหรือเป็นรายการ `- `
    let span = |lines: &[String], key: &str| -> Option<std::ops::Range<usize>> {
        let start = lines.iter().position(|line| {
            line.strip_prefix(key)
                .is_some_and(|rest| rest.starts_with(':'))
        })?;
        let length = lines[start + 1..]
            .iter()
            .take_while(|line| line.starts_with([' ', '\t']) || line.starts_with("- "))
            .count();
        Some(start..start + 1 + length)
    };
    for key in old.keys().filter(|key| !new.contains_key(*key)) {
        lines.drain(span(&lines, key)?);
    }
    for (key, value) in new {
        match old.get(key) {
            Some(before) if before == value => {}
            Some(_) => {
                let range = span(&lines, key)?;
                lines.splice(range, entry(key, value)?);
            }
            None => lines.extend(entry(key, value)?),
        }
    }
    lines.append(&mut closing);
    let mut patched = lines.join("\n");
    patched.push('\n');
    let (parsed, _) = parse_markdown(Path::new("patched.md"), &patched).ok()?;
    (parsed == *new).then_some(patched)
}

fn raw_frontmatter_block(raw: &str) -> Option<&str> {
    let (_, _, block_end) = frontmatter_bounds(raw)?;
    Some(&raw[..block_end])
}

fn parse_markdown(
    path: &Path,
    raw: &str,
) -> Result<(BTreeMap<String, PropertyValue>, String), DocumentStoreError> {
    let Some((yaml_start, yaml_end, body_start)) = frontmatter_bounds(raw) else {
        if raw.starts_with("---") {
            return Err(DocumentStoreError::Corrupt {
                path: path.to_path_buf(),
                reason: "frontmatter has no closing delimiter".into(),
            });
        }
        return Ok((BTreeMap::new(), raw.to_owned()));
    };
    let yaml = &raw[yaml_start..yaml_end];
    let value = if yaml.trim().is_empty() {
        serde_yaml::Value::Mapping(serde_yaml::Mapping::new())
    } else {
        serde_yaml::from_str(yaml).map_err(|source| DocumentStoreError::Corrupt {
            path: path.to_path_buf(),
            reason: source.to_string(),
        })?
    };
    let mapping = value
        .as_mapping()
        .ok_or_else(|| DocumentStoreError::Corrupt {
            path: path.to_path_buf(),
            reason: "frontmatter must be a YAML mapping".into(),
        })?;
    let mut frontmatter = BTreeMap::new();
    for (key, value) in mapping {
        let key = key.as_str().ok_or_else(|| DocumentStoreError::Corrupt {
            path: path.to_path_buf(),
            reason: "frontmatter keys must be strings".into(),
        })?;
        frontmatter.insert(key.to_owned(), value.clone());
    }
    Ok((frontmatter, raw[body_start..].to_owned()))
}
