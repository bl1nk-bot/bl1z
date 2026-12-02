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
fn trashes_and_restores_markdown_with_original_path_and_filename() {
    let root = temp_vault("trash-restore");
    let original = "---\nstatus: active\n---\nเนื้อหาเดิม\n";
    write_document(&root, "notes/Meeting Notes.md", original);
    let store = DocumentStore::new(&root);

    let trash_entry = store
        .trash(Path::new("notes/Meeting Notes.md"))
        .expect("trash document");

    assert!(!root.join("notes/Meeting Notes.md").exists());
    assert!(trash_entry.starts_with(root.join(".trash")));
    assert!(trash_entry.join("metadata.yaml").is_file());
    assert!(trash_entry.join("payload").is_file());

    store.restore(&trash_entry).expect("restore document");
    assert_eq!(
        fs::read_to_string(root.join("notes/Meeting Notes.md")).unwrap(),
        original
    );
    assert!(!trash_entry.exists());
}

#[test]
fn does_not_trash_corrupt_source() {
    let root = temp_vault("trash-corrupt");
    let original = "---\nstatus: [broken\n---\nต้นฉบับ\n";
    write_document(&root, "notes/corrupt.md", original);
    let store = DocumentStore::new(&root);

    let error = store
        .trash(Path::new("notes/corrupt.md"))
        .expect_err("corrupt source must not be trashed");

    assert!(matches!(error, DocumentStoreError::Corrupt { .. }));
    assert_eq!(
        fs::read_to_string(root.join("notes/corrupt.md")).unwrap(),
        original
    );
    assert!(!root.join(".trash").exists());
}

#[cfg(unix)]
#[test]
fn rejects_trashing_symlink_that_escapes_vault() {
    use std::os::unix::fs::symlink;

    let root = temp_vault("trash-symlink");
    let outside = temp_vault("trash-symlink-outside");
    write_document(&outside, "secret.md", "outside\n");
    fs::create_dir_all(root.join("notes")).unwrap();
    symlink(outside.join("secret.md"), root.join("notes/link.md")).unwrap();
    let store = DocumentStore::new(&root);

    let error = store
        .trash(Path::new("notes/link.md"))
        .expect_err("escaping symlink must not be trashed");

    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
    assert!(root.join("notes/link.md").exists());
    assert!(outside.join("secret.md").exists());
}

#[test]
fn restore_rejects_existing_destination_and_keeps_trash_entry() {
    let root = temp_vault("restore-existing");
    write_document(&root, "notes/original.md", "original\n");
    let store = DocumentStore::new(&root);
    let trash_entry = store.trash(Path::new("notes/original.md")).unwrap();
    write_document(&root, "notes/original.md", "replacement\n");

    let error = store
        .restore(&trash_entry)
        .expect_err("restore must not overwrite an existing destination");

    assert!(matches!(
        error,
        DocumentStoreError::DestinationExists { .. }
    ));
    assert_eq!(
        fs::read_to_string(root.join("notes/original.md")).unwrap(),
        "replacement\n"
    );
    assert!(trash_entry.exists());
}

#[cfg(unix)]
#[test]
fn restore_rejects_dangling_symlink_destination() {
    use std::os::unix::fs::symlink;

    let root = temp_vault("restore-dangling-destination");
    write_document(&root, "notes/original.md", "original\n");
    let store = DocumentStore::new(&root);
    let trash_entry = store.trash(Path::new("notes/original.md")).unwrap();
    symlink("missing-target.md", root.join("notes/original.md")).unwrap();

    let error = store
        .restore(&trash_entry)
        .expect_err("dangling destination symlink must not be replaced");

    assert!(matches!(
        error,
        DocumentStoreError::DestinationExists { .. }
    ));
    assert!(root.join("notes/original.md").is_symlink());
    assert!(trash_entry.exists());
}
