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

    assert!(
        matches!(base.render("list").unwrap(), RenderedView::List { items } if items == ["Alpha", "Beta"])
    );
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
