//! Integration tests exercising `editor` purely through its public API.

use editor::converter::github_markdown::GithubMarkdownConverter;
use editor::converter::notion_markdown::NotionMarkdownConverter;
use editor::{FromPlatform, Platform, ToPlatform, UniversalBlock};

#[test]
fn github_markdown_parses_heading_and_paragraph() {
    let md = "# Title\n\nHello **world**";
    let doc = GithubMarkdownConverter::from_platform(md.to_string()).expect("parse failed");
    assert!(!doc.blocks.is_empty(), "expected at least one block");

    let has_heading = doc
        .blocks
        .iter()
        .any(|b| matches!(b, UniversalBlock::Heading { .. }));
    assert!(has_heading, "expected a heading block");

    let out = GithubMarkdownConverter::from_universal(&doc).expect("render failed");
    assert!(
        out.contains("Title"),
        "rendered output missing title: {out}"
    );
}

#[test]
fn nfm_roundtrip_preserves_callout() {
    let src = "<callout icon=\"💡\" color=\"yellow_bg\">\n\t<p>keep this</p>\n</callout>\n";
    let doc = NotionMarkdownConverter::from_platform(src.to_string()).expect("parse failed");
    let out = NotionMarkdownConverter::from_universal(&doc).expect("render failed");
    assert!(out.contains("<callout"), "callout lost in roundtrip: {out}");
    assert!(out.contains("keep this"), "callout body lost: {out}");
}

#[test]
fn platform_enum_roundtrips_through_registry() {
    let mut registry = editor::ConverterRegistry::new();
    registry.register_reader(Platform::Markdown, Box::new(GithubMarkdownConverter));
    registry.register_writer(Platform::Markdown, Box::new(GithubMarkdownConverter));
    assert_eq!(registry.available_platforms(), vec![Platform::Markdown]);
}
