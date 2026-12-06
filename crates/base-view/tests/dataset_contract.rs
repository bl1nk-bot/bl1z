use base_view::dataset::{load, load_single};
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
        "---\nstatus: Todo\npriority: 2\n---\nBody\n",
    );

    let files = vec![PathBuf::from("notes/a.md")];
    let table = load(dir.path(), &files, &[]).unwrap();

    assert_eq!(table.rows.len(), 1);
    let row = &table.rows[0];
    assert_eq!(row.cells.get("status").map(String::as_str), Some("Todo"));
    assert_eq!(row.cells.get("priority").map(String::as_str), Some("2"));
    assert_eq!(row.cells.get("file.name").map(String::as_str), Some("a"));
    assert_eq!(row.cells.get("file.ext").map(String::as_str), Some("md"));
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
fn order_goes_first_then_discovered_columns() {
    let dir = tempdir().unwrap();
    write(dir.path(), "a.md", "---\nstatus: Todo\nz: 1\n---\n");
    write(dir.path(), "b.md", "---\nstatus: Done\n---\n");

    let files = vec![PathBuf::from("a.md"), PathBuf::from("b.md")];
    let order = vec!["file.name".to_owned(), "status".to_owned()];
    let table = load(dir.path(), &files, &order).unwrap();

    assert_eq!(&table.columns[..2], ["file.name", "status"]);
    assert!(table.columns.contains(&"z".to_owned()));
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
