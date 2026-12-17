//! ไลบรารีโดเมนที่ใช้ซ้ำได้ของ workspace mylist
//!
//! crate นี้ไม่มี UI, windowing, renderer หรือ ownership ของ asset โดยตั้งใจ
//! แต่ละโมดูลโดเมนจะถูกเพิ่มทีละเฟสพร้อม contract test

pub mod complete;
mod document_store;
pub mod i18n;
pub mod markers;
mod migration;
pub mod plugin_host;
pub mod search;
pub mod symbols;

pub use complete::{CompletionEngine, Symbol, SymbolKind};
pub use document_store::{
    CleanupStatus, Dataset, Document, DocumentStore, DocumentStoreError, Link, PropertyValue,
    RestoreReceipt, SourceSpec,
};
pub use i18n::{I18n, I18nError};
pub use markers::{MarkerKind, MarkerStore, Markers};
pub use migration::{LegacyMigration, MigrationError, MigrationReport, migrate_legacy};
pub use search::{SearchHit, VectorIndex, cosine, hashing_embed, search};

/// ชื่อ package คงที่ ใช้ใน smoke check ของ workspace
pub const PACKAGE_NAME: &str = "mylist-core";

#[cfg(test)]
mod tests {
    use super::PACKAGE_NAME;

    #[test]
    fn exposes_core_package_identity() {
        assert_eq!(PACKAGE_NAME, "mylist-core");
    }
}
