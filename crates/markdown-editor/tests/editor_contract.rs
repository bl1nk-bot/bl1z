use markdown_editor::MarkdownEditor;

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
