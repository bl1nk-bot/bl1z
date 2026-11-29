use egui::{
    text::{CCursor, CCursorRange},
    Key, KeyboardShortcut, Modifiers, RichText, TextEdit, Ui,
};
use std::ops::Range;

const HISTORY_LIMIT: usize = 100;

/// Markdown editor component.
///
/// Owns only the in-memory text and editing state.
/// It does not read or write files and does not render a preview.
///
/// Selection positions ([`Self::selected_range`]) are **character indices**,
/// not byte offsets, so they stay valid for multi-byte text such as Thai or
/// accented Latin. [`Self::set_text`] replaces the document and clears history.
///
/// # Examples
///
/// Search, replace across Unicode text, then undo and redo:
///
/// ```
/// use markdown_editor::MarkdownEditor;
///
/// let mut editor = MarkdownEditor::new("notes", "héllo wörld");
/// editor.set_search("wörld");
/// assert!(editor.find_next());
/// assert_eq!(editor.selected_range(), 6..11); // character indices
///
/// editor.replace_selection("Rust");
/// assert_eq!(editor.text(), "héllo Rust");
///
/// editor.undo();
/// assert_eq!(editor.text(), "héllo wörld");
/// editor.redo();
/// assert_eq!(editor.text(), "héllo Rust");
/// ```
pub struct MarkdownEditor {
    text: String,
    search: String,
    selection: Range<usize>,
    selection_needs_sync: bool,
    undo: Vec<String>,
    redo: Vec<String>,
    id: String,
    /// Set by `set_text`; `show` then clears egui's own undo history.
    clear_native_history: bool,
    /// Set after a successful "Next"; `show` then focuses the editor.
    focus_editor: bool,
}

impl MarkdownEditor {
    /// Create an editor.
    ///
    /// # Arguments
    ///
    /// * `id` - Unique egui id source; use a distinct value per editor instance.
    /// * `text` - Initial document text.
    ///
    /// # Returns
    ///
    /// A new editor with an empty selection and empty history.
    ///
    /// # Examples
    ///
    /// ```
    /// use markdown_editor::MarkdownEditor;
    ///
    /// let editor = MarkdownEditor::new("notes", "# Title");
    /// assert_eq!(editor.text(), "# Title");
    /// assert!(!editor.can_undo());
    /// ```
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            search: String::new(),
            selection: 0..0,
            selection_needs_sync: false,
            undo: Vec::new(),
            redo: Vec::new(),
            id: id.into(),
            clear_native_history: false,
            focus_editor: false,
        }
    }

    /// Returns the current document text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replace the editor content from the host without touching the filesystem.
    ///
    /// The selection resets to the start and both the component history and the
    /// egui widget's own undo history are cleared, so Undo cannot cross
    /// documents.
    ///
    /// # Arguments
    ///
    /// * `text` - The new document text.
    ///
    /// # Examples
    ///
    /// ```
    /// use markdown_editor::MarkdownEditor;
    ///
    /// let mut editor = MarkdownEditor::new("notes", "old");
    /// editor.replace_selection("older");
    /// assert!(editor.can_undo());
    /// editor.set_text("new");
    /// assert_eq!(editor.text(), "new");
    /// assert!(!editor.can_undo());
    /// ```
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.selection = 0..0;
        self.selection_needs_sync = true;
        self.clear_native_history = true;
        self.undo.clear();
        self.redo.clear();
    }

    /// Set the search query used by [`Self::find_next`] and the toolbar.
    ///
    /// # Arguments
    ///
    /// * `search` - Text to search for; an empty string disables searching.
    pub fn set_search(&mut self, search: impl Into<String>) {
        self.search = search.into();
        self.selection = 0..0;
        self.selection_needs_sync = true;
    }

    /// Returns the current selection as a range of character indices
    /// (not byte offsets).
    pub fn selected_range(&self) -> Range<usize> {
        self.selection.clone()
    }

    /// Returns `true` when [`Self::undo`] would change the text.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Returns `true` when [`Self::redo`] would change the text.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Revert to the previous text in the component history, if any.
    pub fn undo(&mut self) {
        if let Some(previous) = self.undo.pop() {
            push_history(&mut self.redo, self.text.clone());
            self.text = previous;
            self.clamp_selection();
            self.selection_needs_sync = true;
        }
    }

    /// Re-apply the most recently undone text, if any.
    pub fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            push_history(&mut self.undo, self.text.clone());
            self.text = next;
            self.clamp_selection();
            self.selection_needs_sync = true;
        }
    }

    /// Render the editor component inside the host application's egui UI.
    /// This renders only the Markdown editing surface and toolbar.
    pub fn show(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.can_undo(), egui::Button::new("Undo"))
                .clicked()
            {
                self.undo();
            }
            if ui
                .add_enabled(self.can_redo(), egui::Button::new("Redo"))
                .clicked()
            {
                self.redo();
            }

            ui.separator();

            if ui.button(RichText::new("B").strong()).clicked() {
                self.wrap_selection("**", "**");
            }
            if ui.button(RichText::new("I").italics()).clicked() {
                self.wrap_selection("*", "*");
            }
            if ui.button("Code").clicked() {
                self.wrap_selection("`", "`");
            }
            if ui.button("Link").clicked() {
                self.wrap_selection("[", "](url)");
            }

            ui.separator();

            if ui.button("H1").clicked() {
                self.toggle_line_prefix("# ");
            }
            if ui.button("H2").clicked() {
                self.toggle_line_prefix("## ");
            }
            if ui.button("• List").clicked() {
                self.toggle_line_prefix("- ");
            }
            if ui.button("☐ Task").clicked() {
                self.toggle_line_prefix("- [ ] ");
            }
            if ui.button("> Quote").clicked() {
                self.toggle_line_prefix("> ");
            }
        });

        ui.horizontal(|ui| {
            ui.label("Find:");
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .id_source(format!("{}-search", self.id))
                    .desired_width(220.0),
            );

            if ui.button("Next").clicked() && self.find_next() {
                // Only when a match was selected, and never while typing in Find.
                self.focus_editor = true;
            }

            if ui.button("Replace selection").clicked() {
                self.replace_selection(&self.search.clone());
            }
        });

        let text_edit_id = ui.make_persistent_id(&self.id);
        if self.selection_needs_sync || self.clear_native_history {
            let mut text_edit_state =
                TextEdit::load_state(ui.ctx(), text_edit_id).unwrap_or_default();
            if self.selection_needs_sync {
                let selection = self.normalized_selection();
                text_edit_state
                    .cursor
                    .set_char_range(Some(CCursorRange::two(
                        CCursor::new(selection.start),
                        CCursor::new(selection.end),
                    )));
            }
            if self.clear_native_history {
                text_edit_state.clear_undoer();
                self.clear_native_history = false;
            }
            TextEdit::store_state(ui.ctx(), text_edit_id, text_edit_state);
        }

        if self.focus_editor {
            ui.memory_mut(|memory| memory.request_focus(text_edit_id));
            self.focus_editor = false;
        }

        // Route keyboard Undo/Redo through the component history. egui's native
        // handling would change the text behind our back, and the change would
        // then be recorded as a new edit that wipes the redo stack.
        if ui.memory(|memory| memory.has_focus(text_edit_id)) {
            let redo_shortcuts = [
                KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z),
                KeyboardShortcut::new(Modifiers::COMMAND, Key::Y),
            ];
            let undo_shortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
            let (redo, undo) = ui.input_mut(|input| {
                let redo = redo_shortcuts
                    .iter()
                    .any(|shortcut| input.consume_shortcut(shortcut));
                (redo, !redo && input.consume_shortcut(&undo_shortcut))
            });
            if redo {
                self.redo();
            } else if undo {
                self.undo();
            }
        }

        let before = self.text.clone();
        let output = TextEdit::multiline(&mut self.text)
            .id_source(&self.id)
            .desired_width(f32::INFINITY)
            .desired_rows(20)
            .code_editor()
            .show(ui);

        if let Some(cursor_range) = output.cursor_range {
            self.selection = cursor_range.as_sorted_char_range();
            self.clamp_selection();
        }
        output.state.store(ui.ctx(), output.response.id);
        self.selection_needs_sync = false;

        if self.text != before {
            push_history(&mut self.undo, before);
            self.redo.clear();
        }
    }

    /// Wrap the current selection, or insert paired markers at the cursor.
    pub fn wrap_selection(&mut self, before: &str, after: &str) {
        let range = self.normalized_selection();
        let selected = char_slice(&self.text, range.clone()).to_owned();

        self.push_undo();

        let replacement = format!("{before}{selected}{after}");
        replace_chars(&mut self.text, range.clone(), &replacement);

        let before_len = before.chars().count();
        let selected_len = selected.chars().count();
        self.selection = if range.is_empty() {
            let cursor = range.start + before_len;
            cursor..cursor
        } else {
            let start = range.start + before_len;
            start..start + selected_len
        };
        self.selection_needs_sync = true;
    }

    /// Toggle a Markdown prefix on the selected lines, or the current line.
    pub fn toggle_line_prefix(&mut self, prefix: &str) {
        let range = self.line_selection();
        let selected = char_slice(&self.text, range.clone()).to_owned();
        if selected.is_empty() {
            self.push_undo();
            replace_chars(&mut self.text, range.clone(), prefix);
            let replacement_len = prefix.chars().count();
            self.selection = range.start + replacement_len..range.start + replacement_len;
            self.selection_needs_sync = true;
            return;
        }

        let lines: Vec<&str> = selected.split_inclusive('\n').collect();
        let mut non_empty_lines = lines
            .iter()
            .filter(|line| !line.trim_end_matches('\n').is_empty());
        let all_prefixed = non_empty_lines.clone().next().is_some_and(|_| {
            non_empty_lines.all(|line| line.trim_end_matches('\n').starts_with(prefix))
        });

        let mut replacement = String::new();
        for line in lines {
            if all_prefixed {
                replacement.push_str(&remove_prefix_from_line(line, prefix));
            } else {
                replacement.push_str(prefix);
                replacement.push_str(line);
            }
        }

        self.push_undo();
        let replacement_len = replacement.chars().count();
        replace_chars(&mut self.text, range.clone(), &replacement);
        self.selection = range.start..range.start + replacement_len;
        self.selection_needs_sync = true;
    }

    /// Replace the current selection with arbitrary text.
    pub fn replace_selection(&mut self, replacement: &str) {
        let range = self.normalized_selection();
        self.push_undo();

        let replacement_len = replacement.chars().count();
        replace_chars(&mut self.text, range.clone(), replacement);
        self.selection = range.start + replacement_len..range.start + replacement_len;
        self.selection_needs_sync = true;
    }

    /// Select the next occurrence of the search text after the current selection.
    pub fn find_next(&mut self) -> bool {
        if self.search.is_empty() {
            return false;
        }

        let start_byte = char_to_byte(&self.text, self.selection.end);
        let found = self.text[start_byte..]
            .find(&self.search)
            .map(|offset| start_byte + offset)
            .or_else(|| self.text.find(&self.search));

        if let Some(byte_start) = found {
            let byte_end = byte_start + self.search.len();
            let start = self.text[..byte_start].chars().count();
            let end = self.text[..byte_end].chars().count();
            self.selection = start..end;
            self.selection_needs_sync = true;
            true
        } else {
            false
        }
    }

    fn push_undo(&mut self) {
        push_history(&mut self.undo, self.text.clone());
        self.redo.clear();
    }

    fn normalized_selection(&self) -> Range<usize> {
        let len = self.text.chars().count();
        let start = self.selection.start.min(len);
        let end = self.selection.end.min(len);
        start.min(end)..start.max(end)
    }

    fn line_selection(&self) -> Range<usize> {
        let selection = self.normalized_selection();
        let cursor = selection.start;

        let chars: Vec<char> = self.text.chars().collect();
        let mut start = cursor.min(chars.len());
        while start > 0 && chars[start - 1] != '\n' {
            start -= 1;
        }

        let mut end = selection.end.min(chars.len());
        if selection.is_empty() {
            end = cursor.min(chars.len());
        } else if end > selection.start && chars[end - 1] == '\n' {
            // A selection ending at a line start does not include that line:
            // use the final selected character to find the last line.
            end -= 1;
        }
        while end < chars.len() && chars[end] != '\n' {
            end += 1;
        }
        if end < chars.len() && chars[end] == '\n' {
            end += 1;
        }

        start..end
    }

    fn clamp_selection(&mut self) {
        let len = self.text.chars().count();
        self.selection.start = self.selection.start.min(len);
        self.selection.end = self.selection.end.min(len);
    }
}

fn push_history(stack: &mut Vec<String>, text: String) {
    if stack.last() != Some(&text) {
        stack.push(text);
        if stack.len() > HISTORY_LIMIT {
            stack.remove(0);
        }
    }
}

fn char_slice(text: &str, range: Range<usize>) -> &str {
    let start = char_to_byte(text, range.start);
    let end = char_to_byte(text, range.end);
    &text[start..end]
}

fn replace_chars(text: &mut String, range: Range<usize>, replacement: &str) {
    let start = char_to_byte(text, range.start);
    let end = char_to_byte(text, range.end);
    text.replace_range(start..end, replacement);
}

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(byte_index, _)| byte_index)
        .unwrap_or(text.len())
}

fn remove_prefix_from_line(line: &str, prefix: &str) -> String {
    let newline = if line.ends_with('\n') { "\n" } else { "" };
    let body = line.trim_end_matches('\n');
    format!("{}{}", body.strip_prefix(prefix).unwrap_or(body), newline)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_selection() {
        let mut editor = MarkdownEditor::new("test", "hello");
        editor.selection = 0..5;
        editor.wrap_selection("**", "**");
        assert_eq!(editor.text(), "**hello**");
    }

    #[test]
    fn replaces_selection() {
        let mut editor = MarkdownEditor::new("test", "hello world");
        editor.selection = 6..11;
        editor.replace_selection("Rust");
        assert_eq!(editor.text(), "hello Rust");
    }

    #[test]
    fn toggle_prefix_on_empty_editor_syncs_selection() {
        let mut editor = MarkdownEditor::new("test", "");
        editor.toggle_line_prefix("# ");
        assert_eq!(editor.text(), "# ");
        assert_eq!(editor.selected_range(), 2..2);
        assert!(editor.selection_needs_sync);
    }

    #[test]
    fn selection_ending_at_line_start_excludes_next_line() {
        let mut editor = MarkdownEditor::new("test", "a\nb\nc");
        editor.selection = 0..2; // "a\n", ends at the start of "b"
        editor.toggle_line_prefix("- ");
        assert_eq!(editor.text(), "- a\nb\nc");
        editor.toggle_line_prefix("- ");
        assert_eq!(editor.text(), "a\nb\nc");
    }

    /// Run one egui frame and return the editor's widget id.
    fn run_frame(
        ctx: &egui::Context,
        editor: &mut MarkdownEditor,
        input: egui::RawInput,
    ) -> egui::Id {
        let mut id = egui::Id::NULL;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                id = ui.make_persistent_id(&editor.id);
                editor.show(ui);
            });
        });
        id
    }

    #[test]
    fn set_text_after_show_clears_native_undo_history() {
        let ctx = egui::Context::default();
        let mut editor = MarkdownEditor::new("test", "first");
        let id = run_frame(&ctx, &mut editor, egui::RawInput::default());

        let mut state = TextEdit::load_state(&ctx, id).unwrap_or_default();
        let range = CCursorRange::one(CCursor::new(0));
        let mut undoer = state.undoer();
        undoer.add_undo(&(range, "first".to_owned()));
        state.set_undoer(undoer);
        TextEdit::store_state(&ctx, id, state);
        let current = (range, "second".to_owned());
        assert!(TextEdit::load_state(&ctx, id)
            .unwrap()
            .undoer()
            .has_undo(&current));

        editor.set_text("second");
        run_frame(&ctx, &mut editor, egui::RawInput::default());

        let state = TextEdit::load_state(&ctx, id).unwrap_or_default();
        assert!(!state.undoer().has_undo(&current));
        assert!(!editor.clear_native_history);
    }

    #[test]
    fn undo_redo_work() {
        let mut editor = MarkdownEditor::new("test", "before");
        editor.selection = 0..6;
        editor.replace_selection("after");
        assert_eq!(editor.text(), "after");

        editor.undo();
        assert_eq!(editor.text(), "before");

        editor.redo();
        assert_eq!(editor.text(), "after");
    }
}
