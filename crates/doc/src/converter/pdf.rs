//! PDF Inbound Document Adapter
//!
//! แปลงข้อความ/โครงสร้างจาก PDF เป็น Universal IR — inbound import เท่านั้น
//! (ไม่มี writer เพราะ PDF ไม่ใช่รูปแบบที่ vault เขียนกลับ)

use crate::converter::{ConverterError, FromPlatform};
use crate::ir::{DocumentMetadata, Platform, UniversalBlock, UniversalDocument, inline::text};

/// PDF Document Adapter
pub struct PdfAdapter;

impl PdfAdapter {
    /// อ่าน PDF จาก bytes แล้วแปลงเป็น UniversalDocument
    ///
    /// heuristic: ข้อความที่ขึ้นต้นด้วย `#` 1-6 ตัวถือเป็น heading ตามระดับ
    /// (PDF ไม่มี semantic heading — heuristic นี้อ่อนและต้องรู้ว่าเป็น heuristic)
    pub fn read_bytes(bytes: &[u8]) -> Result<UniversalDocument, ConverterError> {
        let pdf_doc = lopdf::Document::load_mem(bytes).map_err(|error| {
            ConverterError::InvalidData(format!("Failed to parse PDF: {error}"))
        })?;

        let pages = pdf_doc.get_pages();
        let page_count = pages.len();
        let mut blocks: Vec<UniversalBlock> = Vec::new();

        // page ที่ extract ข้อความไม่ได้ (ไฟล์เสีย/encrypted) ข้ามไป — ไม่ทำให้ทั้งเอกสาร fail
        for (page_num, _) in pages {
            let Ok(page_text) = pdf_doc.extract_text(&[page_num]) else {
                continue;
            };
            for line in page_text.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }

                let hashes = trimmed.chars().take_while(|c| *c == '#').count();
                if (1..=6).contains(&hashes) {
                    let rest = trimmed[hashes..].trim_start();
                    if !rest.is_empty() {
                        blocks.push(UniversalBlock::Heading {
                            level: hashes as u8,
                            content: vec![text(rest)],
                            style: None,
                        });
                        continue;
                    }
                }
                blocks.push(UniversalBlock::Paragraph {
                    content: vec![text(trimmed)],
                    style: None,
                });
            }
        }

        let metadata = DocumentMetadata {
            title: Some(format!("Extracted PDF Document ({page_count} pages)")),
            source_platform: Some(Platform::Pdf),
            ..Default::default()
        };

        Ok(UniversalDocument {
            metadata,
            blocks,
            styles: crate::ir::StyleSheet::default(),
        })
    }
}

impl FromPlatform for PdfAdapter {
    const PLATFORM: Platform = Platform::Pdf;
    type Input = Vec<u8>;

    fn from_platform(input: Self::Input) -> Result<UniversalDocument, ConverterError> {
        Self::read_bytes(&input)
    }
}
