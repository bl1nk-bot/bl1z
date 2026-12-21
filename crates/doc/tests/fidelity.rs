//! Round-trip fidelity: markdown ต้นฉบับ → IR → markdown ต้องได้ไฟล์เดิม
//!
//! **สถานะ 2026-12-20: ผ่าน 7/7** — ครอบคลุม frontmatter, wikilink `[[x]]`,
//! embed `![[x]]`, callout, ตาราง GFM, task list, inline formatting
//!
//! เทสชุดนี้คือรั้วกันไฟล์ผู้ใช้พัง: ถ้าใครแก้ converter จนรูปแบบเดิมเพี้ยน
//! เทสจะฟ้องก่อนถึงมือผู้ใช้ (รอบแรกที่วัดได้ 1/7 คือตอนที่ยัง escape
//! `[ ] | < >`, ทิ้ง frontmatter, ไม่รู้จักตาราง GFM และแตก task list ทีละบรรทัด)

use doc::converter::notion_markdown::NotionMarkdownConverter;
use doc::{FromPlatform, ToPlatform};

fn roundtrip(src: &str) -> String {
    let doc = NotionMarkdownConverter::from_platform(src.to_string())
        .unwrap_or_else(|e| panic!("parse failed: {e}\nsource:\n{src}"));
    NotionMarkdownConverter::from_universal(&doc)
        .unwrap_or_else(|e| panic!("render failed: {e}\nsource:\n{src}"))
}

fn assert_identical(name: &str, src: &str) {
    let out = roundtrip(src);
    assert_eq!(
        out, src,
        "\n=== {name} ไม่เหมือนต้นฉบับ ===\n--- ต้นฉบับ ---\n{src}\n--- ผ่าน IR ---\n{out}\n"
    );
}

#[test]
fn frontmatter_survives() {
    assert_identical(
        "frontmatter",
        "---\ntitle: บันทึก\ncreated: 2026-12-20\ntags:\n  - rust\n  - note\n---\n\nเนื้อหาปกติ\n",
    );
}

#[test]
fn wikilink_survives() {
    assert_identical("wikilink", "ลิงก์ไป [[โน้ตอื่น]] และ [[โน้ตอื่น|ชื่อที่แสดง]]\n");
}

#[test]
fn embed_survives() {
    assert_identical("embed", "![[รูป.png]]\n\n![[โน้ตอื่น#หัวข้อ]]\n");
}

#[test]
fn callout_survives() {
    assert_identical(
        "callout",
        "<callout icon=\"💡\" color=\"yellow_bg\">\n\t<p>ข้อความใน callout</p>\n</callout>\n",
    );
}

#[test]
fn table_survives() {
    assert_identical("table", "| a | b |\n| --- | --- |\n| 1 | 2 |\n");
}

#[test]
fn task_list_survives() {
    assert_identical("task", "- [ ] ยังไม่ทำ\n- [x] ทำแล้ว\n");
}

#[test]
fn inline_formatting_survives() {
    assert_identical("inline", "**หนา** *เอียง* `โค้ด` ~~ขีดฆ่า~~ ข้อความธรรมดา\n");
}
