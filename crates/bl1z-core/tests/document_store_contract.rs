use std::fs;
use std::ops::Deref;
use std::path::Path;

use bl1z_core::{DocumentStore, DocumentStoreError, Link, SourceSpec};

struct TempVault(std::path::PathBuf);

impl Deref for TempVault {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<Path> for TempVault {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl From<&TempVault> for std::path::PathBuf {
    fn from(vault: &TempVault) -> Self {
        vault.0.clone()
    }
}

impl Drop for TempVault {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn temp_vault(name: &str) -> TempVault {
    let path =
        std::env::temp_dir().join(format!("bl1z-document-store-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create temporary vault");
    TempVault(path)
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
fn reads_markdown_and_obsidian_links_without_treating_external_urls_as_documents() {
    let root = temp_vault("links");
    write_document(
        &root,
        "notes/today.md",
        "See [[notes/plan|the plan]] and [the log](logs/yesterday.md).\n\n[web](https://example.com)\n",
    );

    let document = DocumentStore::new(&root)
        .read(Path::new("notes/today.md"))
        .expect("read document");

    assert_eq!(
        document.links,
        [
            Link {
                target: "notes/plan".to_owned(),
                alias: Some("the plan".to_owned()),
                embed: false,
            },
            Link {
                target: "logs/yesterday.md".to_owned(),
                alias: Some("the log".to_owned()),
                embed: false,
            },
        ]
    );
}

#[test]
fn reads_markdown_alias_with_escaped_closing_bracket() {
    let root = temp_vault("escaped-link-alias");
    write_document(
        &root,
        "index.md",
        r#"[A \] B](target.md)
"#,
    );

    let document = DocumentStore::new(&root)
        .read(Path::new("index.md"))
        .expect("read document");

    assert_eq!(
        document.links,
        [Link {
            target: "target.md".to_owned(),
            alias: Some(r"A \] B".to_owned()),
            embed: false,
        }]
    );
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
    let document = bl1z_core::Document {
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
    let replacement = bl1z_core::Document {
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
fn writes_document_without_frontmatter_as_body_only() {
    let root = temp_vault("write-empty-frontmatter");
    let body = "# ไม่มี frontmatter\n\nเนื้อหา\n";
    let document = bl1z_core::Document {
        path: "notes/plain.md".into(),
        filename: "plain.md".to_owned(),
        body: body.to_owned(),
        frontmatter: Default::default(),
        links: Vec::new(),
    };

    DocumentStore::new(&root)
        .write(&document)
        .expect("write document without frontmatter");

    assert_eq!(
        fs::read_to_string(root.join("notes/plain.md")).unwrap(),
        body
    );
}

#[test]
fn derives_temporary_identity_from_document_path_not_filename() {
    let root = temp_vault("write-filename-mismatch");
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::write(root.join("notes/.wrong.md.tmp"), "reserved temp name\n").unwrap();
    let document = bl1z_core::Document {
        path: "notes/right.md".into(),
        filename: "wrong.md".to_owned(),
        body: "body\n".to_owned(),
        frontmatter: Default::default(),
        links: Vec::new(),
    };

    DocumentStore::new(&root)
        .write(&document)
        .expect("mismatched filename must not control temporary identity");

    assert_eq!(
        fs::read_to_string(root.join("notes/right.md")).unwrap(),
        "body\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("notes/.wrong.md.tmp")).unwrap(),
        "reserved temp name\n"
    );
}

#[cfg(unix)]
#[test]
fn rejects_write_to_new_file_through_parent_symlink_escape() {
    use std::os::unix::fs::symlink;

    let root = temp_vault("write-parent-symlink-new");
    let outside = temp_vault("write-parent-symlink-new-outside");
    symlink(&outside, root.join("linked")).unwrap();
    let document = bl1z_core::Document {
        path: "linked/new.md".into(),
        filename: "new.md".to_owned(),
        body: "must stay inside\n".to_owned(),
        frontmatter: Default::default(),
        links: Vec::new(),
    };

    let error = DocumentStore::new(&root)
        .write(&document)
        .expect_err("parent symlink escaping root must be rejected");

    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
    assert!(!outside.join("new.md").exists());
}

#[cfg(unix)]
#[test]
fn rejects_write_to_existing_file_through_parent_symlink_escape() {
    use std::os::unix::fs::symlink;

    let root = temp_vault("write-parent-symlink-existing");
    let outside = temp_vault("write-parent-symlink-existing-outside");
    write_document(&outside, "existing.md", "must remain\n");
    symlink(&outside, root.join("linked")).unwrap();
    let document = bl1z_core::Document {
        path: "linked/existing.md".into(),
        filename: "existing.md".to_owned(),
        body: "must not replace\n".to_owned(),
        frontmatter: Default::default(),
        links: Vec::new(),
    };

    let error = DocumentStore::new(&root)
        .write(&document)
        .expect_err("existing destination through escaping parent must be rejected");

    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
    assert_eq!(
        fs::read_to_string(outside.join("existing.md")).unwrap(),
        "must remain\n"
    );
}

#[test]
fn lists_markdown_documents_recursively_in_deterministic_workspace_order() {
    let root = temp_vault("list-order");
    write_document(&root, "zeta.md", "zeta\n");
    write_document(&root, "notes/b.md", "b\n");
    write_document(&root, "notes/a.md", "a\n");
    write_document(&root, "notes/readme.txt", "not markdown\n");

    let dataset = DocumentStore::new(&root)
        .list(&SourceSpec::Vault)
        .expect("list markdown documents");

    let paths: Vec<_> = dataset
        .documents
        .iter()
        .map(|document| document.path.to_string_lossy().into_owned())
        .collect();
    assert_eq!(paths, ["notes/a.md", "notes/b.md", "zeta.md"]);
}

#[test]
fn lists_only_documents_under_requested_workspace_relative_root() {
    let root = temp_vault("list-root");
    write_document(&root, "notes/inside.md", "inside\n");
    write_document(&root, "other/outside.md", "outside\n");

    let dataset = DocumentStore::new(&root)
        .list(&SourceSpec::Root("notes".into()))
        .expect("list documents under notes");

    assert_eq!(dataset.documents.len(), 1);
    assert_eq!(dataset.documents[0].path, Path::new("notes/inside.md"));
}

#[cfg(unix)]
#[test]
fn skips_markdown_symlinks_that_escape_the_workspace() {
    use std::os::unix::fs::symlink;

    let root = temp_vault("list-symlink");
    let outside = temp_vault("list-symlink-outside");
    write_document(&outside, "secret.md", "secret\n");
    write_document(&root, "safe.md", "safe\n");
    symlink(outside.join("secret.md"), root.join("escaped.md")).expect("create symlink");

    let dataset = DocumentStore::new(&root)
        .list(&SourceSpec::Vault)
        .expect("list safe markdown documents");

    assert_eq!(
        dataset
            .documents
            .iter()
            .map(|document| document.path.as_path())
            .collect::<Vec<_>>(),
        [Path::new("safe.md")]
    );
}

#[cfg(unix)]
#[test]
fn rejects_requested_root_that_escapes_the_workspace() {
    use std::os::unix::fs::symlink;

    let root = temp_vault("list-root-symlink");
    let outside = temp_vault("list-root-symlink-outside");
    write_document(&outside, "secret.md", "secret\n");
    symlink(&outside, root.join("external")).expect("create directory symlink");

    let error = DocumentStore::new(&root)
        .list(&SourceSpec::Root("external".into()))
        .expect_err("requested root must not escape the workspace");

    assert!(matches!(
        error,
        DocumentStoreError::UnsafePath { path, .. } if path == Path::new("external")
    ));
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
fn rename_updates_internal_markdown_and_wikilinks_in_one_store_policy() {
    let root = temp_vault("rename-links");
    write_document(&root, "notes/old.md", "# old\n");
    write_document(
        &root,
        "notes/index.md",
        "[[notes/old]]\n[[old]]\n[old](notes/old.md)\n[external](https://example.com/notes/old.md)\n",
    );

    DocumentStore::new(&root)
        .rename(Path::new("notes/old.md"), Path::new("archive/new.md"))
        .expect("rename document and update links");

    assert_eq!(
        fs::read_to_string(root.join("notes/index.md")).unwrap(),
        "[[archive/new]]\n[[new]]\n[old](archive/new.md)\n[external](https://example.com/notes/old.md)\n"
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
        DocumentStoreError::DestinationExists { .. }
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

    let receipt = store.restore(&trash_entry).expect("restore document");
    assert_eq!(receipt.destination, Path::new("notes/Meeting Notes.md"));
    assert!(receipt.cleanup.is_complete());
    assert_eq!(
        fs::read_to_string(root.join("notes/Meeting Notes.md")).unwrap(),
        original
    );
    assert!(!trash_entry.exists());
}

#[test]
fn restore_reports_missing_metadata_as_missing_and_keeps_entry() {
    let root = temp_vault("restore-missing-metadata");
    write_document(&root, "notes/original.md", "original\n");
    let store = DocumentStore::new(&root);
    let trash_entry = store.trash(Path::new("notes/original.md")).unwrap();
    fs::remove_file(trash_entry.join("metadata.yaml")).unwrap();

    let error = store
        .restore(&trash_entry)
        .expect_err("metadata is required");

    assert!(matches!(error, DocumentStoreError::Missing { .. }));
    assert!(trash_entry.exists());
    assert!(!root.join("notes/original.md").exists());
}

#[test]
fn restore_reports_missing_payload_as_missing_and_keeps_metadata_for_repair() {
    let root = temp_vault("restore-missing-payload");
    write_document(&root, "notes/original.md", "original\n");
    let store = DocumentStore::new(&root);
    let trash_entry = store.trash(Path::new("notes/original.md")).unwrap();
    fs::remove_file(trash_entry.join("payload")).unwrap();

    let error = store
        .restore(&trash_entry)
        .expect_err("payload is required");

    assert!(matches!(error, DocumentStoreError::Missing { .. }));
    assert!(trash_entry.join("metadata.yaml").is_file());
    assert!(!root.join("notes/original.md").exists());
}

#[test]
fn restoring_an_already_consumed_entry_reports_missing_instead_of_ambiguous_io() {
    let root = temp_vault("restore-retry");
    write_document(&root, "notes/original.md", "original\n");
    let store = DocumentStore::new(&root);
    let trash_entry = store.trash(Path::new("notes/original.md")).unwrap();
    store.restore(&trash_entry).unwrap();

    let error = store
        .restore(&trash_entry)
        .expect_err("consumed entry is gone");

    assert!(matches!(error, DocumentStoreError::Missing { .. }));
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

#[cfg(unix)]
#[test]
fn restore_rejects_trash_directory_that_escapes_workspace() {
    use std::os::unix::fs::symlink;

    let root = temp_vault("restore-trash-escape");
    let outside = temp_vault("restore-trash-escape-outside");
    symlink(&outside, root.join(".trash")).expect("create escaping trash symlink");

    let error = DocumentStore::new(&root)
        .restore(Path::new(".trash/entry"))
        .expect_err("restore must reject an escaping .trash directory");

    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
}

#[test]
fn parses_empty_frontmatter_as_empty_mapping() {
    let root = temp_vault("empty-frontmatter-mapping");
    write_document(&root, "notes/empty.md", "---\n---\nbody\n");
    let document = DocumentStore::new(&root)
        .read(Path::new("notes/empty.md"))
        .unwrap();
    assert!(document.frontmatter.is_empty());
    assert_eq!(document.body, "body\n");
}

#[test]
fn rename_does_not_rewrite_frontmatter_or_code_spans_and_preserves_titles_fragments() {
    let root = temp_vault("link-token-boundaries");
    write_document(&root, "notes/old.md", "old\n");
    write_document(
        &root,
        "notes/index.md",
        "---\nlink: notes/old.md\n---\n`[code](notes/old.md)`\n[shown](notes/old.md#part \"title\")\n",
    );
    DocumentStore::new(&root)
        .rename(Path::new("notes/old.md"), Path::new("archive/new.md"))
        .unwrap();
    assert_eq!(
        fs::read_to_string(root.join("notes/index.md")).unwrap(),
        "---\nlink: notes/old.md\n---\n`[code](notes/old.md)`\n[shown](archive/new.md#part \"title\")\n"
    );
}

#[cfg(unix)]
#[test]
fn restore_rejects_symlinked_trash_metadata_and_payload() {
    use std::os::unix::fs::symlink;
    let root = temp_vault("restore-symlink-members");
    write_document(&root, "notes/original.md", "original\n");
    let store = DocumentStore::new(&root);
    let entry = store.trash(Path::new("notes/original.md")).unwrap();
    let outside = temp_vault("restore-symlink-members-outside");
    fs::write(outside.join("metadata.yaml"), "path: notes/original.md\n").unwrap();
    fs::remove_file(entry.join("metadata.yaml")).unwrap();
    symlink(outside.join("metadata.yaml"), entry.join("metadata.yaml")).unwrap();
    let error = store.restore(&entry).unwrap_err();
    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
}

#[cfg(unix)]
#[test]
fn rewrite_preserves_existing_unix_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let root = temp_vault("rewrite-permissions");
    write_document(&root, "notes/old.md", "old\n");
    write_document(&root, "notes/index.md", "[old](notes/old.md)\n");
    fs::set_permissions(
        root.join("notes/index.md"),
        fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    DocumentStore::new(&root)
        .rename(Path::new("notes/old.md"), Path::new("notes/new.md"))
        .unwrap();
    assert_eq!(
        fs::metadata(root.join("notes/index.md"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o640
    );
}

#[cfg(unix)]
#[test]
fn write_rejects_non_utf8_basename_before_creating_any_file() {
    use std::os::unix::ffi::OsStringExt;
    let root = temp_vault("write-non-utf8-basename");
    let mut bytes = b"notes/bad".to_vec();
    bytes.push(0xff);
    bytes.extend_from_slice(b".md");
    let path = std::path::PathBuf::from(std::ffi::OsString::from_vec(bytes));
    let document = bl1z_core::Document {
        path: path.clone(),
        filename: "bad.md".into(),
        body: "body\n".into(),
        frontmatter: Default::default(),
        links: Vec::new(),
    };
    let error = DocumentStore::new(&root).write(&document).unwrap_err();
    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
    assert!(!root.join("notes").exists());
}

#[cfg(unix)]
#[test]
fn rename_rejects_internal_symlink_instead_of_moving_target() {
    use std::os::unix::fs::symlink;
    let root = temp_vault("rename-internal-symlink");
    write_document(&root, "target.md", "target\n");
    symlink(root.join("target.md"), root.join("link.md")).unwrap();
    let error = DocumentStore::new(&root)
        .rename(Path::new("link.md"), Path::new("new.md"))
        .unwrap_err();
    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
    assert!(root.join("link.md").is_symlink());
    assert!(root.join("target.md").exists());
    assert!(!root.join("new.md").exists());
}

#[cfg(unix)]
#[test]
fn trash_rejects_internal_symlink_instead_of_moving_target() {
    use std::os::unix::fs::symlink;
    let root = temp_vault("trash-internal-symlink");
    write_document(&root, "target.md", "target\n");
    symlink(root.join("target.md"), root.join("link.md")).unwrap();
    let error = DocumentStore::new(&root)
        .trash(Path::new("link.md"))
        .unwrap_err();
    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
    assert!(root.join("link.md").is_symlink());
    assert!(root.join("target.md").exists());
}

#[test]
fn rename_does_not_recreate_source_when_source_contains_self_link() {
    let root = temp_vault("rename-self-link");
    write_document(&root, "old.md", "[[old]]\n");
    DocumentStore::new(&root)
        .rename(Path::new("old.md"), Path::new("new.md"))
        .unwrap();
    assert!(!root.join("old.md").exists());
    assert_eq!(
        fs::read_to_string(root.join("new.md")).unwrap(),
        "[[new]]\n"
    );
}

#[test]
fn parse_links_ignores_multiline_fenced_code_blocks() {
    let root = temp_vault("links-fenced");
    write_document(&root, "notes/a.md", "```\n[[ignored]]\n```\n[[kept]]\n");
    let document = DocumentStore::new(&root)
        .read(Path::new("notes/a.md"))
        .unwrap();
    assert_eq!(
        document
            .links
            .iter()
            .map(|link| link.target.as_str())
            .collect::<Vec<_>>(),
        ["kept"]
    );
}

#[test]
fn rename_does_not_rewrite_links_inside_variable_length_code_spans() {
    let root = temp_vault("links-code-run");
    write_document(&root, "old.md", "old\n");
    write_document(&root, "index.md", "``[old](old.md)``\n[shown](old.md)\n");
    DocumentStore::new(&root)
        .rename(Path::new("old.md"), Path::new("new.md"))
        .unwrap();
    assert_eq!(
        fs::read_to_string(root.join("index.md")).unwrap(),
        "``[old](old.md)``\n[shown](new.md)\n"
    );
}

#[cfg(unix)]
#[test]
fn basename_matching_ignores_directory_symlinks_and_cycles() {
    use std::os::unix::fs::symlink;
    let root = temp_vault("basename-symlink-cycle");
    let outside = temp_vault("basename-symlink-cycle-outside");
    write_document(&root, "notes/old.md", "old\n");
    write_document(&root, "index.md", "[[old]]\n");
    write_document(&outside, "old.md", "outside\n");
    symlink(&outside, root.join("linked")).unwrap();
    symlink(&root, root.join("cycle")).unwrap();
    DocumentStore::new(&root)
        .rename(Path::new("notes/old.md"), Path::new("notes/new.md"))
        .unwrap();
    assert_eq!(
        fs::read_to_string(root.join("index.md")).unwrap(),
        "[[new]]\n"
    );
}

#[cfg(unix)]
#[test]
fn restore_rejects_directory_payload_as_non_regular_file() {
    let root = temp_vault("restore-directory-payload");
    write_document(&root, "original.md", "original\n");
    let store = DocumentStore::new(&root);
    let entry = store.trash(Path::new("original.md")).unwrap();
    fs::remove_file(entry.join("payload")).unwrap();
    fs::create_dir(entry.join("payload")).unwrap();
    let error = store.restore(&entry).unwrap_err();
    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
    assert!(entry.exists());
}

#[cfg(unix)]
#[test]
fn restore_rejects_symlink_payload_without_touching_target() {
    use std::os::unix::fs::symlink;
    let root = temp_vault("restore-symlink-payload");
    let outside = temp_vault("restore-symlink-payload-outside");
    write_document(&root, "original.md", "original\n");
    write_document(&outside, "secret.md", "secret\n");
    let store = DocumentStore::new(&root);
    let entry = store.trash(Path::new("original.md")).unwrap();
    fs::remove_file(entry.join("payload")).unwrap();
    symlink(outside.join("secret.md"), entry.join("payload")).unwrap();
    let error = store.restore(&entry).unwrap_err();
    assert!(matches!(error, DocumentStoreError::UnsafePath { .. }));
    assert_eq!(
        fs::read_to_string(outside.join("secret.md")).unwrap(),
        "secret\n"
    );
}

#[test]
fn write_keeps_original_frontmatter_formatting_when_values_unchanged() {
    let root = temp_vault("frontmatter-verbatim");
    // comment + ลำดับ key ที่ไม่เรียง alphabet — ประกอบ YAML ใหม่จะเสียทั้งคู่
    let original = "---\n# โน้ตส่วนตัว\nzeta: 1\nalpha: two\n---\nเนื้อหาเดิม\n";
    write_document(&root, "notes/verbatim.md", original);

    let store = DocumentStore::new(&root);
    let document = store.read(Path::new("notes/verbatim.md")).expect("read");
    let edited = bl1z_core::Document {
        body: "เนื้อหาใหม่\n".to_owned(),
        ..document
    };
    store.write(&edited).expect("write");

    let written = fs::read_to_string(root.join("notes/verbatim.md")).expect("read file");
    assert_eq!(
        written, "---\n# โน้ตส่วนตัว\nzeta: 1\nalpha: two\n---\nเนื้อหาใหม่\n",
        "frontmatter ของผู้ใช้ต้องไม่ถูกเขียนใหม่ทั้งบล็อก"
    );
}

#[test]
fn write_checked_refuses_to_overwrite_a_file_changed_on_disk() {
    let root = temp_vault("conflict");
    write_document(&root, "notes/race.md", "เดิม\n");
    let store = DocumentStore::new(&root);
    let mut document = store.read(Path::new("notes/race.md")).expect("read");
    let opened = store
        .fingerprint(Path::new("notes/race.md"))
        .expect("fingerprint");

    // มีคน/เครื่องมืออื่นเขียนไฟล์นี้หลังเราเปิด
    std::thread::sleep(std::time::Duration::from_millis(10));
    write_document(&root, "notes/race.md", "แก้จากที่อื่น\n");

    document.body = "ของเรา\n".to_owned();
    let refused = store.write_checked(&document, Some(opened));
    assert!(
        matches!(refused, Err(DocumentStoreError::Conflict { .. })),
        "ต้องปฏิเสธเมื่อไฟล์เปลี่ยน: {refused:?}"
    );
    let on_disk = fs::read_to_string(root.join("notes/race.md")).expect("read file");
    assert_eq!(on_disk, "แก้จากที่อื่น\n", "ห้ามเขียนทับงานคนอื่น");

    // เปิดใหม่ (fingerprint ใหม่) แล้วเขียนได้
    let fresh = store
        .fingerprint(Path::new("notes/race.md"))
        .expect("fingerprint");
    document.body = "ของเรา\n".to_owned();
    store.write_checked(&document, Some(fresh)).expect("write");
    assert_eq!(
        fs::read_to_string(root.join("notes/race.md")).expect("read file"),
        "ของเรา\n"
    );
}

#[test]
fn write_keeps_comments_when_a_value_changes() {
    let root = temp_vault("frontmatter-changed");
    let original = "---\n# โน้ตส่วนตัว\nzeta: 1\n---\nเนื้อหาเดิม\n";
    write_document(&root, "notes/changed.md", original);

    let store = DocumentStore::new(&root);
    let mut document = store.read(Path::new("notes/changed.md")).expect("read");
    document
        .frontmatter
        .insert("zeta".to_owned(), serde_yaml::Value::Number(2.into()));
    store.write(&document).expect("write");

    let written = fs::read_to_string(root.join("notes/changed.md")).expect("read file");
    assert!(written.contains("zeta: 2"), "ค่าที่แก้ต้องถูกเขียน: {written}");
    assert!(written.contains("# โน้ตส่วนตัว"), "comment ต้องอยู่ต่อ: {written}");
    assert!(written.ends_with("เนื้อหาเดิม\n"));
}

#[test]
fn broken_note_is_skipped_by_list_and_rename() {
    let root = temp_vault("broken-note");
    write_document(&root, "a.md", "see [[b]]");
    write_document(&root, "b.md", "needle");
    write_document(&root, "rule.md", "---\njust a line\n");
    let store = DocumentStore::new(&root);
    let dataset = store.list(&SourceSpec::Vault).unwrap();
    assert_eq!(dataset.documents.len(), 2);
    assert_eq!(dataset.skipped, [std::path::PathBuf::from("rule.md")]);
    store.rename(Path::new("b.md"), Path::new("c.md")).unwrap();
    assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), "see [[c]]");
    // โน้ตที่ถูกแก้ลิงก์มีสำเนาเดิมให้กู้
    assert_eq!(
        bl1z_core::history::versions(&root, Path::new("a.md")).len(),
        1
    );
}

#[test]
fn changing_a_property_keeps_comments_and_order() {
    let root = temp_vault("patch-frontmatter");
    write_document(
        &root,
        "a.md",
        "---\n# keep me\nzeta: 1\nlist:\n  - x\nalpha: 2\n---\nbody\n",
    );
    let store = DocumentStore::new(&root);
    let mut document = store.read(Path::new("a.md")).unwrap();
    document.frontmatter.insert("zeta".into(), 9.into());
    document.frontmatter.insert("new".into(), "v".into());
    document.frontmatter.remove("list");
    store.write(&document).unwrap();
    assert_eq!(
        fs::read_to_string(root.join("a.md")).unwrap(),
        "---\n# keep me\nzeta: 9\nalpha: 2\nnew: v\n---\nbody\n"
    );
}
