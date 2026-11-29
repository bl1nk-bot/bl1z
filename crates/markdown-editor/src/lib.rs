use egui::{
    text::{CCursor, CCursorRange},
    RichText, TextEdit, Ui,
};
use std::ops::Range;

const HISTORY_LIMIT: usize = 100;

/// Markdown editor component.
///
/// Owns only the in-memory text and editing state.
/// It does not read or write files and does not render a preview.
pub struct MarkdownEditor {
    text: String,
    search: String,
    selection: Range<usize>,
    selection_needs_sync: bool,
    undo: Vec<String>,
    redo: Vec<String>,
    id: String,
}

impl MarkdownEditor {
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            search: String::new(),
            selection: 0..0,
            selection_needs_sync: false,
            undo: Vec::new(),
            redo: Vec::new(),
            id: id.into(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replace the editor content from the host without touching the filesystem.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.selection = 0..0;
        self.selection_needs_sync = true;
        self.undo.clear();
        self.redo.clear();
    }

    /// Set the search query used by [`Self::find_next`] and the toolbar.
    pub fn set_search(&mut self, search: impl Into<String>) {
        self.search = search.into();
        self.selection = 0..0;
        self.selection_needs_sync = true;
    }

    pub fn selected_range(&self) -> Range<usize> {
        self.selection.clone()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some(previous) = self.undo.pop() {
            push_history(&mut self.redo, self.text.clone());
            self.text = previous;
            self.clamp_selection();
            self.selection_needs_sync = true;
        }
    }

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

            if ui.button("Next").clicked() {
                self.find_next();
            }

            if ui.button("Replace selection").clicked() {
                self.replace_selection(&self.search.clone());
            }
        });

        let before = self.text.clone();

        let text_edit_id = ui.make_persistent_id(&self.id);
        if self.selection_needs_sync {
            let mut text_edit_state =
                TextEdit::load_state(ui.ctx(), text_edit_id).unwrap_or_default();
            let selection = self.normalized_selection();
            text_edit_state
                .cursor
                .set_char_range(Some(CCursorRange::two(
                    CCursor::new(selection.start),
                    CCursor::new(selection.end),
                )));
            TextEdit::store_state(ui.ctx(), text_edit_id, text_edit_state);
        }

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
