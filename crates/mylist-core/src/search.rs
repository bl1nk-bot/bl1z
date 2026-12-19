//! Query capability: ค้นเอกสารใน `Dataset` (literal + fuzzy) และ vector index
//!
//! ตาม ADR-0001 search เป็น capability ของ Query ไม่ใช่ semantics แยก
//! - literal: substring ตรงตัว ได้คะแนนฐานสูง
//! - fuzzy: `nucleo-matcher` (offline, รองรับ Unicode/ไทย)
//! - vector: index ในหน่วยความจำ + cosine; embedding มาจากผู้เรียก
//!   (`hashing_embed` เป็น baseline ที่ deterministic ไม่ต้องใช้โมเดล)

use crate::{Dataset, Document};
use nucleo_matcher::{Config, Matcher, Utf32Str};

/// ผลลัพธ์หนึ่งรายการ
pub struct SearchHit<'a> {
    pub document: &'a Document,
    pub score: u32,
    pub snippet: String,
}

/// ค้นใน Dataset เรียงคะแนนมาก→น้อย
pub fn search<'a>(dataset: &'a Dataset, query: &str, limit: usize) -> Vec<SearchHit<'a>> {
    let needle = query.trim();
    if needle.is_empty() {
        return Vec::new();
    }

    let lower = needle.to_lowercase();
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut hay_buf = Vec::new();
    let mut needle_buf = Vec::new();
    let mut hits = Vec::new();

    for document in &dataset.documents {
        let path = document.path.to_string_lossy().to_string();
        let title = document
            .frontmatter
            .get("title")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_string();

        let fields = [
            (title.as_str(), 40u32),
            (document.filename.as_str(), 30),
            (path.as_str(), 20),
            (document.body.as_str(), 10),
        ];

        let mut best = 0u32;
        for (text, weight) in fields {
            if text.is_empty() {
                continue;
            }
            let exact = if text.to_lowercase().contains(&lower) {
                1000 * weight
            } else {
                0
            };
            // nucleo ที่ไม่สนตัวพิมพ์ (Config::DEFAULT) ต้องได้ needle ตัวพิมพ์เล็ก
            // ไม่งั้น panic "should have been caught by prefilter" เมื่อคำค้นมีตัวพิมพ์ใหญ่
            let fuzzy = fuzzy_score(&mut matcher, text, &lower, &mut hay_buf, &mut needle_buf)
                .map(|score| u32::from(score).saturating_mul(weight))
                .unwrap_or(0);
            best = best.max(exact.saturating_add(fuzzy));
        }

        if best > 0 {
            hits.push(SearchHit {
                document,
                score: best,
                snippet: snippet(&document.body, &lower),
            });
        }
    }

    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.document.path.cmp(&b.document.path))
    });
    hits.truncate(limit);
    hits
}

fn fuzzy_score(
    matcher: &mut Matcher,
    haystack: &str,
    needle: &str,
    hay_buf: &mut Vec<char>,
    needle_buf: &mut Vec<char>,
) -> Option<u16> {
    let haystack = Utf32Str::new(haystack, hay_buf);
    let needle = Utf32Str::new(needle, needle_buf);
    matcher.fuzzy_match(haystack, needle)
}

fn snippet(body: &str, lower_query: &str) -> String {
    for line in body.lines() {
        if line.to_lowercase().contains(lower_query) {
            return line.trim().chars().take(120).collect();
        }
    }
    body.trim().chars().take(80).collect()
}

/// cosine similarity; คืน 0 เมื่อมิติไม่ตรงหรือ norm เป็น 0
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na.sqrt() * nb.sqrt())
    }
}

/// vector index ในหน่วยความจำ (id → vector)
#[derive(Debug, Default)]
pub struct VectorIndex {
    items: Vec<(String, Vec<f32>)>,
}

impl VectorIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, id: impl Into<String>, vector: Vec<f32>) {
        self.items.push((id.into(), vector));
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// คืน (id, similarity) เรียงมาก→น้อย สูงสุด `k`
    pub fn search(&self, query: &[f32], k: usize) -> Vec<(String, f32)> {
        let mut scored: Vec<(String, f32)> = self
            .items
            .iter()
            .map(|(id, vector)| (id.clone(), cosine(query, vector)))
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        scored.truncate(k);
        scored
    }
}

/// embedding พื้นฐาน: bag-of-words hashing (FNV-1a) + L2 normalize
///
/// deterministic, offline, ไม่ต้องใช้โมเดล — คุณภาพเชิงความหมายจำกัด
/// ผู้ใช้จริงสามารถส่ง vector จากโมเดลภายนอกเข้า [`VectorIndex`] แทนได้
pub fn hashing_embed(text: &str, dim: usize) -> Vec<f32> {
    let mut vector = vec![0.0f32; dim];
    if dim == 0 {
        return vector;
    }
    for token in text.split(|c: char| !c.is_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in token.to_lowercase().bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        vector[(hash as usize) % dim] += 1.0;
    }
    let norm = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for value in &mut vector {
            *value /= norm;
        }
    }
    vector
}
