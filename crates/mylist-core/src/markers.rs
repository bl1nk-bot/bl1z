//! line markers: bookmark (ถาวรต่อไฟล์) และ breakpoint (จุดหยุด/จุดสนใจ)
//!
//! เก็บเฉพาะเลขบรรทัด (0-based) — ไม่ผูก UI; navigation วนรอบ

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MarkerKind {
    /// bookmark ถาวร
    Bookmark,
    /// breakpoint / จุดหยุดชั่วคราว
    Breakpoint,
}

#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Markers {
    bookmarks: BTreeSet<u32>,
    breakpoints: BTreeSet<u32>,
}

impl Markers {
    /// สลับ marker ที่บรรทัด `line`; คืน true ถ้าตอนนี้ถูกตั้ง
    pub fn toggle(&mut self, kind: MarkerKind, line: u32) -> bool {
        let set = self.set_mut(kind);
        if set.remove(&line) {
            false
        } else {
            set.insert(line);
            true
        }
    }

    pub fn is_set(&self, kind: MarkerKind, line: u32) -> bool {
        self.set(kind).contains(&line)
    }

    /// บรรทัดทั้งหมดของ kind นั้น (เรียงขึ้น)
    pub fn lines(&self, kind: MarkerKind) -> Vec<u32> {
        self.set(kind).iter().copied().collect()
    }

    /// บรรทัดถัดไปหลัง `from` (วนกลับไปตัวแรกถ้าเลยสุด)
    pub fn next(&self, kind: MarkerKind, from: u32) -> Option<u32> {
        let set = self.set(kind);
        set.range((Bound::Excluded(from), Bound::Unbounded))
            .next()
            .copied()
            .or_else(|| set.iter().next().copied())
    }

    /// บรรทัดก่อนหน้า `from` (วนไปตัวสุดท้ายถ้าก่อนสุด)
    pub fn prev(&self, kind: MarkerKind, from: u32) -> Option<u32> {
        let set = self.set(kind);
        set.range((Bound::Unbounded, Bound::Excluded(from)))
            .next_back()
            .copied()
            .or_else(|| set.iter().next_back().copied())
    }

    pub fn clear(&mut self, kind: MarkerKind) {
        self.set_mut(kind).clear();
    }

    fn set(&self, kind: MarkerKind) -> &BTreeSet<u32> {
        match kind {
            MarkerKind::Bookmark => &self.bookmarks,
            MarkerKind::Breakpoint => &self.breakpoints,
        }
    }

    fn set_mut(&mut self, kind: MarkerKind) -> &mut BTreeSet<u32> {
        match kind {
            MarkerKind::Bookmark => &mut self.bookmarks,
            MarkerKind::Breakpoint => &mut self.breakpoints,
        }
    }
}

/// markers หลายไฟล์ (key = path) พร้อม serialize เป็น JSON
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct MarkerStore {
    files: BTreeMap<String, Markers>,
}

impl MarkerStore {
    pub fn get(&self, path: &str) -> Option<&Markers> {
        self.files.get(path)
    }

    pub fn set(&mut self, path: impl Into<String>, markers: Markers) {
        self.files.insert(path.into(), markers);
    }

    pub fn remove(&mut self, path: &str) -> Option<Markers> {
        self.files.remove(path)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}
