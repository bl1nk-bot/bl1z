//! contract ของ search capability: literal, fuzzy, vector

use bl1z_core::{Dataset, Document, PropertyValue, VectorIndex, hashing_embed, search};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn doc(path: &str, body: &str, title: Option<&str>) -> Document {
    let mut frontmatter = BTreeMap::new();
    if let Some(title) = title {
        frontmatter.insert(
            "title".to_string(),
            PropertyValue::String(title.to_string()),
        );
    }
    Document {
        path: PathBuf::from(path),
        filename: path.rsplit('/').next().unwrap_or(path).to_string(),
        body: body.to_string(),
        frontmatter,
        links: Vec::new(),
    }
}

fn dataset() -> Dataset {
    Dataset {
        skipped: Vec::new(),
        documents: vec![
            doc(
                "notes/recipe.md",
                "how to cook pasta with tomato",
                Some("Pasta Recipe"),
            ),
            doc("notes/rust.md", "ownership and borrowing in rust", None),
            doc(
                "notes/travel.md",
                "trip to japan in spring",
                Some("Japan Trip"),
            ),
        ],
    }
}

#[test]
fn literal_query_ranks_matching_document_first() {
    let data = dataset();
    let hits = search(&data, "borrowing", 5);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].document.filename.contains("rust"));
    assert!(hits[0].snippet.contains("borrowing"));
}

#[test]
fn fuzzy_query_survives_typo() {
    let data = dataset();
    let hits = search(&data, "recpe", 5);
    assert!(
        hits.iter().any(|h| h.document.filename == "recipe.md"),
        "fuzzy ต้องเจอ recipe.md จากคำที่พิมพ์ผิด"
    );
}

#[test]
fn vector_index_ranks_by_similarity() {
    let mut index = VectorIndex::new();
    index.insert("pasta", hashing_embed("pasta tomato cook", 64));
    index.insert("rust", hashing_embed("rust ownership borrowing", 64));
    index.insert("japan", hashing_embed("japan trip spring", 64));

    let hits = index.search(&hashing_embed("tomato pasta", 64), 1);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].0, "pasta");
}

#[test]
fn empty_query_returns_nothing() {
    let data = dataset();
    assert!(search(&data, "   ", 5).is_empty());
}

// ผู้ใช้พิมพ์ตัวพิมพ์ใหญ่ทีละตัวในช่องค้นหา ("J", "Ja", ... "Japan") ทุกคำค้นต้องไม่ทำให้แอปพัง
// และ "Japan" ต้องเจอบันทึกการเดินทางก่อนไฟล์อื่น
#[test]
fn uppercase_queries_do_not_panic_and_still_match() {
    let data = dataset();
    for end in 1..="Japan".len() {
        let _ = search(&data, &"Japan"[..end], 10);
    }
    let hits = search(&data, "Japan", 10);
    assert_eq!(hits[0].document.filename, "travel.md");
}

// คำค้นที่มีตัวอักษรมีเครื่องหมาย (é) แบบไม่ติดกัน: "cfé" ต้องเจอโน้ตชื่อ café
// (คำค้นต้องผ่านการเตรียมแบบเดียวกับข้อความที่ค้น ไม่ใช่แค่ to_lowercase)
#[test]
fn fuzzy_query_with_accented_letters_matches() {
    let data = Dataset {
        skipped: Vec::new(),
        documents: vec![doc("notes/cafe.md", "", Some("café"))],
    };
    let hits = search(&data, "cfé", 10);
    assert_eq!(hits.len(), 1);
}

// คำค้นไม่มีเครื่องหมาย ("cafe") เจอโน้ตที่ชื่อมีเครื่องหมาย ("café") ในไฟล์ที่ path และชื่อไฟล์
// ไม่มีตัวอักษร c a f e เรียงกัน: เจอได้ทางเดียวคือเทียบตัวอักษรแบบตัดเครื่องหมาย
#[test]
fn query_without_accents_matches_accented_title() {
    let data = Dataset {
        skipped: Vec::new(),
        documents: vec![doc("notes/n1.md", "", Some("café"))],
    };
    assert_eq!(search(&data, "cafe", 10).len(), 1);
}
