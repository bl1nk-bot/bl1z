//! Reusable domain library for the mylist workspace.
//!
//! This crate intentionally has no UI, windowing, renderer, or asset ownership.
//! Domain modules are added phase by phase behind contract tests.

mod document_store;
mod migration;

pub use document_store::{
    Dataset, Document, DocumentStore, DocumentStoreError, Link, PropertyValue, SourceSpec,
};
pub use migration::{migrate_legacy, LegacyMigration, MigrationError, MigrationReport};

/// Stable package identity used by workspace smoke checks.
pub const PACKAGE_NAME: &str = "mylist-core";

#[cfg(test)]
mod tests {
    use super::PACKAGE_NAME;

    #[test]
    fn exposes_core_package_identity() {
        assert_eq!(PACKAGE_NAME, "mylist-core");
    }
}
