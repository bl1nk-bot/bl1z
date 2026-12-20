//! # editor
//!
//! Document model ของ mylist: Universal Document IR + offline converters
//! (Notion-Flavored Markdown, GitHub Markdown, Obsidian Base, Lark Sheets และ
//! DOCX/PDF เบื้องหลัง feature flag)
//!
//! แยกมาจาก `kept-doc` ของ bl1nk-kept เฉพาะส่วนที่แปลงเอกสารแบบ offline
//! ไม่มี dependency ต่อ Notion API client, `tokio`, `reqwest`, sync engine
//! หรือ Notion block models จึง embed ได้ทุกที่ และไม่ดึง network stack เข้า app
//!
//! ```ignore
//! use editor::{FromPlatform, Platform, UniversalDocument};
//! use editor::converter::github_markdown::GithubMarkdownConverter;
//!
//! let doc = GithubMarkdownConverter::from_platform("# hi".to_string()).unwrap();
//! assert_eq!(doc.blocks.len(), 1);
//! ```

pub mod converter;
pub mod ir;

pub use converter::{ConverterError, ConverterRegistry, FromPlatform, ToPlatform};
pub use ir::{
    DocumentMetadata, InlineElement, Platform, StyleRef, StyleSheet, TextStyle, UniversalBlock,
    UniversalDocument,
};
