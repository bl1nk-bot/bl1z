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

#[test]
fn pdf_markdown_pdf_roundtrip_keeps_text() {
    let markdown = doc::converter::PdfAdapter::to_markdown(include_bytes!("fixtures/sample.pdf"))
        .expect("pdf -> md");
    let bytes = markdown_to_pdf(&markdown).expect("md -> pdf");
    let doc = lopdf::Document::load_mem(&bytes).expect("load roundtrip pdf");
    let text = doc.extract_text(&[1]).expect("extract roundtrip");
    assert!(text.contains("H1"), "missing H1 after roundtrip: {text}");
    assert!(
        text.contains("Body text"),
        "missing body after roundtrip: {text}"
    );
}

#[test]
fn markdown_to_pdf_wraps_long_word() {
    let word = "w".repeat(200);
    let markdown = format!("T\n\n{word}\n");
    let bytes = markdown_to_pdf(&markdown).expect("pdf");
    let doc = lopdf::Document::load_mem(&bytes).expect("load");
    let text = doc.extract_text(&[1]).expect("extract");
    assert!(text.contains(&word[..25]), "missing word start");
    assert!(text.contains(&word[190..]), "missing word end");
}

#[test]
fn markdown_to_pdf_rejects_non_ascii() {
    assert!(markdown_to_pdf("สวัสดี").is_err());
}
