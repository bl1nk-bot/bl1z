//! PDF Inbound Document Adapter
//!
//! inbound เท่านั้น — ไม่มี writer (PDF ไม่ใช่รูปแบบที่ vault เขียนกลับ)

use crate::converter::notion_markdown::NotionMarkdownConverter;
use crate::converter::{ConverterError, FromPlatform, ToPlatform};
use crate::ir::{DocumentMetadata, Platform, UniversalBlock, UniversalDocument, inline::text};

/// PDF Document Adapter
pub struct PdfAdapter;

impl PdfAdapter {
    /// แปลง PDF (bytes) เป็น UniversalDocument
    ///
    /// heuristic: ข้อความที่ขึ้นต้นด้วย `#` 1-6 ตัวถือเป็น heading ตามระดับ
    /// (PDF ไม่มี semantic heading — heuristic นี้อ่อนและต้องรู้ว่าเป็น heuristic)
    /// ถ้า extract ข้อความไม่ได้เลยทั้งเอกสาร คืน error (ไม่เผลอเป็น doc ว่าง)
    pub fn read_bytes(bytes: &[u8]) -> Result<UniversalDocument, ConverterError> {
        let pdf_doc = lopdf::Document::load_mem(bytes).map_err(|error| {
            ConverterError::InvalidData(format!("Failed to parse PDF: {error}"))
        })?;

        let pages = pdf_doc.get_pages();
        let page_count = pages.len();
        let mut blocks: Vec<UniversalBlock> = Vec::new();

        // page ที่ extract ข้อความไม่ได้ (ไฟล์เสีย) ข้ามไป — ไม่ทำให้ทั้งเอกสาร fail
        for (page_num, _) in pages {
            let Ok(page_text) = pdf_doc.extract_text(&[page_num]) else {
                continue;
            };
            for line in page_text.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }

                let hashes = trimmed.bytes().take_while(|b| *b == b'#').count();
                let heading = (1..=6)
                    .contains(&hashes)
                    .then(|| trimmed[hashes..].trim_start())
                    .filter(|rest| !rest.is_empty());

                match heading {
                    Some(rest) => blocks.push(UniversalBlock::Heading {
                        level: hashes as u8,
                        content: vec![text(rest)],
                        style: None,
                    }),
                    None => blocks.push(UniversalBlock::Paragraph {
                        content: vec![text(trimmed)],
                        style: None,
                    }),
                }
            }
        }

        if blocks.is_empty() {
            // ใช้ pdf-inspector แยกว่าเป็นไฟล์สแกน/ภาพ-only หรือไฟล์เสีย เพื่อให้ข้อผิดพลาดชัด
            let hint = match pdf_inspector::classify_pdf_mem(bytes) {
                Ok(info)
                    if matches!(
                        info.pdf_type,
                        pdf_inspector::PdfType::Scanned | pdf_inspector::PdfType::ImageBased
                    ) =>
                {
                    "ไฟล์สแกน/ภาพ-only — ต้อง OCR ก่อน (ตัวนี้อ่านข้อความไม่ได้)"
                }
                Ok(_) => "ไม่พบข้อความที่อ่านได้",
                Err(_) => "ไฟล์ไม่ถูกต้องหรือเสีย",
            };
            return Err(ConverterError::InvalidData(format!(
                "No text extracted from PDF ({page_count} pages) — {hint}"
            )));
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

impl PdfAdapter {
    /// แปลง PDF เป็น markdown ผ่าน IR — ใช้เมื่อ import จาก PDF
    pub fn to_markdown(bytes: &[u8]) -> Result<String, ConverterError> {
        let document = Self::read_bytes(bytes)?;
        NotionMarkdownConverter::from_universal(&document)
    }
}

impl FromPlatform for PdfAdapter {
    const PLATFORM: Platform = Platform::Pdf;
    type Input = Vec<u8>;

    fn from_platform(input: Self::Input) -> Result<UniversalDocument, ConverterError> {
        Self::read_bytes(&input)
    }
}
