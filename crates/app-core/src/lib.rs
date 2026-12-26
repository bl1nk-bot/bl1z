//! App/document registry: maps a document kind to the app that owns it,
//! the GenOffice-style split (one app per document family) without
//! committing to a UI toolkit.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppId {
    Docs,
    Sheets,
    Slides,
    Pdf,
    Markdown,
    Html,
    Whiteboard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentKind {
    Docx,
    Xlsx,
    Pptx,
    Pdf,
    Markdown,
    Html,
    Odt,
    Ods,
    Odp,
    Hwp,
    Hwpx,
    Unknown,
}

impl DocumentKind {
    pub fn from_path(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "docx" | "dot" | "doc" => DocumentKind::Docx,
            "xlsx" | "xls" => DocumentKind::Xlsx,
            "pptx" | "ppt" => DocumentKind::Pptx,
            "pdf" => DocumentKind::Pdf,
            "md" | "markdown" => DocumentKind::Markdown,
            "html" | "htm" => DocumentKind::Html,
            "odt" => DocumentKind::Odt,
            "ods" => DocumentKind::Ods,
            "odp" => DocumentKind::Odp,
            "hwp" | "hwpx" => DocumentKind::Hwp,
            _ => DocumentKind::Unknown,
        }
    }

    pub fn app(self) -> Option<AppId> {
        match self {
            DocumentKind::Docx | DocumentKind::Odt | DocumentKind::Hwp | DocumentKind::Hwpx => {
                Some(AppId::Docs)
            }
            DocumentKind::Xlsx | DocumentKind::Ods => Some(AppId::Sheets),
            DocumentKind::Pptx | DocumentKind::Odp => Some(AppId::Slides),
            DocumentKind::Pdf => Some(AppId::Pdf),
            DocumentKind::Markdown => Some(AppId::Markdown),
            DocumentKind::Html => Some(AppId::Html),
            DocumentKind::Unknown => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentRef {
    pub path: PathBuf,
    pub kind: DocumentKind,
}

impl DocumentRef {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let kind = DocumentKind::from_path(&path);
        Self { path, kind }
    }

    pub fn app(&self) -> Option<AppId> {
        self.kind.app()
    }
}

#[derive(Debug, Default)]
pub struct AppRegistry;

impl AppRegistry {
    pub fn resolve(&self, kind: DocumentKind) -> Option<AppId> {
        kind.app()
    }

    pub fn resolve_path(&self, path: &Path) -> Option<(AppId, DocumentRef)> {
        let document = DocumentRef::new(path);
        let app = self.resolve(document.kind)?;
        Some((app, document))
    }

    pub fn apps() -> &'static [AppId] {
        &[
            AppId::Docs,
            AppId::Sheets,
            AppId::Slides,
            AppId::Pdf,
            AppId::Markdown,
            AppId::Html,
            AppId::Whiteboard,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_maps_to_its_app() {
        assert_eq!(DocumentKind::from_path("a.pdf").app(), Some(AppId::Pdf));
        assert_eq!(DocumentKind::from_path("a.md").app(), Some(AppId::Markdown));
        assert_eq!(DocumentKind::from_path("a.docx").app(), Some(AppId::Docs));
    }

    #[test]
    fn unknown_kind_has_no_app() {
        assert_eq!(DocumentKind::Unknown.app(), None);
        assert!(AppRegistry.resolve(DocumentKind::Unknown).is_none());
    }

    #[test]
    fn resolve_path_returns_app_and_document() {
        let registry = AppRegistry;
        let (app, document) = registry
            .resolve_path(Path::new("notes/report.pdf"))
            .unwrap();
        assert_eq!(app, AppId::Pdf);
        assert_eq!(document.kind, DocumentKind::Pdf);
        assert_eq!(document.path, Path::new("notes/report.pdf"));
    }

    #[test]
    fn registry_lists_all_apps() {
        assert_eq!(AppRegistry::apps().len(), 7);
    }
}
