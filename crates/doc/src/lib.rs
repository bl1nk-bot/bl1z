//! # doc
//!
//! Document model ของ mylist: Universal Document IR + offline converters
//! (Notion-Flavored Markdown, GitHub Markdown, Obsidian Base, Lark Sheets และ
//! ไม่มี DOCX แล้ว: docx-rs ยัง pin `zip` 8.6.0 ที่มีช่องโหว่
//! critical (ตัวแก้อยู่ที่ zip 9) — PDF มีทั้ง inbound (IR/markdown) และ
//! export พื้นฐาน (markdown -> PDF, ASCII) ผ่าน feature `pdf`
//!
//! แยกมาจาก `kept-doc` ของ bl1nk-kept เฉพาะส่วนที่แปลงเอกสารแบบ offline
//! ไม่มี dependency ต่อ Notion API client, `tokio`, `reqwest`, sync engine
//! หรือ Notion block models จึง embed ได้ทุกที่ และไม่ดึง network stack เข้า app
//!
//! ```ignore
//! use doc::converter::export::markdown_to_pdf;
//! let _pdf = markdown_to_pdf("# Title").expect("pdf");
//! ```

pub mod converter;
pub mod ir;

pub use converter::{ConverterError, FromPlatform, ToPlatform};
pub use ir::{
    DocumentMetadata, InlineElement, Platform, StyleRef, StyleSheet, TextStyle, UniversalBlock,
    UniversalDocument,
};
