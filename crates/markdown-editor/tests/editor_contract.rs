use markdown_editor::MarkdownEditor;

#[test]
fn syncs_toolbar_selection_into_egui_text_edit_state() {
    let mut editor = MarkdownEditor::new("note", "hello world");
    editor.set_search("world");
    assert!(editor.find_next());

    let ctx = egui::Context::default();
    let mut egui_selection = None;
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let id = ui.make_persistent_id("note");
            editor.show(ui);
            egui_selection = egui::TextEdit::load_state(ui.ctx(), id)
                .and_then(|state| state.cursor.char_range())
                .map(|range| {
                    let [start, end] = range.sorted();
                    start.index..end.index
                });
        });
    });

    assert_eq!(egui_selection, Some(6..11));
}

#[test]
fn replaces_found_unicode_selection_and_supports_undo_redo() {
    let mut editor = MarkdownEditor::new("note", "สวัสดี โลก");
    editor.set_search("โลก");
    assert!(editor.find_next());
    editor.replace_selection("Rust");
    assert_eq!(editor.text(), "สวัสดี Rust");
    assert!(editor.can_undo());

    editor.undo();
    assert_eq!(editor.text(), "สวัสดี โลก");
    editor.redo();
    assert_eq!(editor.text(), "สวัสดี Rust");
}

#[test]
fn toggles_markdown_prefix_and_wraps_cursor() {
    let mut editor = MarkdownEditor::new("note", "first\nsecond");
    editor.toggle_line_prefix("- ");
    assert_eq!(editor.text(), "- first\nsecond");

    editor.set_search("first");
    assert!(editor.find_next());
    editor.wrap_selection("**", "**");
    assert_eq!(editor.text(), "- **first**\nsecond");
}

#[test]
fn toggles_markdown_prefix_on_an_empty_line() {
    let mut editor = MarkdownEditor::new("note", "\n");
    editor.toggle_line_prefix("- ");

    assert_eq!(editor.text(), "- \n");
}

#[test]
fn set_text_resets_selection_and_history() {
    let mut editor = MarkdownEditor::new("note", "old");
    editor.replace_selection("new");
    assert!(editor.can_undo());

    editor.set_text("fresh");
    assert_eq!(editor.text(), "fresh");
    assert_eq!(editor.selected_range(), 0..0);
    assert!(!editor.can_undo());
    assert!(!editor.can_redo());
}

#[test]
fn set_text_clears_redo_history_after_undo() {
    let mut editor = MarkdownEditor::new("note", "old");
    editor.replace_selection("new");
    editor.undo();
    assert!(editor.can_redo());

    editor.set_text("fresh");

    assert_eq!(editor.text(), "fresh");
    assert!(!editor.can_undo());
    assert!(!editor.can_redo());
}
