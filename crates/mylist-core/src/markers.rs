//! line markers: bookmark (ถาวรต่อไฟล์) และ breakpoint (จุดหยุด/จุดสนใจ)
//!
//! เก็บเฉพาะเลขบรรทัด (0-based) — ไม่ผูก UI; navigation วนรอบ

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;
use std::path::PathBuf;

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
    /// ไฟล์ติดดาว (ไฟล์รุ่นเก่าที่ไม่มีช่องนี้ = ไม่ติดดาว)
    #[serde(default)]
    starred: bool,
}

impl Markers {
    /// ติดหรือถอดดาวของไฟล์
    ///
    /// # Arguments
    ///
    /// * `starred` - true = ติดดาว
    ///
    /// # Returns
    ///
    /// ไม่มี
    ///
    /// # Examples
    ///
    /// ```
    /// let mut markers = mylist_core::Markers::default();
    /// markers.set_starred(true);
    /// assert!(markers.is_starred());
    /// ```
    pub fn set_starred(&mut self, starred: bool) {
        self.starred = starred;
    }

    /// ไฟล์นี้ติดดาวไหม
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// true เมื่อติดดาว
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(!mylist_core::Markers::default().is_starred());
    /// ```
    pub fn is_starred(&self) -> bool {
        self.starred
    }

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

    /// รวม marker สองชุด (บรรทัดที่มีในชุดใดชุดหนึ่ง, ติดดาวถ้าชุดใดติดดาว)
    fn union(&self, other: &Markers) -> Markers {
        Markers {
            bookmarks: self.bookmarks.union(&other.bookmarks).copied().collect(),
            breakpoints: self
                .breakpoints
                .union(&other.breakpoints)
                .copied()
                .collect(),
            starred: self.starred || other.starred,
        }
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

    /// path ของไฟล์ที่ติดดาว เรียงตาม path
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// รายการ path
    ///
    /// # Examples
    ///
    /// ```
    /// let store = mylist_core::MarkerStore::default();
    /// assert!(store.starred_paths().is_empty());
    /// ```
    pub fn starred_paths(&self) -> Vec<&str> {
        self.files
            .iter()
            .filter(|(_, markers)| markers.starred)
            .map(|(path, _)| path.as_str())
            .collect()
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

/// ไฟล์ `markers.json` บนดิสก์ พร้อมสถานะว่าอ่านได้หรือไม่
///
/// ไฟล์ที่ไม่มีอยู่ = เริ่มว่างและบันทึกได้; ไฟล์ที่อ่านไม่ได้หรือ JSON เสีย
/// จะเก็บ error ไว้และห้ามบันทึกทับ เพื่อไม่ให้ markers เดิมของผู้ใช้หาย
#[derive(Debug)]
pub struct MarkerFile {
    path: PathBuf,
    store: MarkerStore,
    load_error: Option<String>,
    /// เปิดแล้วไฟล์เสีย: store เริ่มว่าง จึงต้องรวมกับไฟล์เมื่ออ่านได้อีกครั้ง
    /// (ไฟล์ที่เสียทีหลังไม่รวม เพราะ store ในหน่วยความจำเป็นตัวจริงอยู่แล้ว)
    merge_on_recover: bool,
}

/// อ่าน store จากดิสก์: ไม่มีไฟล์ = ว่าง, อ่านไม่ได้หรือ JSON เสีย = ข้อความบอก path และสาเหตุ
fn read_store(path: &std::path::Path) -> Result<MarkerStore, String> {
    match std::fs::read_to_string(path) {
        Ok(json) => MarkerStore::from_json(&json)
            .map_err(|error| format!("{} เสีย: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(MarkerStore::default()),
        Err(error) => Err(format!("อ่าน {} ไม่ได้: {error}", path.display())),
    }
}

/// error ตอนบันทึก `markers.json`
#[derive(Debug)]
pub enum MarkerFileError {
    /// ไฟล์บนดิสก์อ่านไม่ได้ (ตอนเปิดหรือเสียทีหลัง) จึงไม่บันทึกทับ
    Broken {
        path: PathBuf,
        reason: String,
    },
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Json(serde_json::Error),
}

impl std::fmt::Display for MarkerFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Broken { path, reason } => write!(
                f,
                "ไม่บันทึกทับ {} เพราะไฟล์เดิมเสีย ({reason}) — แก้หรือย้ายไฟล์แล้ว การบันทึกครั้งถัดไปจะอ่านไฟล์ใหม่เอง",
                path.display()
            ),
            Self::Io { path, source } => write!(f, "บันทึก {} ไม่ได้: {source}", path.display()),
            Self::Json(source) => write!(f, "แปลง markers เป็น JSON ไม่ได้: {source}"),
        }
    }
}

impl std::error::Error for MarkerFileError {}

impl MarkerFile {
    /// เปิดไฟล์ markers; error ตอนอ่านเก็บไว้ที่ [`MarkerFile::load_error`]
    ///
    /// # Arguments
    ///
    /// * `path` - ตำแหน่ง `markers.json`
    ///
    /// # Returns
    ///
    /// `MarkerFile` เสมอ: ไม่มีไฟล์ = ว่าง, ไฟล์เสีย = ว่างและ `load_error` มีค่า
    ///
    /// # Examples
    ///
    /// ```
    /// let file = mylist_core::MarkerFile::open("/no/such/markers.json");
    /// assert!(file.load_error().is_none());
    /// ```
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let (store, load_error) = match read_store(&path) {
            Ok(store) => (store, None),
            Err(reason) => (MarkerStore::default(), Some(reason)),
        };
        Self {
            path,
            merge_on_recover: load_error.is_some(),
            store,
            load_error,
        }
    }

    /// ข้อความ error ตอนเปิด (None = อ่านได้หรือยังไม่มีไฟล์)
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// ข้อความที่บอก path และสาเหตุ หรือ `None`
    ///
    /// # Examples
    ///
    /// ```
    /// let file = mylist_core::MarkerFile::open("/no/such/markers.json");
    /// assert_eq!(file.load_error(), None);
    /// ```
    pub fn load_error(&self) -> Option<&str> {
        self.load_error.as_deref()
    }

    /// markers ทั้งหมดที่อ่านได้
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// store สำหรับอ่าน
    ///
    /// # Examples
    ///
    /// ```
    /// let file = mylist_core::MarkerFile::open("/no/such/markers.json");
    /// assert!(file.store().get("a.md").is_none());
    /// ```
    pub fn store(&self) -> &MarkerStore {
        &self.store
    }

    /// ตั้ง markers ของไฟล์หนึ่งแล้วบันทึก และคืน markers ของไฟล์นั้นตามที่อยู่ใน store หลังบันทึก
    ///
    /// ตัวแก้ไขถือสำเนา markers ของไฟล์ที่เปิดอยู่: ถ้าการบันทึกรวมกับไฟล์ที่ผู้ใช้เพิ่งแก้
    /// (ดู [`MarkerFile::save`]) ชุดที่คืนมีของเดิมในไฟล์ด้วย ตัวแก้ไขต้องเก็บชุดนี้แทนสำเนาเก่า
    /// ไม่งั้นการบันทึกครั้งถัดไปจะเขียนสำเนาเก่าทับของที่รวมแล้ว
    ///
    /// # Arguments
    ///
    /// * `path` - key ของไฟล์ใน store
    /// * `markers` - markers ที่ตัวแก้ไขถืออยู่
    ///
    /// # Returns
    ///
    /// markers ของไฟล์หลังบันทึก หรือ error เดียวกับ [`MarkerFile::save`]
    ///
    /// # Examples
    ///
    /// ```
    /// use mylist_core::markers::{MarkerFile, MarkerKind, Markers};
    /// let dir = std::env::temp_dir().join(format!("markers-save-doc-{}", std::process::id()));
    /// let mut file = MarkerFile::open(dir.join("markers.json"));
    /// let mut markers = Markers::default();
    /// markers.toggle(MarkerKind::Bookmark, 2);
    /// let saved = file.save_markers("a.md", markers).unwrap();
    /// assert!(saved.is_set(MarkerKind::Bookmark, 2));
    /// # std::fs::remove_dir_all(dir).unwrap();
    /// ```
    pub fn save_markers(
        &mut self,
        path: &str,
        markers: Markers,
    ) -> Result<Markers, MarkerFileError> {
        self.store.set(path, markers);
        self.save()?;
        Ok(self.store.get(path).cloned().unwrap_or_default())
    }

    /// บันทึกลงไฟล์ (สร้างโฟลเดอร์แม่ให้); ไฟล์บนดิสก์ที่เสียจะไม่ถูกเขียนทับ
    ///
    /// อ่านไฟล์บนดิสก์ก่อนทุกครั้ง: เสีย (ตอนเปิดหรือเสียทีหลัง) = ไม่เขียนทับและคืน error;
    /// ตอนเปิดเสียแล้วผู้ใช้แก้หรือย้ายไฟล์ = รวม markers ในไฟล์กับที่เพิ่งตั้ง แล้วบันทึกได้ทันที
    /// โดยไม่ต้องเปิดแอปใหม่
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// `Ok(())` หรือ [`MarkerFileError::Broken`] เมื่อไฟล์เดิมเสีย และ error ของ I/O/JSON
    ///
    /// # Examples
    ///
    /// ```
    /// let dir = std::env::temp_dir().join(format!("markers-doc-{}", std::process::id()));
    /// let mut file = mylist_core::MarkerFile::open(dir.join("markers.json"));
    /// file.save().unwrap();
    /// # std::fs::remove_dir_all(dir).unwrap();
    /// ```
    pub fn save(&mut self) -> Result<(), MarkerFileError> {
        // อ่านไฟล์บนดิสก์ก่อนทุกครั้ง: ไฟล์ที่เสีย (ตอนเปิดหรือเสียทีหลังระหว่างแอปเปิดอยู่)
        // ห้ามถูกเขียนทับ
        let on_disk = match read_store(&self.path) {
            Ok(on_disk) => on_disk,
            Err(reason) => {
                self.load_error = Some(reason.clone());
                return Err(MarkerFileError::Broken {
                    path: self.path.clone(),
                    reason,
                });
            }
        };
        // ไฟล์เสียตอนเปิดแล้วผู้ใช้แก้ให้อ่านได้: store ในหน่วยความจำเริ่มว่าง ผู้ใช้จึงไม่เคยเห็น
        // marker เดิมของไฟล์เดียวกัน รวมสองชุดต่อไฟล์ ไม่ใช่ให้ชุดใหม่ (อาจว่าง) ทับของเดิม
        // (ไฟล์ปกติหรือเสียทีหลังไม่รวม: store ในหน่วยความจำเป็นตัวจริง การเอา marker ออกจึงบันทึกได้)
        // ผลรวมเข้า store หลังเขียนสำเร็จเท่านั้น: เขียนล้ม = ตัวแก้ไขยังไม่เห็น marker จากไฟล์
        // จึงเอาออกไม่ได้ และครั้งหน้ารวมใหม่จากไฟล์
        let merged = self.merge_on_recover.then(|| {
            let mut merged_store = on_disk;
            for (path, markers) in &self.store.files {
                let merged = match merged_store.get(path) {
                    Some(saved) => saved.union(markers),
                    None => markers.clone(),
                };
                merged_store.set(path.clone(), merged);
            }
            merged_store
        });
        let json = merged
            .as_ref()
            .unwrap_or(&self.store)
            .to_json()
            .map_err(MarkerFileError::Json)?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| MarkerFileError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        // atomic: โปรเซสตายกลางการเขียนต้องไม่ทิ้ง markers.json ครึ่งไฟล์
        crate::atomic_file::replace(&self.path, json.as_bytes()).map_err(|source| {
            MarkerFileError::Io {
                path: self.path.clone(),
                source,
            }
        })?;
        // ล้างสถานะกู้คืนหลังเขียนสำเร็จเท่านั้น: เขียนล้ม = ครั้งหน้ายังรวมกับไฟล์ ไม่ทิ้ง marker เดิม
        if let Some(merged) = merged {
            self.store = merged;
        }
        self.load_error = None;
        self.merge_on_recover = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atomic_file::FAIL_WRITES;

    fn unique_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "markers-unit-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create dir");
        dir
    }

    fn saved_bookmarks(path: &std::path::Path) -> Vec<u32> {
        MarkerFile::open(path)
            .store()
            .get("a.md")
            .map(|markers| markers.lines(MarkerKind::Bookmark))
            .unwrap_or_default()
    }

    // ไฟล์เสียตอนเปิด ผู้ใช้แก้ให้อ่านได้ (มี bookmark 3) แต่การเขียนล้มสองครั้ง: การรวมกับไฟล์
    // ต้องยังค้างอยู่ การเขียนที่สำเร็จในที่สุดต้องได้ทั้ง 3 (จากไฟล์) และ 9 (ที่ตัวแก้ไขตั้ง)
    #[test]
    fn recovery_stays_pending_until_a_write_succeeds() {
        let dir = unique_dir("recover-fail");
        let path = dir.join("markers.json");
        std::fs::write(&path, b"{ broken").expect("write broken file");
        let mut file = MarkerFile::open(&path);
        std::fs::write(
            &path,
            r#"{"files":{"a.md":{"bookmarks":[3],"breakpoints":[]}}}"#,
        )
        .expect("user fixes the file");

        let mut open = Markers::default();
        open.toggle(MarkerKind::Bookmark, 9);
        FAIL_WRITES.with(|fail| fail.set(true));
        file.save_markers("a.md", open.clone())
            .expect_err("the write must fail");
        file.save_markers("a.md", open.clone())
            .expect_err("the write still fails");
        assert!(file.load_error().is_some(), "recovery still pending");
        FAIL_WRITES.with(|fail| fail.set(false));
        let shown = file.save_markers("a.md", open).expect("the write succeeds");
        assert_eq!(shown.lines(MarkerKind::Bookmark), vec![3, 9]);
        assert_eq!(saved_bookmarks(&path), vec![3, 9]);
        std::fs::remove_dir_all(dir).expect("clean up");
    }

    // เขียนครั้งแรกหลังกู้คืนล้ม: ตัวแก้ไขที่เปิดเอกสารใหม่ต้องยังไม่เห็น 3 จากไฟล์ (ยังไม่ได้รวม
    // สำเร็จ) เมื่อเขียนสำเร็จแล้วผู้ใช้เอา 3 ออก การเอาออกต้องอยู่ ไม่ถูกดึง 3 กลับจากไฟล์
    #[test]
    fn removal_after_a_failed_recovery_write_is_kept() {
        let dir = unique_dir("recover-removal");
        let path = dir.join("markers.json");
        std::fs::write(&path, b"{ broken").expect("write broken file");
        let mut file = MarkerFile::open(&path);
        std::fs::write(
            &path,
            r#"{"files":{"a.md":{"bookmarks":[3],"breakpoints":[]}}}"#,
        )
        .expect("user fixes the file");

        let mut open = Markers::default();
        open.toggle(MarkerKind::Bookmark, 9);
        FAIL_WRITES.with(|fail| fail.set(true));
        file.save_markers("a.md", open.clone())
            .expect_err("the write must fail");
        FAIL_WRITES.with(|fail| fail.set(false));
        let reopened = file.store().get("a.md").cloned().unwrap_or_default();
        assert_eq!(reopened.lines(MarkerKind::Bookmark), vec![9]);

        let mut shown = file.save_markers("a.md", open).expect("the write succeeds");
        assert_eq!(shown.lines(MarkerKind::Bookmark), vec![3, 9]);
        shown.toggle(MarkerKind::Bookmark, 3);
        file.save_markers("a.md", shown).expect("save the removal");
        assert_eq!(saved_bookmarks(&path), vec![9]);
        std::fs::remove_dir_all(dir).expect("clean up");
    }
}
