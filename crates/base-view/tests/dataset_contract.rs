use base_view::dataset::{load, load_single, Vault};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, contents).unwrap();
}

#[test]
fn markdown_frontmatter_becomes_a_row() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "notes/a.md",
        "---\nstatus: Todo\npriority: 2\nfile.path: fake\n---\nBody\n",
    );

    let files = vec![PathBuf::from("notes/a.md")];
    let table = load(dir.path(), &files, &[]).unwrap();

    assert_eq!(table.rows.len(), 1);
    let row = &table.rows[0];
    assert_eq!(row.cells.get("status").map(String::as_str), Some("Todo"));
    assert_eq!(row.cells.get("priority").map(String::as_str), Some("2"));
    assert_eq!(row.cells.get("file.name").map(String::as_str), Some("a.md"));
    assert_eq!(
        row.cells.get("file.basename").map(String::as_str),
        Some("a")
    );
    assert_eq!(
        row.cells.get("file.path").map(String::as_str),
        Some("notes/a.md")
    );
    assert_eq!(row.cells.get("file.ext").map(String::as_str), Some("md"));
}

#[test]
fn markdown_exposes_automatic_file_metadata_and_links() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "notes/a.md",
        "---\ntags: [project, rust]\n---\n#project [[notes/b]] ![[assets/cover.png]]\n",
    );
    write(dir.path(), "notes/b.md", "---\n---\n[[notes/a]]\n");
    write(dir.path(), "assets/cover.png", "png");

    let table = load(dir.path(), &[PathBuf::from("notes/a.md")], &[]).unwrap();
    let row = &table.rows[0];

    assert_eq!(
        row.cells.get("file.folder").map(String::as_str),
        Some("notes")
    );
    assert_eq!(row.cells.get("file.day").map(String::as_str), Some(""));
    assert!(row.cells["file.size"].parse::<u64>().unwrap() > 0);
    assert!(!row.cells["file.ctime"].is_empty());
    assert!(!row.cells["file.mtime"].is_empty());
    assert!(row.cells["file.ctime"].contains('T'));
    assert!(row.cells["file.mtime"].contains('T'));
    assert!(row.cells["file.tags"].contains("#project"));
    assert!(row.cells["file.tags"].contains("#rust"));
    assert!(row.cells["file.etags"].contains("project"));
    assert!(row.cells["file.outlinks"].contains("notes/b"));
    assert!(row.cells["file.embeds"].contains("assets/cover.png"));
    assert!(row.cells["file.inlinks"].contains("notes/b.md"));
    assert!(!row.cells["file.inlinks"].contains("notes/a.md"));
}

#[test]
fn markdown_filename_exposes_file_day() {
    let dir = tempdir().unwrap();
    write(dir.path(), "2025-06-12.md", "content\n");

    let table = load(dir.path(), &[PathBuf::from("2025-06-12.md")], &[]).unwrap();

    assert_eq!(table.rows[0].cells["file.day"], "2025-06-12");
}

#[test]
fn csv_header_is_the_columns() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "data.csv",
        "name,status\nAlice,done\nBob,todo\n",
    );

    let table = load_single(&dir.path().join("data.csv")).unwrap();
    assert_eq!(table.columns, vec!["name", "status"]);
    assert_eq!(table.rows.len(), 2);
    assert_eq!(
        table.rows[1].cells.get("name").map(String::as_str),
        Some("Bob")
    );
}

#[test]
fn csv_rejects_records_with_more_fields_than_the_header() {
    let dir = tempdir().unwrap();
    write(dir.path(), "data.csv", "name,status\nAlice,done,extra\n");

    let error = load_single(&dir.path().join("data.csv")).unwrap_err();

    assert!(error.to_string().contains("more fields than headers"));
}

#[test]
fn csv_rejects_duplicate_headers_before_rows_are_loaded() {
    let dir = tempdir().unwrap();
    write(dir.path(), "data.csv", "name,name\nAlice,admin\n");

    let error = load_single(&dir.path().join("data.csv")).unwrap_err();

    assert!(error.to_string().contains("duplicate header"));
}

#[test]
fn csv_allows_records_with_fewer_fields_than_the_header() {
    let dir = tempdir().unwrap();
    write(dir.path(), "data.csv", "name,status\nAlice\n");

    let table = load_single(&dir.path().join("data.csv")).unwrap();

    assert_eq!(table.rows.len(), 1);
    assert_eq!(
        table.rows[0].cells.get("name").map(String::as_str),
        Some("Alice")
    );
    assert!(!table.rows[0].cells.contains_key("status"));
}

#[test]
fn tsv_uses_tab_delimiter() {
    let dir = tempdir().unwrap();
    write(dir.path(), "data.tsv", "name\tstatus\nAlice\tdone\n");

    let table = load_single(&dir.path().join("data.tsv")).unwrap();
    assert_eq!(table.rows.len(), 1);
    assert_eq!(
        table.rows[0].cells.get("status").map(String::as_str),
        Some("done")
    );
}

#[test]
fn configured_order_selects_only_declared_columns() {
    let dir = tempdir().unwrap();
    write(dir.path(), "a.md", "---\nstatus: Todo\nz: 1\n---\n");
    write(dir.path(), "b.md", "---\nstatus: Done\n---\n");

    let files = vec![PathBuf::from("a.md"), PathBuf::from("b.md")];
    let order = vec!["file.name".to_owned(), "status".to_owned()];
    let table = load(dir.path(), &files, &order).unwrap();

    assert_eq!(table.columns, ["file.name", "status"]);
}

#[test]
fn unsupported_extension_is_rejected() {
    let dir = tempdir().unwrap();
    write(dir.path(), "x.txt", "hello");
    let err = load_single(&dir.path().join("x.txt")).unwrap_err();
    assert!(err.to_string().contains("unsupported"));
}

#[test]
fn collect_markdown_walks_recursively_and_skips_hidden_dirs() {
    let dir = tempdir().unwrap();
    write(dir.path(), "a.md", "---\nstatus: Todo\n---\n");
    write(dir.path(), "sub/b.md", "---\nstatus: Done\n---\n");
    write(dir.path(), ".hidden/c.md", "---\nstatus: X\n---\n");

    let files = base_view::dataset::collect_markdown(dir.path()).unwrap();
    let names: Vec<String> = files
        .iter()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(names, ["a.md", "sub/b.md"]);
}

#[test]
fn load_rejects_absolute_paths() {
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    write(outside.path(), "secret.md", "---\nsecret: value\n---\n");

    let error = load(dir.path(), &[outside.path().join("secret.md")], &[]).unwrap_err();

    assert!(error.to_string().contains("escapes dataset root"));
}

#[test]
fn load_rejects_parent_directory_paths() {
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    write(outside.path(), "secret.md", "---\nsecret: value\n---\n");

    let error = load(
        dir.path(),
        &[PathBuf::from("../")
            .join(outside.path().file_name().unwrap())
            .join("secret.md")],
        &[],
    )
    .unwrap_err();

    assert!(error.to_string().contains("escapes dataset root"));
}

#[cfg(unix)]
#[test]
fn collect_markdown_includes_hidden_files_and_skips_symlinked_directories() {
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    write(dir.path(), ".draft.md", "---\nstatus: Draft\n---\n");
    write(
        dir.path(),
        ".private/hidden.md",
        "---\nstatus: Hidden\n---\n",
    );
    write(
        outside.path(),
        "linked/escaped.md",
        "---\nstatus: Escaped\n---\n",
    );
    std::os::unix::fs::symlink(outside.path().join("linked"), dir.path().join("linked")).unwrap();

    let files = base_view::dataset::collect_markdown(dir.path()).unwrap();

    assert_eq!(files, [PathBuf::from(".draft.md")]);
}

#[cfg(unix)]
#[test]
fn load_rejects_symlink_outside_dataset_root() {
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    write(outside.path(), "secret.md", "---\nsecret: value\n---\n");
    std::os::unix::fs::symlink(
        outside.path().join("secret.md"),
        dir.path().join("linked.md"),
    )
    .unwrap();

    let error = load(dir.path(), &[PathBuf::from("linked.md")], &[]).unwrap_err();

    assert!(error.to_string().contains("escapes dataset root"));
}

#[cfg(unix)]
#[test]
fn load_single_rejects_symlink_outside_its_directory() {
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    write(outside.path(), "secret.csv", "secret\nvalue\n");
    std::os::unix::fs::symlink(
        outside.path().join("secret.csv"),
        dir.path().join("linked.csv"),
    )
    .unwrap();

    let error = load_single(&dir.path().join("linked.csv")).unwrap_err();

    assert!(error.to_string().contains("escapes dataset root"));
}

#[test]
fn csv_header_order_is_preserved_not_sorted() {
    let dir = tempdir().unwrap();
    write(dir.path(), "data.csv", "zeta,alpha\n1,2\n");
    let table = load_single(&dir.path().join("data.csv")).unwrap();
    assert_eq!(table.columns, vec!["zeta", "alpha"]);
}

#[test]
fn vault_loads_internal_paths_with_posix_separators_on_any_host() {
    let dir = tempdir().unwrap();
    write(dir.path(), "notes/a.md", "---\nstatus: Todo\n---\n");

    let vault = Vault::new(dir.path());
    let table = vault.load(&[PathBuf::from(r"notes\a.md")], &[]).unwrap();

    assert_eq!(table.rows[0].path, "notes/a.md");
}

#[test]
fn vault_rejects_windows_absolute_paths_even_on_unix() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());

    let error = vault
        .load(&[PathBuf::from(r"C:\outside\secret.md")], &[])
        .unwrap_err();

    assert!(error.to_string().contains("escapes dataset root"));
}
