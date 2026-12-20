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
    // `file.ctime` is empty where the filesystem has no creation time.
    if !row.cells["file.ctime"].is_empty() {
        assert!(row.cells["file.ctime"].contains('T'));
    }
    assert!(!row.cells["file.mtime"].is_empty());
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

fn cell<'a>(table: &'a base_view::dataset::Table, key: &str) -> &'a str {
    table.rows[0]
        .cells
        .get(key)
        .map(String::as_str)
        .unwrap_or("")
}

#[test]
fn frontmatter_tags_merge_with_inline_tags() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "a.md",
        "---\ntags: [project, rust]\n---\n#rust #note
",
    );
    let table = load(dir.path(), &[PathBuf::from("a.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.tags"), "#project, #rust, #note");
    assert_eq!(cell(&table, "file.etags"), "project, rust, note");
    assert!(cell(&table, "tags").contains("project"));
    assert!(cell(&table, "tags").contains("rust"));
}

#[test]
fn frontmatter_hashtags_are_not_inline_tags() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "a.md",
        "---\ndescription: See #issue\n---\n#real\n",
    );
    let table = load(dir.path(), &[PathBuf::from("a.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.tags"), "#real");
}

#[test]
fn markdown_links_and_images_become_links_and_embeds() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "a.md",
        "---\ntitle: A\n---\n[Text](notes/b.md) ![cover](assets/cover.png) [ext](https://example.com/x) [anchor](#top)\n",
    );
    let table = load(dir.path(), &[PathBuf::from("a.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.outlinks"), "notes/b.md");
    assert_eq!(cell(&table, "file.embeds"), "assets/cover.png");
}

#[test]
fn frontmatter_links_are_not_content_links() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "a.md",
        "---\nrelated: \"[[notes/b]]\"\n---\nBody\n",
    );
    let table = load(dir.path(), &[PathBuf::from("a.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.outlinks"), "");
}

#[test]
fn relative_links_resolve_against_the_source_folder() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "notes/a.md",
        "[[./b]] [[../other/c.md]] [[/notes/b.md]]\n",
    );
    write(dir.path(), "notes/b.md", "[[../escape]] [[a]]\n");
    write(dir.path(), "other/c.md", "x\n");
    write(dir.path(), "escape.md", "x\n");

    let files = vec![PathBuf::from("notes/a.md"), PathBuf::from("notes/b.md")];
    let table = load(dir.path(), &files, &[]).unwrap();
    assert_eq!(table.rows[0].cells["file.inlinks"], "notes/b.md");
    assert_eq!(table.rows[1].cells["file.inlinks"], "notes/a.md");
    // `../escape` from notes/ stays inside the vault.
    let escape = load(dir.path(), &[PathBuf::from("escape.md")], &[]).unwrap();
    assert_eq!(escape.rows[0].cells["file.inlinks"], "notes/b.md");
}

#[test]
fn links_escaping_the_vault_are_ignored() {
    let dir = tempdir().unwrap();
    write(dir.path(), "a.md", "[[../../outside]]\n");
    let table = load(dir.path(), &[PathBuf::from("a.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.inlinks"), "");
}

#[test]
fn duplicate_basenames_do_not_create_false_inlinks() {
    let dir = tempdir().unwrap();
    write(dir.path(), "a.md", "[[note]]\n");
    write(dir.path(), "one/note.md", "x\n");
    write(dir.path(), "two/note.md", "x\n");

    let files = vec![
        PathBuf::from("a.md"),
        PathBuf::from("one/note.md"),
        PathBuf::from("two/note.md"),
    ];
    let table = load(dir.path(), &files, &[]).unwrap();
    assert_eq!(cell(&table, "file.inlinks"), "");
    assert_eq!(table.rows[1].cells["file.inlinks"], "");
    assert_eq!(table.rows[2].cells["file.inlinks"], "");
}

#[test]
fn unique_basename_links_resolve_anywhere_in_the_vault() {
    let dir = tempdir().unwrap();
    write(dir.path(), "deep/note.md", "x\n");
    write(dir.path(), "a.md", "[[note]]\n");
    let table = load(dir.path(), &[PathBuf::from("deep/note.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.inlinks"), "a.md");
}

#[test]
fn extensionless_links_resolve_markdown_extension_too() {
    let dir = tempdir().unwrap();
    write(dir.path(), "long.md", "x\n");
    write(dir.path(), "a.md", "[[long]]\n");
    let table = load(dir.path(), &[PathBuf::from("long.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.inlinks"), "a.md");
}

#[test]
fn unreadable_notes_do_not_fail_the_whole_load() {
    let dir = tempdir().unwrap();
    write(dir.path(), "a.md", "[[b]]\n");
    write(dir.path(), "b.md", "x\n");
    // ไฟล์ note ที่ไม่ใช่ UTF-8 อ่านเป็น string ไม่ได้
    fs::write(dir.path().join("broken.md"), [0xff, 0xfe, 0x00]).unwrap();

    let table = load(dir.path(), &[PathBuf::from("b.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.inlinks"), "a.md");
}

#[test]
fn load_single_reports_inlinks_from_the_parent_folder() {
    let dir = tempdir().unwrap();
    write(dir.path(), "b.md", "x\n");
    write(dir.path(), "a.md", "[[b]]\n");

    let table = load_single(&dir.path().join("b.md")).unwrap();
    assert_eq!(table.rows[0].cells["file.inlinks"], "a.md");
}

#[test]
fn vault_load_single_uses_the_vault_root_for_absolute_links() {
    let dir = tempdir().unwrap();
    write(dir.path(), "notes/b.md", "x\n");
    write(dir.path(), "root.md", "x\n");
    write(dir.path(), "notes/a.md", "[[/root.md]] [[./b.md]]\n");

    let vault = Vault::new(dir.path());
    let table = vault.load_single(&dir.path().join("notes/b.md")).unwrap();
    assert_eq!(table.rows[0].cells["file.inlinks"], "notes/a.md");
    let root = vault.load_single(&dir.path().join("root.md")).unwrap();
    assert_eq!(root.rows[0].cells["file.inlinks"], "notes/a.md");
}

#[test]
fn markdown_heading_fragments_resolve_to_the_note() {
    let dir = tempdir().unwrap();
    write(dir.path(), "b.md", "x\n");
    write(dir.path(), "a.md", "[b](b.md#heading)\n");
    let files = vec![PathBuf::from("a.md"), PathBuf::from("b.md")];
    let table = load(dir.path(), &files, &[]).unwrap();
    assert_eq!(table.rows[0].cells["file.outlinks"], "b.md");
    assert_eq!(table.rows[1].cells["file.inlinks"], "a.md");
}

#[test]
fn markdown_names_with_apostrophes_and_parentheses_are_kept() {
    let dir = tempdir().unwrap();
    write(dir.path(), "assets/file (1).png", "png");
    write(
        dir.path(),
        "a.md",
        "[b](Bob's note.md) ![x](assets/file (1).png)\n",
    );
    let table = load(dir.path(), &[PathBuf::from("a.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.outlinks"), "Bob's note.md");
    assert_eq!(cell(&table, "file.embeds"), "assets/file (1).png");
}

#[test]
fn uri_schemes_and_protocol_relative_urls_are_not_vault_links() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "a.md",
        "[x](ftp://host/file) [y](//host/file) [z](mailto:me@example.com) [w](notes/b.md)\n",
    );
    let table = load(dir.path(), &[PathBuf::from("a.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.outlinks"), "notes/b.md");
}

#[test]
fn frontmatter_links_do_not_create_inlinks() {
    let dir = tempdir().unwrap();
    write(dir.path(), "b.md", "x\n");
    write(dir.path(), "a.md", "---\nrelated: \"[[b]]\"\n---\nBody\n");
    let table = load(dir.path(), &[PathBuf::from("b.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.inlinks"), "");
}

#[test]
fn explicit_relative_links_prefer_the_source_folder() {
    let dir = tempdir().unwrap();
    write(dir.path(), "b.md", "x\n");
    write(dir.path(), "notes/b.md", "x\n");
    write(dir.path(), "notes/a.md", "[[./b]] [[b]]\n");
    let files = vec![PathBuf::from("b.md"), PathBuf::from("notes/b.md")];
    let table = load(dir.path(), &files, &[]).unwrap();
    // root-first `[[b]]` ชี้ b.md ส่วน `[[./b]]` ชี้ notes/b.md
    assert_eq!(table.rows[0].cells["file.inlinks"], "notes/a.md");
    assert_eq!(table.rows[1].cells["file.inlinks"], "notes/a.md");
}

#[test]
fn dotted_note_names_resolve_without_an_extension() {
    let dir = tempdir().unwrap();
    write(dir.path(), "meetings/Meeting 2024.01.15.md", "x\n");
    write(dir.path(), "a.md", "[[meetings/Meeting 2024.01.15]]\n");
    let table = load(
        dir.path(),
        &[PathBuf::from("meetings/Meeting 2024.01.15.md")],
        &[],
    )
    .unwrap();
    assert_eq!(cell(&table, "file.inlinks"), "a.md");
}

#[test]
fn csv_files_are_link_targets() {
    let dir = tempdir().unwrap();
    write(dir.path(), "data.csv", "a\n1\n");
    write(dir.path(), "a.md", "[[data.csv]]\n");
    let table = load(dir.path(), &[PathBuf::from("data.csv")], &[]).unwrap();
    assert_eq!(table.rows[0].cells["file.inlinks"], "a.md");
}

#[test]
fn duplicate_frontmatter_tags_are_merged_once() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "a.md",
        "---\ntags: [project, project]\n---\n#project\n",
    );
    let table = load(dir.path(), &[PathBuf::from("a.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.tags"), "#project");
}

#[test]
fn markdown_title_with_parenthesis_does_not_swallow_links() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "a.md",
        "[b](notes/b.md \"Title (draft\") [c](notes/c.md)\n",
    );
    let table = load(dir.path(), &[PathBuf::from("a.md")], &[]).unwrap();
    assert_eq!(cell(&table, "file.outlinks"), "notes/b.md, notes/c.md");
}

#[test]
fn markdown_title_escaped_quote_and_unclosed_title_keep_later_links() {
    let dir = tempdir().unwrap();
    write(dir.path(), "b.md", "x\n");
    write(dir.path(), "c.md", "x\n");
    write(dir.path(), "d.md", "x\n");
    write(dir.path(), "a.md", "x\n");
    write(dir.path(), "e.md", "x\n");
    write(
        dir.path(),
        "a.md",
        "[b](b.md \"Title \\\"(draft\") [c](c.md \"oops\n[d](d.md) [a]('a.md) [e](e.md 'Title')\n",
    );
    let table = load(dir.path(), &[PathBuf::from("a.md")], &[]).unwrap();
    // c.md มี title ที่ไม่ปิด quote จึงไม่ใช่ link; d.md ต้องไม่หาย
    // `'a.md` ไม่ใช่ title (ไม่มีปลายทางก่อน quote) และ `[e](e.md 'Title')` เป็น link ปกติ
    assert_eq!(cell(&table, "file.outlinks"), "b.md, d.md, a.md, e.md");
}

#[test]
fn vault_load_single_keeps_the_caller_path_as_label() {
    let dir = tempdir().unwrap();
    write(dir.path(), "notes/b.md", "x\n");
    let vault = Vault::new(dir.path());
    // label คือ path ของผู้เรียกตามที่ส่งมา ไม่ใช่ path ที่ canonicalize แล้ว
    let caller = dir.path().join("notes/../notes/b.md");
    let table = vault.load_single(&caller).unwrap();
    assert_eq!(
        table.rows[0].path,
        caller.to_string_lossy().replace('\\', "/")
    );
    let error = vault
        .load_single(&dir.path().join("missing.xyz"))
        .unwrap_err();
    assert!(matches!(
        error,
        base_view::dataset::DatasetError::UnsupportedExtension(_)
    ));
}

#[test]
fn vault_load_single_rejects_paths_outside_the_root() {
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    write(dir.path(), "a.md", "x\n");
    fs::write(outside.path().join("secret.md"), "x\n").unwrap();
    let vault = Vault::new(dir.path());
    let error = vault
        .load_single(&outside.path().join("secret.md"))
        .unwrap_err();
    assert!(error.to_string().contains("escapes dataset root"));
}

#[test]
fn load_single_rejects_unsupported_extension_before_touching_disk() {
    let dir = tempdir().unwrap();
    let error = load_single(&dir.path().join("missing.xyz")).unwrap_err();
    assert!(matches!(
        error,
        base_view::dataset::DatasetError::UnsupportedExtension(_)
    ));
}

// `file.hasLink("notes/b.md")` ต้องจริงเมื่อลิงก์ในเนื้อหาชี้ไปที่ไฟล์นั้น ไม่ว่าจะเขียนเป็น
// `[[./b]]` (นับจากโฟลเดอร์ต้นทาง) หรือชื่อเปล่า `[[b]]` ที่มีไฟล์ชื่อนั้นไฟล์เดียว
#[test]
fn has_link_matches_the_file_a_link_resolves_to() {
    use base_view::expr::eval_bool;
    let dir = tempdir().unwrap();
    write(dir.path(), "notes/a.md", "[[./b]]\n");
    write(dir.path(), "notes/c.md", "[[b]]\n");
    write(dir.path(), "notes/b.md", "x\n");
    let files = vec![PathBuf::from("notes/a.md"), PathBuf::from("notes/c.md")];
    let table = load(dir.path(), &files, &[]).unwrap();
    for row in &table.rows {
        assert!(
            eval_bool(r#"file.hasLink("notes/b.md")"#, row).unwrap(),
            "{}",
            row.path
        );
        assert!(!eval_bool(r#"file.hasLink("notes/x.md")"#, row).unwrap());
    }
}

// `file.hasLink("b")` แบบชื่อเปล่าต้องจริงเมื่อลิงก์เขียนเป็น `[[./b]]` เช่นเดียวกับ `[[b]]`
// และโน้ตที่ไม่มีลิงก์ต้องได้ `file.outlink_paths` เป็น list ว่าง ไม่ใช่ไม่มีค่า
#[test]
fn has_link_by_bare_name_and_empty_outlink_paths() {
    use base_view::expr::{compile, eval_bool};
    let dir = tempdir().unwrap();
    write(dir.path(), "notes/a.md", "[[./b]]\n");
    write(dir.path(), "notes/b.md", "x\n");
    let files = vec![PathBuf::from("notes/a.md"), PathBuf::from("notes/b.md")];
    let table = load(dir.path(), &files, &[]).unwrap();
    assert!(eval_bool(r#"file.hasLink("b")"#, &table.rows[0]).unwrap());
    let empty = compile("file.outlink_paths")
        .unwrap()
        .eval_value(&table.rows[1])
        .unwrap();
    assert_eq!(empty, bl1z::Value::Array(vec![]));
}

// `file.hasLink("/b.md")` คือ b.md ที่ root ของคลัง: โน้ตที่ลิงก์ไป notes/b.md อย่างเดียว
// ต้องได้ false (ชื่อเปล่า "b" ยังจับคู่ชื่อไฟล์ได้ตามเดิม)
#[test]
fn rooted_has_link_does_not_match_a_nested_file() {
    use base_view::expr::eval_bool;
    let dir = tempdir().unwrap();
    write(dir.path(), "a.md", "[[notes/b]]\n");
    write(dir.path(), "notes/b.md", "x\n");
    write(dir.path(), "b.md", "root\n");
    let files = vec![PathBuf::from("a.md")];
    let table = load(dir.path(), &files, &[]).unwrap();
    assert!(!eval_bool(r#"file.hasLink("/b.md")"#, &table.rows[0]).unwrap());
    assert!(eval_bool(r#"file.hasLink("b")"#, &table.rows[0]).unwrap());
}

// frontmatter ที่ใช้ alias ซ้อนขยายเป็นข้อมูลมหาศาลจาก YAML ไม่กี่ KB (YAML bomb):
// อ่านไม่ผ่านพร้อมเหตุผล (ถ้าขยายจนจบจะได้แถว) ส่วน alias ที่ใช้ซ้ำนิดหน่อยยังอ่านได้
#[test]
fn yaml_alias_bomb_in_frontmatter_is_rejected() {
    let dir = tempdir().unwrap();
    let items = vec!["x"; 300].join(", ");
    let aliases = vec!["*a"; 3000].join(", ");
    write(
        dir.path(),
        "bomb.md",
        &format!("---\nlist: &a [{items}]\nboom: [{aliases}]\n---\n"),
    );
    match load(dir.path(), &[PathBuf::from("bomb.md")], &[]) {
        Ok(_) => panic!("frontmatter ที่ alias ข้อความยาวซ้ำ 2,000 ครั้งต้องอ่านไม่ผ่าน"),
        Err(error) => assert!(error.to_string().contains("frontmatter"), "{error}"),
    }
    write(
        dir.path(),
        "small.md",
        "---\nbase: &b [a, b]\ncopy: *b\nplain: [a, b]\n---\n",
    );
    let table = load(dir.path(), &[PathBuf::from("small.md")], &[]).unwrap();
    let cells = &table.rows[0].cells;
    assert!(cells.contains_key("copy"));
    assert_eq!(cells.get("copy"), cells.get("plain"));
}

// frontmatter ที่มีคีย์ซ้ำ (status สองครั้ง) อ่านไม่ผ่านพร้อมเหตุผล เหมือนตัวอ่าน YAML ปกติ
// ไม่เงียบแล้วเก็บค่าหลังสุด ผู้ใช้จึงรู้ว่าโน้ตนั้นมีปัญหา
#[test]
fn duplicate_frontmatter_key_is_rejected() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "dup.md",
        "---\nstatus: todo\nstatus: done\n---\n",
    );
    let error = load(dir.path(), &[PathBuf::from("dup.md")], &[]).unwrap_err();
    assert!(error.to_string().contains("frontmatter"), "{error}");
}

// ข้อความยาวที่ตั้งชื่อไว้ (`&a`) แล้วเล่นซ้ำด้วย alias หลายครั้ง: ทุกครั้งคัดลอกข้อความทั้งก้อน
// frontmatter ยาวราว 100 KB จึงขยายเป็นหลายร้อย MB ได้ ต้องอ่านไม่ผ่านพร้อมเหตุผล
// ส่วนข้อความยาวที่ใช้ซ้ำครั้งเดียวยังอ่านได้
#[test]
fn long_text_repeated_by_aliases_is_rejected() {
    let dir = tempdir().unwrap();
    let text = "x".repeat(100_000);
    let aliases = vec!["*a"; 2_000].join(", ");
    write(
        dir.path(),
        "bomb.md",
        &format!("---\nbig: &a {text}\ncopies: [{aliases}]\n---\n"),
    );
    match load(dir.path(), &[PathBuf::from("bomb.md")], &[]) {
        Ok(_) => panic!("frontmatter ที่ alias ข้อความยาวซ้ำ 2,000 ครั้งต้องอ่านไม่ผ่าน"),
        Err(error) => assert!(error.to_string().contains("frontmatter"), "{error}"),
    }
    write(
        dir.path(),
        "once.md",
        &format!("---\nbig: &a {text}\ncopy: *a\n---\n"),
    );
    assert!(load(dir.path(), &[PathBuf::from("once.md")], &[]).is_ok());
}
