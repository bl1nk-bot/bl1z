//! หาไฟล์จริงของรูปที่อ้างใน property หรือโน้ต (ไม่ผูก GPUI)
//!
//! ลำดับแบบ Obsidian: path สัมพัทธ์จาก vault ก่อน แล้วค่อยหาตามชื่อไฟล์ทั้ง vault
//! (ไฟล์ที่ตื้นสุดชนะ ไม่ดูโฟลเดอร์ซ่อนและ symlink) path ที่ออกนอก vault ทั้งทาง `..`,
//! path เต็ม และ symlink ไม่ถูกใช้ และรูปที่ใหญ่เกิน [`MAX_IMAGE_PIXELS`] ไม่ถูกส่งไปถอดรหัส
//!
//! ทุกครั้งที่อ่านไฟล์ (ตอนหาและตอนถอดรหัส) เปิดไฟล์ก่อนแล้วตรวจจาก path จริงของไฟล์ที่เปิดอยู่ว่าอยู่ใต้ vault
//! จึงสลับไฟล์ระหว่างตรวจกับอ่านไม่ได้ ชนิดรูปดูจากเนื้อไฟล์ไม่ใช่นามสกุล
//! SVG ถูกตรวจและอ่านที่นี่ แต่วาดเป็น pixel ฝั่ง GUI (core crate ไม่มี renderer)

use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

/// เพดานจำนวน pixel ของรูปที่ยอมให้ถอดรหัส (4096x4096 ≈ 64 MB เมื่อเป็น RGBA)
pub const MAX_IMAGE_PIXELS: u64 = 4096 * 4096;

/// ความยาวสูงสุดของไฟล์ SVG ที่ยอมอ่าน (8 MiB) SVG เป็นข้อความที่ต้องอ่านทั้งไฟล์มาตรวจ
/// จึงมีเพดานของตัวเอง ไฟล์ที่ยาวกว่านี้แสดงเหตุผลว่า "SVG ยาวเกินไป"
pub const MAX_SVG_BYTES: u64 = 8 * 1024 * 1024;

/// เหตุที่ใช้รูปไม่ได้ ให้ผู้เรียกแสดงแทนรูป
///
/// # Arguments
///
/// * `NotFound` - ไม่มีไฟล์นี้ใน vault หรือไม่ใช่ไฟล์ธรรมดา
/// * `OutsideVault` - path หรือ symlink ชี้ออกนอก vault
/// * `TooLarge` - ขนาดรูป `width` x `height` เกิน [`MAX_IMAGE_PIXELS`]
/// * `Unreadable` - อ่านหรือเข้าใจเนื้อไฟล์ไม่ได้ พร้อมเหตุผล
/// * `ExternalReference` - SVG อ้างไฟล์หรือ URL ภายนอก
///
/// # Returns
///
/// ข้อความภาษาไทยของแต่ละแบบ (`to_string`) พร้อมแสดงให้ผู้ใช้แทนรูป
///
/// # Examples
///
/// ```
/// use base_view::asset::AssetError;
/// assert_eq!(AssetError::OutsideVault.to_string(), "อยู่นอก vault");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AssetError {
    #[error("ไม่พบไฟล์ใน vault")]
    NotFound,
    #[error("อยู่นอก vault")]
    OutsideVault,
    #[error("รูปใหญ่เกินไป ({width}x{height})")]
    TooLarge { width: u64, height: u64 },
    #[error("อ่านขนาดรูปไม่ได้: {0}")]
    Unreadable(String),
    #[error("SVG อ้างไฟล์ภายนอก")]
    ExternalReference,
}

/// รูปที่หาเจอใน vault: path พร้อมรุ่นของไฟล์ ณ ตอนหา
///
/// ใช้เป็น key ของ cache รูปย่อได้ตรง ๆ: ไฟล์ที่ถูกเขียนทับได้รุ่นใหม่ (ขนาดหรือเวลาแก้ไขเปลี่ยน)
/// เมื่อหาใหม่ จึงไม่แสดงรูปย่อเก่าค้าง
///
/// # Arguments
///
/// * `path` - path ของไฟล์ใน vault (อ่านด้วย [`VaultImage::path`]) สร้างได้จาก [`AssetIndex::resolve_image`] เท่านั้น
///
/// # Returns
///
/// รูปที่ผู้เรียกเปิดใช้ได้โดยไม่ต้องตรวจซ้ำ
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// image::RgbaImage::new(2, 2).save(dir.path().join("a.png")).unwrap();
/// let found: base_view::asset::VaultImage =
///     base_view::asset::AssetIndex::new(dir.path()).resolve_image("a.png").unwrap();
/// assert!(found.path().ends_with("a.png"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VaultImage {
    root: PathBuf,
    path: PathBuf,
    version: FileVersion,
}

/// รูปที่อ่านแล้วพร้อมแสดง
///
/// # Arguments
///
/// * `Raster` - รูป raster ที่ถอดและย่อพอดีกรอบแล้ว ได้จาก [`VaultImage::decode_preview`]
/// * `Svg` - ข้อความ SVG ที่ตรวจแล้ว
///
/// # Returns
///
/// `Raster` พร้อมวาด ส่วน `Svg` ผู้เรียกต้องวาดเป็น pixel ในกรอบที่แสดงเอง (ฝั่ง GUI)
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().unwrap();
/// image::RgbaImage::new(4, 4).save(dir.path().join("a.png")).unwrap();
/// let found = base_view::asset::AssetIndex::new(dir.path()).resolve_image("a.png").unwrap();
/// assert!(matches!(found.decode_preview(2, 2), Ok(base_view::asset::Preview::Raster(_))));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preview {
    /// รูป raster ที่ถอดและย่อพอดีกรอบแล้ว (RGBA)
    Raster(image::RgbaImage),
    /// ข้อความ SVG ที่ตรวจแล้ว: element แรกเป็น svg, ไม่อ้างไฟล์ภายนอก และยาวไม่เกินเพดาน
    /// ผู้วาดต้องไม่อ่าน href ที่เป็น path/URL และต้องวาดในกรอบที่แสดง
    Svg(Vec<u8>),
}

/// รุ่นของไฟล์จาก metadata ของไฟล์ที่เปิดอยู่
///
/// เวลาแก้ไข (mtime) ตั้งย้อนได้ (`cp -p`, `rsync -t`) บน unix จึงใส่ inode และเวลาเปลี่ยนสถานะ
/// (ctime) ที่ระบบตั้งเองทุกครั้งที่เขียนและผู้ใช้ตั้งเองไม่ได้ เขียนทับด้วยขนาดเท่าเดิมก็ได้รุ่นใหม่
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FileVersion {
    len: u64,
    modified: Option<SystemTime>,
    /// (inode, ctime วินาที, ctime นาโนวินาที) บน unix
    changed: Option<(u64, i64, i64)>,
}

/// ตัวหารูปของ vault หนึ่ง เก็บผลไว้ใช้ซ้ำ (สร้างครั้งเดียวต่อการโหลดตาราง/ภาพย่อ)
///
/// สารบัญชื่อไฟล์ทั้ง vault สร้างครั้งเดียวเมื่อมีการหาตามชื่อไฟล์ครั้งแรก
///
/// # Arguments
///
/// * `root` - โฟลเดอร์ vault ที่ส่งให้ [`AssetIndex::new`]
///
/// # Returns
///
/// ตัวหารูปที่ใช้ซ้ำได้ตลอดการโหลดหนึ่งครั้ง หารูปด้วย [`AssetIndex::resolve_image`]
///
/// # Examples
///
/// ```
/// use base_view::asset::{AssetError, AssetIndex};
/// let index = AssetIndex::new(std::env::temp_dir());
/// assert_eq!(index.resolve_image("/etc/passwd"), Err(AssetError::OutsideVault));
/// ```
#[derive(Debug)]
pub struct AssetIndex {
    root: PathBuf,
    names: OnceLock<HashMap<OsString, PathBuf>>,
    /// ผลหารูปตาม href ของแต่ละวิธีหา ([`Lookup`]) แยกกัน: `a.png` หาทั้ง vault ได้ แต่ `/a.png` ไม่ได้
    resolved: Mutex<HashMap<String, Result<VaultImage, AssetError>>>,
    resolved_from_root: Mutex<HashMap<String, Result<VaultImage, AssetError>>>,
    /// รูปของโน้ตที่การ์ดลิงก์ไป ตาม (path ของโน้ตที่หาเจอ, ชื่อ property cover)
    linked: Mutex<HashMap<(PathBuf, String), Option<crate::card::CardImage>>>,
    /// cover กับลิงก์ที่อ่านจากโน้ต ตาม (path จริงของโน้ต, ชื่อ property cover):
    /// โน้ตเดียวที่ถูกลิงก์หลายชื่อ (symlink) ถูกอ่านครั้งเดียวต่อการโหลด
    note_links: Mutex<HashMap<(PathBuf, String), Option<crate::card::NoteLinks>>>,
    /// ผลตรวจเนื้อไฟล์ตาม path จริง: ไฟล์เดียวที่ถูกอ้างหลายชื่อ (symlink) ถูกอ่านครั้งเดียว
    checked: Mutex<HashMap<PathBuf, Result<FileVersion, AssetError>>>,
}

impl AssetIndex {
    /// ตัวหารูปของ vault `root`
    ///
    /// # Arguments
    ///
    /// * `root` - โฟลเดอร์ vault
    ///
    /// # Returns
    ///
    /// `AssetIndex` ที่ยังไม่ได้อ่านดิสก์
    ///
    /// # Examples
    ///
    /// ```
    /// let index = base_view::asset::AssetIndex::new(std::env::temp_dir());
    /// assert!(index.resolve_image("../x.png").is_err());
    /// ```
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            names: OnceLock::new(),
            resolved: Mutex::new(HashMap::new()),
            resolved_from_root: Mutex::new(HashMap::new()),
            linked: Mutex::new(HashMap::new()),
            note_links: Mutex::new(HashMap::new()),
            checked: Mutex::new(HashMap::new()),
        }
    }

    /// หาไฟล์รูปของ `href` ภายใน vault และตรวจขนาดจากหัวไฟล์ (ไม่ถอดรหัสภาพ)
    /// ผลถูกเก็บใน cache: หา `href` เดิมซ้ำไม่แตะดิสก์
    ///
    /// # Arguments
    ///
    /// * `href` - ค่าที่ได้จาก [`crate::DisplayValue::Image`] เช่น `attachments/cover.png` หรือ `cover.png`
    ///
    /// # Returns
    ///
    /// [`VaultImage`] ของไฟล์ หรือ [`AssetError`] ที่บอกว่าทำไมใช้ไม่ได้
    ///
    /// # Examples
    ///
    /// ```
    /// use base_view::asset::{AssetError, AssetIndex};
    /// let index = AssetIndex::new(std::env::temp_dir());
    /// assert_eq!(index.resolve_image("../x.png"), Err(AssetError::OutsideVault));
    /// ```
    pub fn resolve_image(&self, href: &str) -> Result<VaultImage, AssetError> {
        self.resolve_image_from(href, Lookup::Anywhere)
    }

    /// หารูปของค่า `value` ในช่อง ซึ่งแสดงเป็นรูป `source` (จาก [`crate::DisplayValue::Image`])
    ///
    /// ค่าที่เขียนลิงก์ขึ้นต้นด้วย `/` (`[[/cover.png]]`) หาที่ path นั้นจากราก vault อย่างเดียว
    /// เหมือนรูปหน้าการ์ด ส่วนค่าอื่นหาแบบ [`AssetIndex::resolve_image`]
    ///
    /// # Arguments
    ///
    /// * `value` - ค่าเดิมในช่องตามที่เขียน (ใช้ดูว่าเขียนจากราก vault หรือไม่)
    /// * `source` - path ของรูปที่ค่านั้นแสดง (ตัด `/` ข้างหน้าแล้ว)
    ///
    /// # Returns
    ///
    /// [`VaultImage`] ของไฟล์ หรือ [`AssetError`] ที่บอกว่าทำไมใช้ไม่ได้
    ///
    /// # Examples
    ///
    /// ```
    /// use base_view::asset::{AssetError, AssetIndex};
    /// let dir = tempfile::tempdir().unwrap();
    /// std::fs::create_dir(dir.path().join("sub")).unwrap();
    /// image::RgbaImage::new(2, 2).save(dir.path().join("sub/a.png")).unwrap();
    /// let index = AssetIndex::new(dir.path());
    /// assert!(index.resolve_shown_image("[[a.png]]", "a.png").is_ok());
    /// assert_eq!(index.resolve_shown_image("[[/a.png]]", "a.png"), Err(AssetError::NotFound));
    /// ```
    pub fn resolve_shown_image(&self, value: &str, source: &str) -> Result<VaultImage, AssetError> {
        if crate::property_display::is_vault_rooted(value) {
            self.resolve_rooted_image(source.strip_prefix('/').unwrap_or(source))
        } else {
            self.resolve_image(source)
        }
    }

    /// หารูปที่ path `href` จากราก vault อย่างเดียว (ลิงก์ที่เขียนขึ้นต้นด้วย `/`)
    /// ชื่อเปล่าไม่ถอยไปหาไฟล์ชื่อเดียวกันในโฟลเดอร์อื่นแบบ [`AssetIndex::resolve_image`]
    pub(crate) fn resolve_rooted_image(&self, href: &str) -> Result<VaultImage, AssetError> {
        self.resolve_image_from(href, Lookup::FromRoot)
    }

    fn resolve_image_from(&self, href: &str, lookup: Lookup) -> Result<VaultImage, AssetError> {
        if let Some(found) = self.cache(lookup).get(href) {
            return found.clone();
        }
        let result = self.locate(href, lookup).and_then(|path| {
            let version = self.check_file(&path)?;
            Ok(VaultImage {
                root: self.root.clone(),
                path,
                version,
            })
        });
        self.cache(lookup).insert(href.to_owned(), result.clone());
        result
    }

    /// โฟลเดอร์ vault ของตัวหานี้
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// path ที่ส่งให้ [`AssetIndex::new`]
    ///
    /// # Examples
    ///
    /// ```
    /// let index = base_view::asset::AssetIndex::new("/vault");
    /// assert_eq!(index.root(), std::path::Path::new("/vault"));
    /// ```
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// หารูปของทุกช่องที่ตารางแสดง (คอลัมน์ใน `table.columns`) ไว้ล่วงหน้าตอนโหลดตาราง
    /// การวาดแต่ละ frame จึงอ่านผลจาก cache อย่างเดียว ไม่เดินสารบัญ vault หรืออ่านหัวไฟล์
    ///
    /// # Arguments
    ///
    /// * `table` - ตารางที่จะแสดง
    ///
    /// # Returns
    ///
    /// ไม่มี; ผล (รวม error) เก็บใน cache ให้ [`AssetIndex::resolve_image`] อ่านต่อ
    ///
    /// # Examples
    ///
    /// ```
    /// use base_view::asset::AssetIndex;
    /// let table = base_view::Table { columns: vec!["cover".into()], rows: Vec::new() };
    /// AssetIndex::new(std::env::temp_dir()).resolve_table_images(&table);
    /// ```
    pub fn resolve_table_images(&self, table: &crate::Table) {
        for row in &table.rows {
            for column in &table.columns {
                let Some(value) = row.cells.get(column) else {
                    continue;
                };
                let shown =
                    crate::display_property_value(column, value, crate::DisplayContext::preview());
                if let crate::DisplayValue::Image { source } = shown {
                    // ผลถูกเก็บใน cache ทั้งที่สำเร็จและไม่สำเร็จ ช่องนั้นแสดงตามผลตอนวาด
                    let _ = self.resolve_shown_image(value, &source);
                }
            }
        }
    }

    /// เปิดและตรวจเนื้อไฟล์ `path` ครั้งเดียวต่อไฟล์จริง (path หลังตาม symlink) แล้วจำผลไว้
    /// คืนรุ่นของไฟล์ที่ตรวจ (ใช้เป็นส่วนหนึ่งของ key รูปย่อ)
    fn check_file(&self, path: &Path) -> Result<FileVersion, AssetError> {
        let real = fs::canonicalize(path).map_err(|_| AssetError::NotFound)?;
        let lock = || {
            self.checked
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
        };
        if let Some(found) = lock().get(&real) {
            return found.clone();
        }
        // ตรวจโดยไม่ถือ lock: การอ่านและตรวจ SVG ใช้เวลา การหารูปอื่นจาก thread อื่นไม่ต้องรอ
        let result = open_inside(&self.root, path).and_then(|file| {
            let version = file_version(&file)?;
            check_image(&mut BufReader::new(file))?;
            Ok(version)
        });
        lock().insert(real, result.clone());
        result
    }

    fn cache(
        &self,
        lookup: Lookup,
    ) -> std::sync::MutexGuard<'_, HashMap<String, Result<VaultImage, AssetError>>> {
        let cache = match lookup {
            Lookup::Anywhere => &self.resolved,
            Lookup::FromRoot => &self.resolved_from_root,
        };
        // cache เสียหายได้แค่เมื่อ thread อื่น panic ระหว่างเขียน; ใช้ค่าที่มีต่อได้
        cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// รูปของโน้ต `note` (property cover ชื่อ `key`) จากผลที่เก็บไว้
    ///
    /// ถ้ายังไม่เคยหาทาง path นี้: เอา cover กับลิงก์ของโน้ตจากที่จำไว้ตาม path จริง
    /// (อ่านด้วย `read` เมื่อยังไม่เคยอ่าน) แล้วสร้างรูปด้วย `build` จาก path ที่หาเจอนี้เอง
    /// ชื่อโน้ตใต้รูปและโฟลเดอร์ที่ใช้หาลิงก์สัมพัทธ์จึงเป็นของชื่อที่การ์ดลิงก์ ไม่ใช่ของชื่อแรกที่ถูกหาก่อน
    /// ผล (รวมผลที่ไม่มีรูป) ถูกเก็บให้แถวอื่นที่ลิงก์ชื่อเดียวกันใช้ต่อ
    pub(crate) fn linked_image(
        &self,
        note: &Path,
        key: &str,
        read: impl FnOnce() -> Option<crate::card::NoteLinks>,
        build: impl FnOnce(&crate::card::NoteLinks) -> Option<crate::card::CardImage>,
    ) -> Option<crate::card::CardImage> {
        let linked = || {
            self.linked
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        };
        let note_links = || {
            self.note_links
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        };
        // ทาง path ที่หาเจอ: โน้ตที่ถูกลบหลังอ่านแล้วยังได้ผลเดิม
        let by_path = (note.to_path_buf(), key.to_owned());
        if let Some(found) = linked().get(&by_path) {
            return found.clone();
        }
        let by_real = fs::canonicalize(note)
            .ok()
            .map(|real| (real, key.to_owned()));
        let known = by_real
            .as_ref()
            .and_then(|real| note_links().get(real).cloned());
        // อ่านและหารูปโดยไม่ถือ lock: การหาเรียก resolve_image ที่ใช้ lock อีกตัว
        let links = known.unwrap_or_else(|| {
            let links = read();
            if let Some(real) = by_real {
                note_links().insert(real, links.clone());
            }
            links
        });
        let found = links.as_ref().and_then(build);
        linked().insert(by_path, found.clone());
        found
    }

    /// path ของ `href` ใน vault: path สัมพัทธ์จากราก vault ก่อน แล้วค่อยหาตามชื่อไฟล์
    ///
    /// ยังไม่ได้เปิดไฟล์และยังไม่รู้ว่าไฟล์จริงอยู่ใน vault (symlink อาจชี้ออกนอก)
    /// ผู้เรียกต้องเปิดผ่าน [`open_inside`] ก่อนอ่านทุกครั้ง
    pub(crate) fn locate(&self, href: &str, lookup: Lookup) -> Result<PathBuf, AssetError> {
        let relative = Path::new(href);
        if relative.is_absolute()
            || relative
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(AssetError::OutsideVault);
        }
        let direct = self.root.join(relative);
        // symlink ที่ชี้ออกนอก vault ก็ "มีอยู่": ใช้ path นี้แล้วให้ open_inside ปฏิเสธ ไม่ไปหาตามชื่อต่อ
        if direct.exists() {
            return Ok(direct);
        }
        // ชื่อไฟล์อย่างเดียว (wikilink `[[cover.png]]`) หาจากสารบัญทั้ง vault
        if lookup == Lookup::FromRoot || relative.components().count() != 1 {
            return Err(AssetError::NotFound);
        }
        self.names
            .get_or_init(|| index_names(&self.root))
            .get(relative.as_os_str())
            .cloned()
            .ok_or(AssetError::NotFound)
    }
}

impl VaultImage {
    /// path ของไฟล์รูปใน vault
    ///
    /// # Returns
    ///
    /// path ที่หาเจอ (ใต้โฟลเดอร์ vault)
    ///
    /// # Examples
    ///
    /// ```
    /// let dir = tempfile::tempdir().unwrap();
    /// image::RgbaImage::new(2, 2).save(dir.path().join("a.png")).unwrap();
    /// let found = base_view::asset::AssetIndex::new(dir.path()).resolve_image("a.png").unwrap();
    /// assert_eq!(found.path(), dir.path().join("a.png"));
    /// ```
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// อ่านรูปเพื่อแสดงในกรอบ `max_width` x `max_height` ของช่องตารางหรือการ์ด
    ///
    /// เปิดไฟล์ใหม่และตรวจว่าไฟล์ที่เปิดอยู่จริงยังอยู่ใต้ vault (ไฟล์อาจถูกสลับหลังหา)
    /// ชนิดรูปดูจากเนื้อไฟล์ รูป raster ตรวจขนาดเทียบ [`MAX_IMAGE_PIXELS`] ก่อนถอดรหัส
    /// แล้วถอดแค่เฟรมแรก (GIF เคลื่อนไหวเหลือภาพเดียว) ย่อตามสัดส่วนเดิมโดยไม่ขยายรูปที่เล็กกว่ากรอบ
    /// SVG คืนเป็นข้อความที่ตรวจแล้ว ให้ฝั่ง GUI วาดในกรอบเดียวกัน (core crate ไม่วาด)
    ///
    /// # Arguments
    ///
    /// * `max_width` - ความกว้างสูงสุดเป็น pixel จริงของจอ
    /// * `max_height` - ความสูงสูงสุดเป็น pixel จริงของจอ
    ///
    /// # Returns
    ///
    /// [`Preview`] ของรูป, [`AssetError::OutsideVault`] เมื่อไฟล์ที่เปิดอยู่นอก vault,
    /// [`AssetError::TooLarge`] เมื่อรูปใหญ่เกินเพดาน หรือ [`AssetError::Unreadable`] เมื่อเปิดหรือถอดรหัสไม่ได้
    ///
    /// # Examples
    ///
    /// ```
    /// let dir = tempfile::tempdir().unwrap();
    /// image::RgbaImage::new(40, 20).save(dir.path().join("a.png")).unwrap();
    /// let found = base_view::asset::AssetIndex::new(dir.path()).resolve_image("a.png").unwrap();
    /// let base_view::asset::Preview::Raster(preview) = found.decode_preview(100, 10).unwrap() else {
    ///     panic!("PNG ต้องได้รูป raster");
    /// };
    /// assert_eq!(preview.dimensions(), (20, 10));
    /// ```
    pub fn decode_preview(&self, max_width: u32, max_height: u32) -> Result<Preview, AssetError> {
        let (box_width, box_height) = (max_width.max(1), max_height.max(1));
        let mut reader = BufReader::new(open_inside(&self.root, &self.path)?);
        match check_image(&mut reader)? {
            ImageContent::Svg(text) => Ok(Preview::Svg(text)),
            ImageContent::Raster(format) => {
                reader.rewind().map_err(|error| unreadable(&error))?;
                decode_raster(reader, format, box_width, box_height).map(Preview::Raster)
            }
        }
    }
}

impl VaultImage {
    /// ขนาดจริงของรูป raster ที่ pixel (อ่านเฉพาะ header ไม่ถอดรหัส) SVG คืน `None` เพราะวาดได้ทุกขนาด
    ///
    /// # Arguments
    ///
    /// * `self` - รูปใน vault ที่อ่านขนาดแล้ว
    ///
    /// # Returns
    ///
    /// `Some((กว้าง, สูง))` ของรูป raster หรือ `None` สำหรับ SVG
    ///
    /// # Examples
    ///
    /// ```
    /// let dir = tempfile::tempdir().unwrap();
    /// image::RgbaImage::new(4, 2).save(dir.path().join("a.png")).unwrap();
    /// let image = base_view::asset::AssetIndex::new(dir.path()).resolve_image("a.png").unwrap();
    /// assert_eq!(image.raster_dimensions().unwrap(), Some((4, 2)));
    /// ```
    pub fn raster_dimensions(&self) -> Result<Option<(u32, u32)>, AssetError> {
        let mut reader = BufReader::new(open_inside(&self.root, &self.path)?);
        match check_image(&mut reader)? {
            ImageContent::Svg(_) => Ok(None),
            ImageContent::Raster(format) => {
                use image::metadata::Orientation;
                use image::ImageDecoder;
                reader.rewind().map_err(|error| unreadable(&error))?;
                let mut decoder = image::ImageReader::with_format(reader, format)
                    .into_decoder()
                    .map_err(|error| unreadable(&error))?;
                let (width, height) = decoder.dimensions();
                check_pixels(u64::from(width), u64::from(height))?;
                // decode_raster หมุนตาม EXIF ก่อนย่อ จึงสลับด้านให้ตรงกับที่จะได้จริง
                let orientation = decoder.orientation().map_err(|error| unreadable(&error))?;
                let quarter_turn = matches!(
                    orientation,
                    Orientation::Rotate90
                        | Orientation::Rotate270
                        | Orientation::Rotate90FlipH
                        | Orientation::Rotate270FlipH
                );
                Ok(Some(if quarter_turn {
                    (height, width)
                } else {
                    (width, height)
                }))
            }
        }
    }
}

/// สลับช่องสีแดงกับน้ำเงินของทุก pixel (RGBA ↔ BGRA) สำหรับตัววาดที่รับ pixel แบบ BGRA
///
/// # Arguments
///
/// * `image` - รูปที่จะสลับช่องสีในที่
///
/// # Returns
///
/// ไม่มี; `image` ถูกแก้ในที่
///
/// # Examples
///
/// ```
/// let mut red = image::RgbaImage::from_pixel(1, 1, image::Rgba([255, 0, 0, 255]));
/// base_view::asset::swap_red_blue(&mut red);
/// assert_eq!(red.get_pixel(0, 0).0, [0, 0, 255, 255]);
/// ```
pub fn swap_red_blue(image: &mut image::RgbaImage) {
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
}

fn unreadable(error: &dyn std::fmt::Display) -> AssetError {
    AssetError::Unreadable(error.to_string())
}

/// เปิดไฟล์ที่ `path` แล้วตรวจว่าไฟล์ที่เปิดอยู่จริง (ตาม symlink แล้ว) เป็นไฟล์ธรรมดาใต้ `root`
///
/// ไฟล์ที่ไม่ใช่ไฟล์ธรรมดา (FIFO, device, โฟลเดอร์) ไม่ถูกเปิดเลย และการเปิดเป็นแบบ non-blocking
/// ไฟล์ที่ถูกสลับเป็น FIFO หลังตรวจจึงไม่ทำให้ค้าง ชนิดไฟล์สุดท้ายดูจาก handle ที่เปิดแล้ว
/// ผู้เรียกอ่านจาก handle ที่คืนไปเท่านั้น
pub(crate) fn open_inside(root: &Path, path: &Path) -> Result<File, AssetError> {
    if !fs::metadata(path).is_ok_and(|metadata| metadata.is_file()) {
        return Err(AssetError::NotFound);
    }
    let file = open_confined(root, path)?;
    if !file.metadata().map_err(|e| unreadable(&e))?.is_file() {
        return Err(AssetError::NotFound);
    }
    Ok(file)
}

/// เปิด `path` ให้ได้ handle ของไฟล์ใต้ `root` เท่านั้น (unix ทุกระบบ)
///
/// หา path จริงก่อน แล้วเปิดทีละชั้นจากโฟลเดอร์ vault ด้วย `O_NOFOLLOW` (`openat`):
/// ทุกชั้นที่เปิดเป็นโฟลเดอร์หรือไฟล์จริงใต้ vault ถ้าระหว่างนั้นมีชั้นไหนถูกสลับเป็น symlink
/// การเปิดล้มทันที handle ที่ได้จึงอยู่ใต้ vault เสมอ ไม่ต้องถามระบบทีหลังว่าไฟล์อยู่ที่ไหน
#[cfg(unix)]
fn open_confined(root: &Path, path: &Path) -> Result<File, AssetError> {
    use rustix::fs::{openat, Mode, OFlags};
    let root = fs::canonicalize(root).map_err(|_| AssetError::NotFound)?;
    let real = fs::canonicalize(path).map_err(|_| AssetError::NotFound)?;
    let inside = real
        .strip_prefix(&root)
        .map_err(|_| AssetError::OutsideVault)?;
    let base = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW;
    let mut opened = rustix::fs::open(
        &root,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::DIRECTORY,
        Mode::empty(),
    )
    .map_err(|_| AssetError::NotFound)?;
    let mut names = inside.components().peekable();
    while let Some(name) = names.next() {
        let kind = if names.peek().is_some() {
            OFlags::DIRECTORY
        } else {
            OFlags::NONBLOCK
        };
        opened = openat(&opened, name.as_os_str(), base | kind, Mode::empty())
            .map_err(|_| AssetError::NotFound)?;
    }
    if inside.as_os_str().is_empty() {
        // `path` คือโฟลเดอร์ vault เอง ไม่ใช่ไฟล์
        return Err(AssetError::NotFound);
    }
    Ok(File::from(opened))
}

/// เปิด `path` แล้วเทียบ path จริงที่ระบบรายงานของ handle กับ `root` (Windows)
#[cfg(windows)]
fn open_confined(root: &Path, path: &Path) -> Result<File, AssetError> {
    let file = File::open(path).map_err(|_| AssetError::NotFound)?;
    let root = vault_root(root)?;
    let real = filepath::FilePath::path(&file).map_err(|error| unreadable(&error))?;
    if !real.starts_with(&root) {
        return Err(AssetError::OutsideVault);
    }
    Ok(file)
}

fn file_version(file: &File) -> Result<FileVersion, AssetError> {
    let metadata = file.metadata().map_err(|error| unreadable(&error))?;
    #[cfg(unix)]
    let changed = {
        use std::os::unix::fs::MetadataExt;
        Some((metadata.ino(), metadata.ctime(), metadata.ctime_nsec()))
    };
    #[cfg(not(unix))]
    let changed = None;
    Ok(FileVersion {
        len: metadata.len(),
        modified: metadata.modified().ok(),
        changed,
    })
}

/// ระบบที่ไม่ใช่ unix หรือ Windows: ไม่มีวิธีตรวจว่าไฟล์ที่เปิดอยู่ใต้ vault จึงไม่เปิดรูปเลย
#[cfg(not(any(unix, windows)))]
fn open_confined(_root: &Path, _path: &Path) -> Result<File, AssetError> {
    Err(AssetError::Unreadable(
        "ระบบนี้ตรวจไม่ได้ว่าไฟล์อยู่ใน vault".into(),
    ))
}

/// path จริงของ vault ในรูปเดียวกับที่ระบบรายงาน path ของไฟล์ที่เปิดอยู่ (Windows)
///
/// `canonicalize` คืน path แบบ `\\?\` แต่ path ของ handle ไม่มีส่วนนั้น จึงตัดออกให้ตรงกัน
/// ตัดที่ส่วนหัวของ path โดยไม่แปลงชื่อเป็นข้อความ ชื่อที่ไม่ใช่ Unicode สมบูรณ์จึงคงเดิม
#[cfg(windows)]
fn vault_root(root: &Path) -> Result<PathBuf, AssetError> {
    use std::path::{Component, Prefix};
    let root = fs::canonicalize(root).map_err(|_| AssetError::NotFound)?;
    let mut parts = root.components();
    let mut plain = match parts.next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::VerbatimDisk(letter) => PathBuf::from(format!("{}:", char::from(letter))),
            Prefix::VerbatimUNC(server, share) => {
                let mut text = OsString::from(r"\\");
                text.push(server);
                text.push(r"\");
                text.push(share);
                PathBuf::from(text)
            }
            _ => return Ok(root),
        },
        _ => return Ok(root),
    };
    for part in parts {
        plain.push(part.as_os_str());
    }
    Ok(plain)
}

/// ชื่อไฟล์ → path ที่ตื้นสุด (เดินทีละชั้น เรียงชื่อในชั้นเพื่อผลคงที่)
/// ข้ามโฟลเดอร์/ไฟล์ที่ขึ้นต้นด้วย `.` และ symlink ทั้งหมด กันวนซ้ำและกันหลุดนอก vault
fn index_names(root: &Path) -> HashMap<OsString, PathBuf> {
    let mut names = HashMap::new();
    let mut queue = VecDeque::from([root.to_path_buf()]);
    while let Some(dir) = queue.pop_front() {
        let Ok(read) = fs::read_dir(&dir) else {
            continue;
        };
        let mut entries: Vec<(PathBuf, fs::FileType)> = read
            .filter_map(Result::ok)
            .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
            .filter_map(|entry| Some((entry.path(), entry.file_type().ok()?)))
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (path, kind) in entries {
            if kind.is_dir() {
                queue.push_back(path);
            } else if kind.is_file() {
                if let Some(name) = path.file_name() {
                    names.entry(name.to_owned()).or_insert(path);
                }
            }
        }
    }
    names
}

/// ชนิดรูป raster ที่ถอดรหัสได้ (ตรงกับ feature ของ `image` ใน Cargo.toml ของ crate นี้)
const SUPPORTED_RASTER: [image::ImageFormat; 5] = [
    image::ImageFormat::Png,
    image::ImageFormat::Jpeg,
    image::ImageFormat::Gif,
    image::ImageFormat::WebP,
    image::ImageFormat::Bmp,
];

/// ชนิดรูปที่ดูจากเนื้อไฟล์
enum ImageContent {
    /// ข้อความ SVG ทั้งไฟล์
    Svg(Vec<u8>),
    /// รูป raster ที่ตัวถอดรหัสรู้จัก (ขนาดผ่านเพดานแล้ว)
    Raster(image::ImageFormat),
}

/// ดูชนิดรูปจากเนื้อไฟล์แล้วตรวจตามชนิด: raster อ่านขนาดจากหัวไฟล์ไม่ให้เกิน [`MAX_IMAGE_PIXELS`]
/// SVG ต้องไม่อ้างไฟล์ภายนอก และยาวไม่เกิน [`MAX_SVG_BYTES`] (กันอ่านไฟล์มหึมาเข้าหน่วยความจำ)
fn check_image(reader: &mut BufReader<File>) -> Result<ImageContent, AssetError> {
    let head = reader.fill_buf().map_err(|error| unreadable(&error))?;
    if let Ok(format) = image::guess_format(head) {
        // ตัดสินชนิดที่รองรับเองตามตัวถอดรหัสที่ crate นี้เปิดไว้ ไม่ขึ้นกับว่าโปรแกรมที่ใช้
        // base-view เปิดตัวถอดรหัสชนิดอื่นของ image ไว้หรือไม่ (feature ของ cargo รวมกันทั้งโปรแกรม)
        if !SUPPORTED_RASTER.contains(&format) {
            return Err(AssetError::Unreadable("ไม่ใช่รูปที่รองรับ".into()));
        }
        let size = imagesize::reader_size(&mut *reader).map_err(|error| unreadable(&error))?;
        check_pixels(size.width as u64, size.height as u64)?;
        return Ok(ImageContent::Raster(format));
    }
    let limit = MAX_SVG_BYTES;
    let mut text = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut text)
        .map_err(|error| unreadable(&error))?;
    if text.len() as u64 > limit {
        return Err(AssetError::Unreadable("SVG ยาวเกินไป".into()));
    }
    let text =
        String::from_utf8(text).map_err(|_| AssetError::Unreadable("ไม่ใช่รูปที่รองรับ".into()))?;
    check_svg(&text)?;
    Ok(ImageContent::Svg(text.into_bytes()))
}

/// ตรวจว่ารูปขนาด `width` x `height` ไม่เกิน [`MAX_IMAGE_PIXELS`]
///
/// # Arguments
///
/// * `width` - ความกว้างเป็น pixel
/// * `height` - ความสูงเป็น pixel
///
/// # Returns
///
/// `Ok(())` หรือ [`AssetError::TooLarge`] เมื่อเกินเพดาน
///
/// # Examples
///
/// ```
/// use base_view::asset::{check_pixels, AssetError};
/// assert!(check_pixels(100, 100).is_ok());
/// assert_eq!(check_pixels(5000, 5000), Err(AssetError::TooLarge { width: 5000, height: 5000 }));
/// ```
pub fn check_pixels(width: u64, height: u64) -> Result<(), AssetError> {
    if width.saturating_mul(height) > MAX_IMAGE_PIXELS {
        return Err(AssetError::TooLarge { width, height });
    }
    Ok(())
}

/// ตัวกรอง SVG ที่เวลาวาดโตตามค่าที่ไฟล์ตั้งเอง (รัศมีคูณการขยาย, ขนาด kernel, จำนวน octave)
/// รูปเดียววาดได้นานเป็นนาทีและกันช่องถอดรูปไว้ จึงไม่รับ SVG ที่ใช้ตัวกรองเหล่านี้
const SLOW_SVG_FILTERS: [&str; 3] = ["feMorphology", "feConvolveMatrix", "feTurbulence"];

/// ตรวจ SVG ที่ฝังอยู่ใน SVG อื่น (`data:image/svg+xml`) ด้วยกฎเดียวกับไฟล์ SVG
///
/// ตัวสแกนไฟล์ชั้นนอกอ่านข้อมูล base64 ข้างในไม่ออก ตัววาดจึงต้องเรียกตัวนี้กับ SVG ชั้นในก่อนวาด
///
/// # Arguments
///
/// * `bytes` - เนื้อ SVG ชั้นในหลังถอด `data:` แล้ว
///
/// # Returns
///
/// `Ok(())` หรือ [`AssetError::Unreadable`] / [`AssetError::ExternalReference`] ตามกฎเดียวกับไฟล์ SVG
///
/// # Examples
///
/// ```
/// use base_view::asset::check_embedded_svg;
/// assert!(check_embedded_svg(br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#).is_ok());
/// assert!(check_embedded_svg(br#"<svg xmlns="http://www.w3.org/2000/svg"><filter><feMorphology/></filter></svg>"#).is_err());
/// ```
pub fn check_embedded_svg(bytes: &[u8]) -> Result<(), AssetError> {
    if bytes.len() as u64 > MAX_SVG_BYTES {
        return Err(AssetError::Unreadable("SVG ยาวเกินไป".into()));
    }
    let text =
        std::str::from_utf8(bytes).map_err(|_| AssetError::Unreadable("ไม่ใช่รูปที่รองรับ".into()))?;
    check_svg(text)
}

/// ตรวจข้อความ SVG ด้วยตัวอ่าน XML: element รากต้องเป็น `svg` ต้องไม่อ้างไฟล์อื่น
/// และต้องไม่ใช้ตัวกรองใน [`SLOW_SVG_FILTERS`]
///
/// อ่านเป็น XML จริง ข้อความที่แค่พูดถึงแท็ก svg จึงไม่นับเป็นรูป แท็กในคอมเมนต์/CDATA ไม่นับ
/// ค่า attribute ที่มี `>` หรือเขียนด้วย entity อ่านได้ถูกต้อง
///
/// SVG ที่อ้างไฟล์อื่นแสดงไม่ครบ (ตัววาดไม่อ่านไฟล์อื่น) จึงบอกผู้ใช้แทนรูปที่ขาดไปเงียบ ๆ
/// ดูเฉพาะแท็กที่ตัววาดโหลดรูปจาก href คือ `<image>` และ `<feImage>`; ลิงก์ `<a href>` และ `<use>`
/// ไม่โหลดไฟล์จึงไม่นับ ในแท็กเหล่านั้นยอมแค่ `#id`, `data:` และ href ว่าง (ไม่โหลดอะไร)
fn check_svg(text: &str) -> Result<(), AssetError> {
    let options = roxmltree::ParsingOptions {
        // SVG จริงมี DOCTYPE/entity ได้; ตัวอ่านกัน entity ซ้อนกันไม่รู้จบ (billion laughs) เอง
        allow_dtd: true,
        ..roxmltree::ParsingOptions::default()
    };
    let not_svg = || AssetError::Unreadable("ไม่ใช่รูปที่รองรับ".into());
    let document = roxmltree::Document::parse_with_options(text, options).map_err(|_| not_svg())?;
    if document.root_element().tag_name().name() != "svg" {
        return Err(not_svg());
    }
    let external = document.descendants().any(|node| {
        matches!(node.tag_name().name(), "image" | "feImage")
            && node.attributes().any(|attribute| {
                let value = attribute.value().trim();
                attribute.name() == "href"
                    && !(value.is_empty() || value.starts_with('#') || value.starts_with("data:"))
            })
    });
    if external {
        return Err(AssetError::ExternalReference);
    }
    if let Some(slow) = document
        .descendants()
        .find(|node| SLOW_SVG_FILTERS.contains(&node.tag_name().name()))
    {
        return Err(AssetError::Unreadable(format!(
            "SVG ใช้ตัวกรอง {} ที่วาดช้าเกินไป",
            slow.tag_name().name()
        )));
    }
    Ok(())
}

/// ถอดเฟรมแรกของรูป raster แล้วย่อให้พอดีกรอบ (ไม่ขยายรูปที่เล็กกว่ากรอบ)
///
/// ถอดรหัสเต็มขนาดก่อนแล้วจึงย่อ (ตัวถอดรหัสย่อระหว่างถอดไม่ได้): รูปเต็มอยู่ในหน่วยความจำ
/// แค่ระหว่างย่อ ส่วนที่คืนไปคือรูปเล็ก รูปกว้างมากจึงไม่ค้างแถว pixel ยาวเท่ารูปจริง
fn decode_raster(
    reader: BufReader<File>,
    format: image::ImageFormat,
    box_width: u32,
    box_height: u32,
) -> Result<image::RgbaImage, AssetError> {
    use image::ImageDecoder;
    let mut decoder = image::ImageReader::with_format(reader, format)
        .into_decoder()
        .map_err(|error| unreadable(&error))?;
    // ตัวถอดรหัสอาจเห็นขนาดต่างจากที่ imagesize อ่าน (หัวไฟล์หลอก): ตรวจอีกครั้งก่อนถอด
    let (width, height) = decoder.dimensions();
    check_pixels(u64::from(width), u64::from(height))?;
    // หมุนตาม EXIF เหมือนที่ GPUI ทำกับรูปเต็ม
    let orientation = decoder.orientation().map_err(|error| unreadable(&error))?;
    let mut decoded =
        image::DynamicImage::from_decoder(decoder).map_err(|error| unreadable(&error))?;
    decoded.apply_orientation(orientation);
    let (width, height) = (u64::from(decoded.width()), u64::from(decoded.height()));
    let (box_width, box_height) = (u64::from(box_width), u64::from(box_height));
    if width <= box_width && height <= box_height {
        return Ok(decoded.into_rgba8());
    }
    // ด้านที่ชนกรอบก่อนกำหนดอัตราย่อ อีกด้านตามสัดส่วนเดิม ปัดขึ้นอย่างน้อย 1 pixel
    let (shown_width, shown_height) = if width * box_height > box_width * height {
        (box_width, (height * box_width).div_ceil(width).max(1))
    } else {
        ((width * box_height).div_ceil(height).max(1), box_height)
    };
    Ok(decoded
        .resize_exact(
            shown_width as u32,
            shown_height as u32,
            image::imageops::FilterType::Triangle,
        )
        .into_rgba8())
}

/// วิธีหาไฟล์จาก href ใน vault
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lookup {
    /// path จากราก vault ถ้าไม่มีและเป็นชื่อเปล่า หาตามชื่อทั้ง vault (wikilink `[[cover.png]]`)
    Anywhere,
    /// path จากราก vault อย่างเดียว (ลิงก์ที่เขียน `/cover.png`)
    FromRoot,
}
