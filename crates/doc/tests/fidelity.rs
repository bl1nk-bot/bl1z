//! Round-trip fidelity: markdown ต้นฉบับ → IR → markdown ต้องได้ไฟล์เดิม
//!
//! **ผลวัด 2026-12-20: ผ่าน 1/7** — IR ยังใช้เป็นเส้นทาง *เขียนไฟล์* ไม่ได้
//! ของที่หาย/เพี้ยนตอนผ่าน IR: frontmatter ทั้งบล็อก, wikilink ถูก escape,
//! embed, แท็ก p ใน callout ถูก escape, ตารางกลายเป็นย่อหน้า, task list แทรกบรรทัดว่าง
//!
//! จึงต่อแบบ read-only: เปิดไฟล์ → ข้อความเป็น source of truth → IR เป็นแค่ projection
//! (preview / สกัด property / import จาก docx-pdf) ห้ามเขียนกลับเป็นข้อความ
//! จนกว่าเทสที่ #[ignore] ไว้จะเขียว — แก้เสร็จให้ลบ ignore แล้วบังคับใน CI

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
#[ignore = "IR ทิ้ง YAML frontmatter ทั้งบล็อก — ห้ามใช้เป็นเส้นทาง save"]
fn frontmatter_survives() {
    assert_identical(
        "frontmatter",
        "---\ntitle: บันทึก\ncreated: 2026-12-20\ntags:\n  - rust\n  - note\n---\n\nเนื้อหาปกติ\n",
    );
}

#[test]
#[ignore = "wikilink ถูก escape — ห้ามใช้เป็นเส้นทาง save"]
fn wikilink_survives() {
    assert_identical("wikilink", "ลิงก์ไป [[โน้ตอื่น]] และ [[โน้ตอื่น|ชื่อที่แสดง]]\n");
}

#[test]
#[ignore = "embed ถูก escape/แปลงรูปแบบ — ห้ามใช้เป็นเส้นทาง save"]
fn embed_survives() {
    assert_identical("embed", "![[รูป.png]]\n\n![[โน้ตอื่น#หัวข้อ]]\n");
}

#[test]
#[ignore = "แท็ก p ใน callout ถูก escape — ห้ามใช้เป็นเส้นทาง save"]
fn callout_survives() {
    assert_identical(
        "callout",
        "<callout icon=\"💡\" color=\"yellow_bg\">\n\t<p>ข้อความใน callout</p>\n</callout>\n",
    );
}

#[test]
#[ignore = "ตารางกลายเป็นย่อหน้าที่ escape pipe + แทรกบรรทัดว่าง — ห้ามใช้เป็นเส้นทาง save"]
fn table_survives() {
    assert_identical("table", "| a | b |\n| --- | --- |\n| 1 | 2 |\n");
}

#[test]
#[ignore = "task list แทรกบรรทัดว่างระหว่าง item — ห้ามใช้เป็นเส้นทาง save"]
fn task_list_survives() {
    assert_identical("task", "- [ ] ยังไม่ทำ\n- [x] ทำแล้ว\n");
}

#[test]
fn inline_formatting_survives() {
    assert_identical("inline", "**หนา** *เอียง* `โค้ด` ~~ขีดฆ่า~~ ข้อความธรรมดา\n");
}
