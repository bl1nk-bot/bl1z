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

#[test]
fn read_bytes_rejects_length_chain() {
    let mut pdf = String::new();
    for i in 1..=2000 {
        let next = if i < 2000 { i + 1 } else { 0 };
        pdf.push_str(&format!(
            "{i} 0 obj<</Length {next} 0 R>>stream\nx\nendstream\nendobj\n"
        ));
    }
    assert!(doc::converter::PdfAdapter::read_bytes(pdf.as_bytes()).is_err());
}

#[test]
fn preflight_rejects_chain_and_accepts_sample() {
    let mut pdf = String::new();
    for i in 1..=2000 {
        let next = if i < 2000 { i + 1 } else { 0 };
        pdf.push_str(&format!(
            "{i} 0 obj<</Length {next} 0 R>>stream
x
endstream
endobj
"
        ));
    }
    let error = doc::converter::preflight(pdf.as_bytes()).expect_err("chain should be rejected");
    assert!(
        error.to_string().contains("/Length") || error.to_string().contains("chain"),
        "expected chain reason, got: {error}"
    );
    assert!(doc::converter::preflight(include_bytes!("fixtures/sample.pdf")).is_ok());
}

#[test]
fn read_bytes_chain_fixture_survives_subprocess() {
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chain_valid.pdf");
    let output = std::process::Command::new(env!("CARGO"))
        .args([
            "run",
            "--quiet",
            "--example",
            "pdf_chain_check",
            "--features",
            "pdf",
        ])
        .stdin(std::fs::File::open(&fixture).unwrap())
        .output()
        .expect("run example");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "process crashed: {stdout}");
    assert!(
        stdout.contains("ERR"),
        "expected preflight error, got: {stdout}"
    );
    assert!(
        stdout.contains("/Length") || stdout.contains("chain"),
        "expected chain reason, got: {stdout}"
    );
}

#[test]
fn preflight_rejects_generation_and_whitespace_chain() {
    let mut pdf = String::new();
    for i in 1..=200 {
        let next = if i < 200 { i + 1 } else { 0 };
        pdf.push_str(&format!(
            "{i} 0 obj<</Length {next}   1 R>>stream\nx\nendstream\nendobj\n"
        ));
    }
    let error = doc::converter::preflight(pdf.as_bytes())
        .expect_err("generation/whitespace chain should be rejected");
    assert!(
        error.to_string().contains("/Length") || error.to_string().contains("chain"),
        "expected chain reason, got: {error}"
    );
}

#[test]
fn pdf_chain_check_accepts_sample() {
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.pdf");
    let output = std::process::Command::new(env!("CARGO"))
        .args([
            "run",
            "--quiet",
            "--example",
            "pdf_chain_check",
            "--features",
            "pdf",
        ])
        .stdin(std::fs::File::open(&fixture).unwrap())
        .output()
        .expect("run example");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "sample failed: {stdout}");
    assert!(stdout.contains("OK"), "expected OK, got: {stdout}");
    assert!(!stdout.contains("ERR"), "unexpected error: {stdout}");
}
