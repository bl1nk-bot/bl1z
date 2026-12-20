//! Converter Traits and Registry
//!
//! Defines the traits for converting between platforms and Universal IR,
//! plus a registry for dynamic platform discovery.

use crate::ir::{Platform, UniversalDocument};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

// NOTE-001: รวม Error ทั้งหมดที่เกิดจากการแปลงข้อมูลไว้ในซองเดียว (Unified Error Envelope)
#[derive(Error, Debug, Serialize, Deserialize)]
pub enum ConvertError {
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
    #[error("Platform error from {platform}: {message}")]
    PlatformError { platform: String, message: String },
}

// NOTE-002: Traits สำหรับ Reader และ Writer แบบ Synchronous บนระดับไบต์ (Byte-level abstraction)
// ช่วยให้ Registry จัดการ Crate ได้อย่างปลอดภัยโดยไม่ต้องใช้ Box<dyn Any>

/// Trait สำหรับการอ่านไฟล์จาก bytes เข้าสู่ Universal IR
pub trait Reader: Send + Sync {
    fn read(&self, input: &[u8]) -> Result<UniversalDocument, ConvertError>;
}

/// Trait สำหรับการเขียน Universal IR ออกเป็น bytes
pub trait Writer: Send + Sync {
    fn write(&self, doc: &UniversalDocument) -> Result<Vec<u8>, ConvertError>;
}

// --- Legacy Traits (Backward Compatibility) ---

/// Legacy Error type for conversion operations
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

impl From<ConverterError> for ConvertError {
    fn from(err: ConverterError) -> Self {
        match err {
            ConverterError::UnsupportedPlatform(s) => ConvertError::UnsupportedPlatform(s),
            ConverterError::MissingField(s) => ConvertError::MissingField(s),
            ConverterError::InvalidData(s) => ConvertError::InvalidData(s),
            ConverterError::ConversionFailed(s) => ConvertError::ConversionFailed(s),
            ConverterError::IoError(s) => ConvertError::IoError(s),
        }
    }
}

/// Trait for converting FROM a platform TO Universal IR
pub trait FromPlatform {
    const PLATFORM: Platform;
    type Input;
    fn from_platform(input: Self::Input) -> Result<UniversalDocument, ConverterError>;
}

/// Trait for converting FROM Universal IR TO a platform
pub trait ToPlatform {
    const PLATFORM: Platform;
    type Output;
    fn from_universal(doc: &UniversalDocument) -> Result<Self::Output, ConverterError>;
}

/// Converter registry for dynamic platform discovery
// NOTE-004: M2 - ปรับปรุง Registry ให้ใช้ Reader/Writer ที่เป็น Uniform Traits
/// กำจัดความจำเป็นในการใช้ Box<dyn Any> และ Downcasting ในการแปลงไฟล์ทั่วไป
#[derive(Default)]
pub struct ConverterRegistry {
    readers: HashMap<Platform, Box<dyn Reader>>,
    writers: HashMap<Platform, Box<dyn Writer>>,
}

impl ConverterRegistry {
    /// สร้าง registry ว่าง
    pub fn new() -> Self {
        Self::default()
    }

    /// ลงทะเบียน reader ของ platform หนึ่ง
    pub fn register_reader(&mut self, platform: Platform, reader: Box<dyn Reader>) {
        self.readers.insert(platform, reader);
    }

    /// ลงทะเบียน writer ของ platform หนึ่ง
    pub fn register_writer(&mut self, platform: Platform, writer: Box<dyn Writer>) {
        self.writers.insert(platform, writer);
    }

    /// คืน reader ของ platform (ไม่มี = `None`)
    pub fn get_reader(&self, platform: Platform) -> Option<&dyn Reader> {
        self.readers.get(&platform).map(|r| r.as_ref())
    }

    /// คืน writer ของ platform (ไม่มี = `None`)
    pub fn get_writer(&self, platform: Platform) -> Option<&dyn Writer> {
        self.writers.get(&platform).map(|w| w.as_ref())
    }

    /// platform ทั้งหมดที่มี reader หรือ writer
    pub fn available_platforms(&self) -> Vec<Platform> {
        let mut platforms: Vec<Platform> = self.readers.keys().cloned().collect();
        platforms.extend(self.writers.keys().cloned());
        platforms.sort_by_key(|p| format!("{:?}", p));
        platforms.dedup();
        platforms
    }
}

pub mod filter;
pub mod github_markdown;
pub mod lark_sheets;
pub mod notion_markdown;
pub mod obsidian_base;

pub use filter::{Filter, FilterPipeline, MarkdownAlertFilter, ThaiSanitizationFilter};
pub use notion_markdown::NotionMarkdownConverter;
pub use obsidian_base::ObsidianBaseAdapter;

// --- Blanket Implementations for M2 ---

// NOTE-006: M2 - Blanket implementation สำหรับ Reader
/// ช่วยให้ Adapter ที่เป็น String-based (เช่น Markdown) ย้ายมาใช้ Reader ได้ทันที
impl<T> Reader for T
where
    T: FromPlatform<Input = String> + Send + Sync,
{
    fn read(&self, input: &[u8]) -> Result<UniversalDocument, ConvertError> {
        let s = std::str::from_utf8(input)
            .map_err(|e| ConvertError::InvalidData(format!("UTF-8 error: {}", e)))?;
        T::from_platform(s.to_string()).map_err(ConvertError::from)
    }
}

// NOTE-007: M2 - Blanket implementation สำหรับ Writer
/// ช่วยให้ Adapter ที่เป็น String-based ย้ายมาใช้ Writer ได้ทันที
impl<T> Writer for T
where
    T: ToPlatform<Output = String> + Send + Sync,
{
    fn write(&self, doc: &UniversalDocument) -> Result<Vec<u8>, ConvertError> {
        let s = T::from_universal(doc).map_err(ConvertError::from)?;
        Ok(s.into_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::{ConverterRegistry, Platform};
    use crate::converter::notion_markdown::NotionMarkdownConverter;

    #[test]
    fn typed_reader_writer_registration_discovers_markdown_without_legacy_dispatch() {
        let mut registry = ConverterRegistry::new();
        registry.register_reader(Platform::Markdown, Box::new(NotionMarkdownConverter));
        registry.register_writer(Platform::Markdown, Box::new(NotionMarkdownConverter));

        assert!(registry.get_reader(Platform::Markdown).is_some());
        assert!(registry.get_writer(Platform::Markdown).is_some());
        assert_eq!(registry.available_platforms(), vec![Platform::Markdown]);
    }
}
