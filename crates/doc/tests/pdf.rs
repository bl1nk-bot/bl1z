//! PDF → IR (inbound import) — TDD: เทสแรกให้ fail ก่อน implement

use doc::converter::PdfAdapter;
use doc::ir::blocks::UniversalBlock;

#[test]
fn pdf_headings_and_paragraph_become_ir() {
    let bytes = include_bytes!("fixtures/sample.pdf");
    let document = PdfAdapter::read_bytes(bytes).expect("parse pdf");

    let headings: Vec<u8> = document
        .blocks
        .iter()
        .filter_map(|block| match block {
            UniversalBlock::Heading { level, .. } => Some(*level),
            _ => None,
        })
        .collect();

    assert_eq!(headings, vec![1, 2, 3], "ทุกระดับ heading 1-6 ต้องรู้จัก");
    assert_eq!(document.blocks.len(), 4, "3 heading + 1 paragraph");
    assert!(document.metadata.title.is_some());
}

#[test]
fn pdf_rejects_non_pdf_bytes() {
    assert!(PdfAdapter::read_bytes(b"this is not a pdf").is_err());
}

#[test]
fn pdf_to_markdown_keeps_text() {
    let markdown =
        PdfAdapter::to_markdown(include_bytes!("fixtures/sample.pdf")).expect("to markdown");
    assert!(markdown.contains("H1"), "missing heading text: {markdown}");
    assert!(
        markdown.contains("Body text"),
        "missing paragraph: {markdown}"
    );
}

#[test]
fn pdf_scanned_returns_ocr_hint() {
    let err = PdfAdapter::read_bytes(include_bytes!("fixtures/scanned.pdf"))
        .expect_err("scanned PDF should fail");
    assert!(
        err.to_string().contains("สแกน/ภาพ-only"),
        "expected scanned classification, got: {err}"
    );
}

#[test]
fn to_markdown_scanned_returns_error() {
    let bytes = include_bytes!("fixtures/scanned.pdf");
    assert!(doc::converter::PdfAdapter::to_markdown(bytes).is_err());
}
