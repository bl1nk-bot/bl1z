use base_view::editor::{BaseView, Document, EditorBackend, ViewDefinition, ViewError, ViewKind};
use serde_yaml::Value;
use std::collections::BTreeMap;

#[derive(Default)]
struct MemoryBackend {
    documents: BTreeMap<String, Document>,
}

impl EditorBackend for MemoryBackend {
    fn read_document(&self, path: &str) -> Result<Document, String> {
        self.documents
            .get(path)
            .cloned()
            .ok_or_else(|| format!("missing document: {path}"))
    }

    fn write_property(&mut self, path: &str, property: &str, value: Value) -> Result<(), String> {
        let document = self
            .documents
            .get_mut(path)
            .ok_or_else(|| format!("missing document: {path}"))?;
        document.properties.insert(property.to_owned(), value);
        Ok(())
    }

    fn write_content(&mut self, path: &str, content: String) -> Result<(), String> {
        let document = self
            .documents
            .get_mut(path)
            .ok_or_else(|| format!("missing document: {path}"))?;
        document.content = content;
        Ok(())
    }
}

fn definition(kind: ViewKind) -> ViewDefinition {
    ViewDefinition {
        base_file: "tasks.base".into(),
        name: "Tasks".into(),
        kind,
        files: vec!["notes/a.md".into(), "notes/b.md".into()],
        columns: vec!["status".into(), "owner".into()],
        title_property: Some("title".into()),
        group_by: Some("status".into()),
    }
}

fn backend() -> MemoryBackend {
    let mut documents = BTreeMap::new();
    documents.insert(
        "notes/a.md".into(),
        Document {
            path: "notes/a.md".into(),
            properties: BTreeMap::from([
                ("title".into(), Value::String("Alpha".into())),
                ("status".into(), Value::String("Todo".into())),
                ("owner".into(), Value::String("Ada".into())),
            ]),
            content: "Alpha body".into(),
        },
    );
    documents.insert(
        "notes/b.md".into(),
        Document {
            path: "notes/b.md".into(),
            properties: BTreeMap::from([
                ("title".into(), Value::String("Beta".into())),
                ("status".into(), Value::String("Done".into())),
                ("owner".into(), Value::String("Bob".into())),
            ]),
            content: "Beta body".into(),
        },
    );
    MemoryBackend { documents }
}

#[test]
fn renders_table_and_writes_through_backend() {
    let mut view = BaseView::new(backend(), definition(ViewKind::Table));
    let table = view.table().unwrap();
    assert_eq!(table.columns, ["status", "owner"]);
    assert_eq!(table.rows[0].cells["status"], Value::String("Todo".into()));

    view.edit_property("notes/a.md", "status", Value::String("Doing".into()))
        .unwrap();
    view.edit_content("notes/a.md", "Updated".into()).unwrap();
    let document = view.backend().documents.get("notes/a.md").unwrap();
    assert_eq!(document.properties["status"], Value::String("Doing".into()));
    assert_eq!(document.content, "Updated");

    let csv = view.table_csv().unwrap();
    assert!(csv.contains("file,status,owner\n"));
    assert!(csv.contains("notes/a.md,Doing,Ada\n"));
}

#[test]
fn table_csv_neutralizes_formula_values() {
    let mut backend = backend();
    backend
        .documents
        .get_mut("notes/a.md")
        .unwrap()
        .properties
        .insert(
            "status".into(),
            Value::String("=HYPERLINK(\"https://example.com\")".into()),
        );
    let view = BaseView::new(backend, definition(ViewKind::Table));
    let csv = view.table_csv().unwrap();
    assert!(csv.contains("'=HYPERLINK"));
}

#[test]
fn renders_all_editor_view_shapes() {
    let list = BaseView::new(backend(), definition(ViewKind::List))
        .list()
        .unwrap();
    assert_eq!(list.items[0].title, "Alpha");

    let cards = BaseView::new(backend(), definition(ViewKind::Card))
        .cards()
        .unwrap();
    assert_eq!(cards.cards.len(), 2);

    let kanban = BaseView::new(backend(), definition(ViewKind::Kanban))
        .kanban()
        .unwrap();
    assert_eq!(kanban.columns.len(), 2);

    let dashboard = BaseView::new(backend(), definition(ViewKind::Dashboard))
        .dashboard()
        .unwrap();
    assert_eq!(dashboard.total, 2);
    assert_eq!(dashboard.counts["Todo"], 1);

    let feed = BaseView::new(backend(), definition(ViewKind::Feed))
        .feed()
        .unwrap();
    assert_eq!(feed.entries[0].content, "Alpha body");
}

#[test]
fn rejects_wrong_view_kind_and_files_outside_definition() {
    let mut view = BaseView::new(backend(), definition(ViewKind::List));
    assert!(matches!(
        view.table(),
        Err(ViewError::WrongViewType("table"))
    ));
    assert!(matches!(
        view.edit_content("notes/missing.md", "content".into()),
        Err(ViewError::FileNotInView(path)) if path == "notes/missing.md"
    ));
}
