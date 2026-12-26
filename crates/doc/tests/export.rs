//! markdown → PDF (writer) — ต้องเป็น PDF ที่อ่านข้อความกลับมาได้

use doc::converter::export::markdown_to_pdf;

#[test]
fn markdown_to_pdf_contains_text() {
    let bytes = markdown_to_pdf("# H1\n\nBody text\n- item one\n- item two\n").expect("pdf");
    assert!(
        bytes.starts_with(b"%PDF-"),
        "not a pdf: {}",
        String::from_utf8_lossy(&bytes[..16])
    );

    let doc = lopdf::Document::load_mem(&bytes).expect("load pdf");
    let text = doc.extract_text(&[1]).expect("extract");
    assert!(text.contains("H1"), "missing heading: {text}");
    assert!(text.contains("Body text"), "missing paragraph: {text}");
}

#[test]
fn markdown_to_pdf_rejects_empty() {
    assert!(markdown_to_pdf("   \n").is_err());
}
