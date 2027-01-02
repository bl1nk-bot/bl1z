//! ไลบรารีโดเมนที่ใช้ซ้ำได้ของ workspace bl1z
//!
//! crate นี้ไม่มี UI, windowing, renderer หรือ ownership ของ asset โดยตั้งใจ
//! แต่ละโมดูลโดเมนจะถูกเพิ่มทีละเฟสพร้อม contract test

pub mod app_commands;
pub mod atomic_file;
pub mod complete;
pub mod config;
mod document_store;
pub mod history;
pub mod i18n;
pub mod ipc;
pub mod log;
pub mod markers;
mod migration;
pub mod notes;
pub mod overview;
pub mod search;
pub mod state;
pub mod symbols;

pub use complete::{CompletionEngine, Symbol, SymbolKind};
pub mod preview;
pub use document_store::{
    CleanupStatus, Dataset, Document, DocumentStore, DocumentStoreError, Fingerprint, Link,
    PropertyValue, RestoreReceipt, SourceSpec,
};
pub use i18n::{I18n, I18nError};
pub use markers::{MarkerFile, MarkerFileError, MarkerKind, MarkerStore, Markers};
pub use migration::{migrate_legacy, LegacyMigration, MigrationError, MigrationReport};
pub use search::{cosine, hashing_embed, search, SearchHit, VectorIndex};

/// ชื่อ package คงที่ ใช้ใน smoke check ของ workspace
pub const PACKAGE_NAME: &str = "bl1z-core";

#[cfg(test)]
mod tests {
    use super::PACKAGE_NAME;

    #[test]
    fn exposes_core_package_identity() {
        assert_eq!(PACKAGE_NAME, "bl1z-core");
    }
}
