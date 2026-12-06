//! UI-free autocomplete engine.
//!
//! Maps `(buffer, cursor_char_index)` to completion candidates from a symbol
//! table (function names + context variable names). It is inspired by the
//! *concept* of trigger/prefix matching in text expanders such as espanso's
//! `espanso-match`, but implemented from scratch — we deliberately do **not**
//! copy espanso code, which is GPL-3.0, into this MIT/Apache-2.0 workspace.
//!
//! No UI dependency: the app owns the popup and key handling; core owns the
//! prefix→candidate matching so it is unit-testable without GPUI.

/// What a completion candidate refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    /// A callable, e.g. `sum(array)`.
    Function,
    /// A bound value, e.g. a context variable `score`.
    Variable,
}

/// A symbol the engine can complete against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// Identifier as typed, e.g. `sum`.
    pub name: String,
    /// Whether the symbol is a function or a variable.
    pub kind: SymbolKind,
    /// Optional display signature, e.g. `sum(array)`.
    pub signature: Option<String>,
}

impl Symbol {
    /// Build a function symbol with a display signature.
    pub fn function(name: impl Into<String>, signature: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: SymbolKind::Function,
            signature: Some(signature.into()),
        }
    }

    /// Build a context-variable symbol.
    pub fn variable(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: SymbolKind::Variable,
            signature: None,
        }
    }
}

/// A resolved completion candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    /// Identifier to insert.
    pub name: String,
    /// Whether the candidate is a function or a variable.
    pub kind: SymbolKind,
    /// Optional display signature.
    pub signature: Option<String>,
}

/// Prefix-based completion over a fixed symbol table.
#[derive(Debug, Clone, Default)]
pub struct CompletionEngine {
    symbols: Vec<Symbol>,
}

impl CompletionEngine {
    /// Build an engine over `symbols`.
    pub fn new(symbols: Vec<Symbol>) -> Self {
        Self { symbols }
    }

    /// Build from any iterator of symbols.
    pub fn from_symbols(symbols: impl IntoIterator<Item = Symbol>) -> Self {
        Self {
            symbols: symbols.into_iter().collect(),
        }
    }

    /// The symbol table backing this engine.
    pub fn symbols(&self) -> &[Symbol] {
        &self.symbols
    }

    /// Candidates for the identifier immediately left of `cursor`.
    ///
    /// `cursor` is a **character index** (matching the editor's selection model),
    /// not a byte offset, so multibyte text such as Thai is handled correctly.
    /// Returns an alphabetical, de-duplicated list; empty when there is no
    /// identifier prefix at the cursor.
    pub fn candidates(&self, buffer: &str, cursor: usize) -> Vec<Completion> {
        let Some((_start, prefix)) = token_at(buffer, cursor) else {
            return Vec::new();
        };

        let mut out: Vec<Completion> = self
            .symbols
            .iter()
            .filter(|symbol| symbol.name.starts_with(&prefix))
            .map(|symbol| Completion {
                name: symbol.name.clone(),
                kind: symbol.kind,
                signature: symbol.signature.clone(),
            })
            .collect();

        out.sort_by(|a, b| {
            a.name
                .cmp(&b.name)
                .then_with(|| kind_rank(a.kind).cmp(&kind_rank(b.kind)))
        });
        out.dedup_by(|a, b| a.name == b.name);
        out
    }
}

/// The identifier prefix ending at `cursor`, as `(start_char, prefix)`.
///
/// Identifiers are ASCII `[A-Za-z0-9_]`, matching formula identifiers. Returns
/// `None` when the character just before the cursor is not an identifier char
/// (so an empty prefix yields no candidates).
pub fn token_at(buffer: &str, cursor: usize) -> Option<(usize, String)> {
    let chars: Vec<char> = buffer.chars().collect();
    let cursor = cursor.min(chars.len());

    let mut start = cursor;
    while start > 0 && is_identifier_char(chars[start - 1]) {
        start -= 1;
    }
    if start == cursor {
        return None;
    }

    let prefix: String = chars[start..cursor].iter().collect();
    Some((start, prefix))
}

fn is_identifier_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn kind_rank(kind: SymbolKind) -> u8 {
    match kind {
        SymbolKind::Function => 0,
        SymbolKind::Variable => 1,
    }
}
