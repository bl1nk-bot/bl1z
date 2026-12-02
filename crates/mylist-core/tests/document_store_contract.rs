use std::fs;
use std::path::Path;

use mylist_core::{DocumentStore, DocumentStoreError};

fn temp_vault(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "mylist-document-store-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create temporary vault");
    path
}

fn write_document(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("document parent")).expect("create document parent");
    fs::write(path, content).expect("write document");
}

#[test]
fn reads_frontmatter_body_and_filename_without_title() {
    let root = temp_vault("frontmatter");
    write_document(
        &root,
        "notes/Meeting Notes.md",
        "---\nstatus: active\ncount: 2\n---\n\nเนื้อหาเอกสาร\n",
    );

    let document = DocumentStore::new(&root)
        .read(Path::new("notes/Meeting Notes.md"))
        .expect("read document");

    assert_eq!(document.filename, "Meeting Notes.md");
    assert_eq!(document.body, "\nเนื้อหาเอกสาร\n");
    assert_eq!(document.frontmatter["status"].as_str(), Some("active"));
    assert_eq!(document.frontmatter["count"].as_i64(), Some(2));
}

#[test]
fn reads_markdown_without_frontmatter() {
    let root = temp_vault("no-frontmatter");
    write_document(&root, "notes/ไม่มีชื่อ.md", "# หัวข้อ\n\nข้อความ\n");

    let document = DocumentStore::new(&root)
        .read(Path::new("notes/ไม่มีชื่อ.md"))
        .expect("read document");

    assert!(document.frontmatter.is_empty());
    assert_eq!(document.filename, "ไม่มีชื่อ.md");
    assert_eq!(document.body, "# หัวข้อ\n\nข้อความ\n");
}

#[test]
fn distinguishes_missing_document() {
    let root = temp_vault("missing");

    let error = DocumentStore::new(&root)
        .read(Path::new("notes/missing.md"))
        .expect_err("missing document must be an explicit error");

    assert!(matches!(error, DocumentStoreError::Missing { .. }));
}

#[test]
fn rejects_corrupt_frontmatter_without_overwriting_source() {
    let root = temp_vault("corrupt");
    let original = "---\nstatus: [active\n---\nเนื้อหาเดิม\n";
    write_document(&root, "notes/corrupt.md", original);

    let error = DocumentStore::new(&root)
        .read(Path::new("notes/corrupt.md"))
        .expect_err("invalid frontmatter must be corrupt");

    assert!(matches!(error, DocumentStoreError::Corrupt { .. }));
    assert_eq!(
        fs::read_to_string(root.join("notes/corrupt.md")).unwrap(),
        original
    );
}

#[test]
fn rejects_absolute_and_parent_traversal_paths() {
    let root = temp_vault("unsafe-path");
    let store = DocumentStore::new(&root);

    let absolute = store
        .read(Path::new("/etc/passwd"))
        .expect_err("absolute path must be rejected");
    let traversal = store
        .read(Path::new("../outside.md"))
        .expect_err("parent traversal must be rejected");

    assert!(matches!(absolute, DocumentStoreError::UnsafePath { .. }));
    assert!(matches!(traversal, DocumentStoreError::UnsafePath { .. }));
}

#[test]
fn writes_document_atomically_and_round_trips_frontmatter_and_body() {
    let root = temp_vault("write-round-trip");
    let document = mylist_core::Document {
        path: "notes/new.md".into(),
        filename: "new.md".to_owned(),
        body: "# เนื้อหาใหม่\n".to_owned(),
        frontmatter: [
            (
                "status".to_owned(),
                serde_yaml::Value::String("draft".to_owned()),
            ),
            ("count".to_owned(), serde_yaml::Value::Number(3.into())),
        ]
        .into_iter()
        .collect(),
        links: Vec::new(),
    };

    DocumentStore::new(&root)
        .write(&document)
        .expect("write document");

    let actual = DocumentStore::new(&root)
        .read(Path::new("notes/new.md"))
        .expect("read written document");
    assert_eq!(actual, document);
    assert!(!root.join("notes/.new.md.tmp").exists());
}

#[test]
fn refuses_to_overwrite_corrupt_source() {
    let root = temp_vault("write-corrupt");
    let original = "---\nstatus: [broken\n---\nต้นฉบับ\n";
    write_document(&root, "notes/corrupt.md", original);
    let replacement = mylist_core::Document {
        path: "notes/corrupt.md".into(),
        filename: "corrupt.md".to_owned(),
        body: "ข้อมูลใหม่\n".to_owned(),
        frontmatter: Default::default(),
        links: Vec::new(),
    };

    let error = DocumentStore::new(&root)
        .write(&replacement)
        .expect_err("corrupt source must not be overwritten");

    assert!(matches!(error, DocumentStoreError::Corrupt { .. }));
    assert_eq!(
        fs::read_to_string(root.join("notes/corrupt.md")).unwrap(),
        original
    );
}

#[test]
fn renames_document_by_path_and_preserves_source_bytes() {
    let root = temp_vault("rename");
    let original = "---\nstatus: active\n---\nเนื้อหาเดิม\n";
    write_document(&root, "notes/old.md", original);

    DocumentStore::new(&root)
        .rename(Path::new("notes/old.md"), Path::new("archive/new.md"))
        .expect("rename document");

    assert!(!root.join("notes/old.md").exists());
    assert_eq!(
        fs::read(root.join("archive/new.md")).unwrap(),
        original.as_bytes()
    );
}

#[test]
fn rename_rejects_absolute_and_parent_traversal_paths() {
    let root = temp_vault("rename-unsafe-path");
    write_document(&root, "notes/old.md", "old\n");
    let store = DocumentStore::new(&root);

    let absolute = store
        .rename(Path::new("notes/old.md"), Path::new("/tmp/new.md"))
        .expect_err("absolute destination must be rejected");
    let traversal = store
        .rename(Path::new("../old.md"), Path::new("notes/new.md"))
        .expect_err("parent traversal source must be rejected");

    assert!(matches!(absolute, DocumentStoreError::UnsafePath { .. }));
    assert!(matches!(traversal, DocumentStoreError::UnsafePath { .. }));
}

#[test]
fn rename_does_not_overwrite_existing_destination() {
    let root = temp_vault("rename-existing-destination");
    write_document(&root, "notes/old.md", "old\n");
    write_document(&root, "notes/new.md", "new\n");

    let error = DocumentStore::new(&root)
        .rename(Path::new("notes/old.md"), Path::new("notes/new.md"))
        .expect_err("existing destination must not be overwritten");

    assert!(matches!(
        error,
        DocumentStoreError::Io { source, .. }
            if source.kind() == std::io::ErrorKind::AlreadyExists
    ));
    assert_eq!(
        fs::read_to_string(root.join("notes/old.md")).unwrap(),
        "old\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("notes/new.md")).unwrap(),
        "new\n"
    );
}

#[test]
fn rename_rejects_corrupt_source_without_moving_it() {
    let root = temp_vault("rename-corrupt");
    let original = "---\nstatus: [broken\n---\nต้นฉบับ\n";
    write_document(&root, "notes/corrupt.md", original);

    let error = DocumentStore::new(&root)
        .rename(Path::new("notes/corrupt.md"), Path::new("notes/renamed.md"))
        .expect_err("corrupt source must not be renamed");

    assert!(matches!(error, DocumentStoreError::Corrupt { .. }));
    assert_eq!(
        fs::read_to_string(root.join("notes/corrupt.md")).unwrap(),
        original
    );
    assert!(!root.join("notes/renamed.md").exists());
}

#[cfg(unix)]
#[test]
fn rename_rejects_source_symlink_escape() {
    use std::os::unix::fs::symlink;

    let root = temp_vault("rename-source-symlink");
    let outside = temp_vault("rename-source-symlink-outside");
    write_document(&outside, "outside.md", "outside\n");
    fs::create_dir_all(root.join("notes")).unwrap();
    symlink(outside.join("outside.md"), root.join("notes/link.md")).unwrap();

    let error = DocumentStore::new(&root)
        .rename(Path::new("notes/link.md"), Path::new("notes/new.md"))
        .expect_err("source symlink escaping root must be rejected");

    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
    assert!(root.join("notes/link.md").exists());
    assert!(outside.join("outside.md").exists());
}

#[cfg(unix)]
#[test]
fn rename_rejects_destination_parent_symlink_escape() {
    use std::os::unix::fs::symlink;

    let root = temp_vault("rename-destination-symlink");
    let outside = temp_vault("rename-destination-symlink-outside");
    write_document(&root, "notes/old.md", "old\n");
    symlink(&outside, root.join("linked")).unwrap();

    let error = DocumentStore::new(&root)
        .rename(Path::new("notes/old.md"), Path::new("linked/new.md"))
        .expect_err("destination parent symlink escaping root must be rejected");

    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
    assert!(root.join("notes/old.md").exists());
    assert!(!outside.join("new.md").exists());
}

#[cfg(unix)]
#[test]
fn rename_rejects_existing_destination_symlink_escape() {
    use std::os::unix::fs::symlink;

    let root = temp_vault("rename-existing-destination-symlink");
    let outside = temp_vault("rename-existing-destination-symlink-outside");
    write_document(&root, "notes/old.md", "old\n");
    write_document(&outside, "outside.md", "outside\n");
    symlink(outside.join("outside.md"), root.join("notes/new.md")).unwrap();

    let error = DocumentStore::new(&root)
        .rename(Path::new("notes/old.md"), Path::new("notes/new.md"))
        .expect_err("destination symlink escaping root must be rejected");

    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
    assert!(root.join("notes/old.md").exists());
    assert_eq!(
        fs::read_to_string(outside.join("outside.md")).unwrap(),
        "outside\n"
    );
}
