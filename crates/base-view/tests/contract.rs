use base_view::{BaseView, BaseViewError, RenderedView, View, ViewKind};
use serde_yaml::Value;
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn test_vault() -> PathBuf {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("base-view-contract-{suffix}"));
    fs::create_dir_all(root.join("Projects")).unwrap();
    fs::write(
        root.join("Projects/Alpha.md"),
        "---\ntitle: Alpha\nstatus: Todo\nowner: Ada\n---\nAlpha body\n",
    )
    .unwrap();
    fs::write(
        root.join("Projects/Beta.md"),
        "---\ntitle: Beta\nstatus: Done\nowner: Bob\n---\nBeta body\n",
    )
    .unwrap();
    root
}

fn view(name: &str, kind: ViewKind) -> View {
    View {
        name: name.into(),
        kind,
        columns: vec!["status".into(), "owner".into()],
        group_by: None,
        title_property: Some("title".into()),
    }
}

#[test]
fn persists_records_and_renders_table_and_csv() {
    let root = test_vault();
    let mut base = BaseView::open(&root, "project.base.json").unwrap();
    base.set_files(["Projects/Alpha.md", "Projects/Beta.md"])
        .unwrap();
    base.set_view(view("tasks", ViewKind::Table)).unwrap();

    base.set_property(
        "Projects/Alpha.md",
        "status",
        Value::String("In Progress".into()),
    )
    .unwrap();
    base.set_content("Projects/Alpha.md", "Updated body\n")
        .unwrap();

    let rendered = base.render("tasks").unwrap();
    let RenderedView::Table { columns, rows } = rendered else {
        panic!("expected table view");
    };
    assert_eq!(columns, vec!["status", "owner"]);
    assert_eq!(rows[0].cells["status"], "In Progress");
    assert_eq!(
        fs::read_to_string(root.join("Projects/Alpha.md")).unwrap(),
        "---\nowner: Ada\nstatus: In Progress\ntitle: Alpha\n---\nUpdated body\n"
    );

    let csv = base.export_table_csv("tasks").unwrap();
    assert!(csv.starts_with("path,status,owner\n"));
    assert!(csv.contains("Projects/Alpha.md,In Progress,Ada\n"));
}

#[test]
fn renders_all_view_kinds_from_latest_records() {
    let root = test_vault();
    let mut base = BaseView::open(&root, "project.base.json").unwrap();
    base.set_files(["Projects/Alpha.md", "Projects/Beta.md"])
        .unwrap();

    base.set_view(view("list", ViewKind::List)).unwrap();
    base.set_view(view("cards", ViewKind::Card)).unwrap();
    base.set_view(View {
        name: "kanban".into(),
        kind: ViewKind::Kanban,
        columns: vec!["owner".into()],
        group_by: Some("status".into()),
        title_property: Some("title".into()),
    })
    .unwrap();
    base.set_view(View {
        name: "dashboard".into(),
        kind: ViewKind::Dashboard,
        columns: vec![],
        group_by: Some("status".into()),
        title_property: None,
    })
    .unwrap();
    base.set_view(view("feed", ViewKind::Feed)).unwrap();

    assert!(matches!(
        base.render("list").unwrap(),
        RenderedView::List { items }
            if items.iter().map(|item| item.title.as_str()).collect::<Vec<_>>() == ["Alpha", "Beta"]
                && items[0].path == "Projects/Alpha.md"
    ));
    assert!(
        matches!(base.render("cards").unwrap(), RenderedView::Card { cards } if cards.len() == 2)
    );
    assert!(
        matches!(base.render("kanban").unwrap(), RenderedView::Kanban { columns, .. } if columns.len() == 2)
    );
    assert!(
        matches!(base.render("dashboard").unwrap(), RenderedView::Dashboard(data) if data.total == 2 && data.counts_by_value.len() == 2)
    );
    assert!(
        matches!(base.render("feed").unwrap(), RenderedView::Feed { entries } if entries[0].content == "Alpha body\n")
    );
}

#[test]
fn rejects_missing_views_and_unsafe_paths() {
    let root = test_vault();
    let mut base = BaseView::open(&root, "project.base.json").unwrap();
    assert!(
        matches!(base.render("missing"), Err(BaseViewError::ViewNotFound(name)) if name == "missing")
    );
    assert!(matches!(
        base.read_record("../secret.md"),
        Err(BaseViewError::InvalidPath(_))
    ));
    assert!(matches!(
        base.set_files(["../secret.md"]),
        Err(BaseViewError::InvalidPath(_))
    ));
}

#[test]
fn preserves_body_and_parses_crlf_frontmatter() {
    let root = test_vault();
    fs::write(
        root.join("Projects/Alpha.md"),
        "---\r\ntitle: Alpha\r\n---\r\n\r\nBody\n",
    )
    .unwrap();
    let mut base = BaseView::open(&root, "project.base.json").unwrap();
    base.set_files(["Projects/Alpha.md"]).unwrap();
    assert_eq!(
        base.read_record("Projects/Alpha.md").unwrap().content,
        "\r\nBody\n"
    );
    base.set_content("Projects/Alpha.md", "\n\nBody\n").unwrap();
    assert!(fs::read_to_string(root.join("Projects/Alpha.md"))
        .unwrap()
        .ends_with("---\n\n\nBody\n"));
}

#[test]
fn malformed_delimiter_and_non_string_key_are_not_silently_accepted() {
    let root = test_vault();
    fs::write(
        root.join("Projects/Alpha.md"),
        "---\ntitle: Alpha\n---not-a-delimiter\nBody\n",
    )
    .unwrap();
    let mut base = BaseView::open(&root, "project.base.json").unwrap();
    base.set_files(["Projects/Alpha.md"]).unwrap();
    let record = base.read_record("Projects/Alpha.md").unwrap();
    assert!(record.properties.is_empty());
    assert!(record.content.starts_with("---\n"));

    fs::write(root.join("Projects/Alpha.md"), "---\n1: value\n---\nBody\n").unwrap();
    assert!(matches!(
        base.read_record("Projects/Alpha.md"),
        Err(BaseViewError::InvalidPath(message)) if message.contains("keys")
    ));
}

#[cfg(unix)]
#[test]
fn rejects_symlink_escape() {
    use std::os::unix::fs::symlink;
    let root = test_vault();
    let root_name = root.file_name().unwrap().to_string_lossy();
    let outside = root
        .parent()
        .unwrap()
        .join(format!("{root_name}.outside.md"));
    fs::write(&outside, "outside").unwrap();
    symlink(&outside, root.join("Projects/link.md")).unwrap();
    let mut base = BaseView::open(&root, "project.base.json").unwrap();
    base.set_files(["Projects/link.md"]).unwrap();
    assert!(matches!(
        base.read_record("Projects/link.md"),
        Err(BaseViewError::InvalidPath(_))
    ));
    let _ = fs::remove_file(outside);
}
