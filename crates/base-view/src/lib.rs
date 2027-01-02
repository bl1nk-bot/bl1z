//! Base file (`.base`) — ตาม syntax ของ Obsidian Bases
//!
//! คีย์ทุกตัวยึดสเปก Obsidian: <https://obsidian.md/help/bases/syntax>
//! คีย์นอกสเปกจะถูก reject (ADR-0003) — ไม่มี dialect ของ repo เอง

pub mod asset;
pub mod card;
pub mod dataset;
pub mod edit;
pub mod expr;
pub mod filter;
pub mod formula;
mod functions;
pub mod layout;
mod methods;
pub mod obsidian;
pub mod project;
pub mod property_display;
pub mod property_type;
pub mod query;
pub mod summary;

pub use project::{apply_limit, apply_sort, group_rows, group_table, RowGroup};

pub use dataset::{Format, Row, Table, Vault};
pub use filter::{matches, FilterError};
pub use property_display::{
    display_property_value, display_text, display_value, DisplayContext, DisplayMode, DisplayValue,
};
pub use property_type::{infer_property_type, PropertyType};

pub use obsidian::{BaseFile, GroupBy, PropertyConfig, Sort, View};
