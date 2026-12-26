//! PDF → preview lines (integration: crate `doc` + `mylist-core`)

use mylist_core::preview::preview_pdf;

#[test]
fn pdf_bytes_become_preview_lines() {
    let bytes = include_bytes!("../../doc/tests/fixtures/sample.pdf");
    let lines = preview_pdf(bytes).expect("pdf preview");

    let texts: Vec<String> = lines.iter().map(|line| line.text()).collect();
    assert!(
        texts.iter().any(|t| t.contains("H1")),
        "missing heading H1: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("Body text")),
        "missing paragraph: {texts:?}"
    );
}

#[test]
fn preview_rejects_non_pdf() {
    assert!(preview_pdf(b"not a pdf").is_err());
}
