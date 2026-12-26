//! traits แปลงระหว่าง markdown กับ Universal IR
//!
//! มีแค่สองทิศที่ผลิตภัณฑ์ใช้จริง (preview อ่าน markdown → IR และเขียนกลับเพื่อทดสอบ):
//! [`FromPlatform`] และ [`ToPlatform`] — registry/Reader/Writer ที่ไม่มีใครเรียกถูกตัดออก
//! ตามกฎ "ไม่มีโค้ดสูญเปล่า" ของ repo (คืนได้เมื่อมี importer/exporter จริง)

use crate::ir::{Platform, UniversalDocument};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// error ของการแปลง — เก็บ platform/สาเหตุไว้ให้ผู้ใช้เห็น ไม่กลืน
#[derive(Error, Debug, Serialize, Deserialize)]
pub enum ConverterError {
    #[error("Unsupported platform: {0}")]
    UnsupportedPlatform(String),
    #[error("Missing required field: {0}")]
    MissingField(String),
    #[error("Invalid data: {0}")]
    InvalidData(String),
    #[error("Conversion failed: {0}")]
    ConversionFailed(String),
    #[error("IO error: {0}")]
    IoError(String),
}

/// แปลงจาก platform หนึ่งเข้าสู่ Universal IR
pub trait FromPlatform {
    /// platform ต้นทางที่ trait นี้แปลง
    const PLATFORM: Platform;
    /// ชนิดข้อมูลขาเข้า (เช่น `String` ของ markdown)
    type Input;
    /// แปลงขาเข้าเป็น IR
    fn from_platform(input: Self::Input) -> Result<UniversalDocument, ConverterError>;
}

/// แปลงจาก Universal IR กลับเป็น platform หนึ่ง
pub trait ToPlatform {
    /// platform ปลายทางที่ trait นี้เขียน
    const PLATFORM: Platform;
    /// ชนิดข้อมูลขาออก
    type Output;
    /// เขียน IR เป็นปลายทาง
    fn from_universal(doc: &UniversalDocument) -> Result<Self::Output, ConverterError>;
}

pub mod notion_markdown;

pub use notion_markdown::NotionMarkdownConverter;

#[cfg(feature = "pdf")]
mod pdf;

#[cfg(feature = "pdf")]
pub use pdf::PdfAdapter;
pub use pdf::preflight;

#[cfg(feature = "pdf")]
pub mod export;
