//! หาไฟล์จริงของรูปที่อ้างใน property หรือโน้ต (ไม่ผูก GPUI)
//!
//! ลำดับแบบ Obsidian: path สัมพัทธ์จาก vault ก่อน แล้วค่อยหาตามชื่อไฟล์ทั้ง vault
//! (ไฟล์ที่ตื้นสุดชนะ ไม่ดูโฟลเดอร์ซ่อนและ symlink) path ที่ออกนอก vault ทั้งทาง `..`,
//! path เต็ม และ symlink ไม่ถูกใช้ และรูปที่ใหญ่เกิน [`MAX_IMAGE_PIXELS`] ไม่ถูกยอมรับ
//!
//! ตอนหาเปิดไฟล์ก่อนแล้วตรวจจาก path จริงของไฟล์ที่เปิดอยู่ว่าอยู่ใต้ vault จึงสลับไฟล์ระหว่างตรวจกับอ่านไม่ได้
//! ชนิดรูปดูจากเนื้อไฟล์ไม่ใช่นามสกุล; SVG ถูกตรวจด้วยตัวอ่าน XML (core crate ไม่มี renderer)

use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// เพดานจำนวน pixel ของรูปที่ยอมรับ (4096x4096 ≈ 64 MB เมื่อเป็น RGBA)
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

/// รูปที่หาเจอใน vault และผ่านการตรวจ (อยู่ใต้ vault, ชนิดและขนาดใช้ได้)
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
    path: PathBuf,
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
    resolved: Mutex<HashMap<String, Result<VaultImage, AssetError>>>,
    /// ผลตรวจเนื้อไฟล์ตาม path จริง: ไฟล์เดียวที่ถูกอ้างหลายชื่อ (symlink) ถูกอ่านครั้งเดียว
    checked: Mutex<HashMap<PathBuf, Result<(), AssetError>>>,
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
        if let Some(found) = self.cache().get(href) {
            return found.clone();
        }
        let result = self.locate(href).and_then(|path| {
            self.check_file(&path)?;
            Ok(VaultImage { path })
        });
        self.cache().insert(href.to_owned(), result.clone());
        result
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
                    let _ = self.resolve_image(&source);
                }
            }
        }
    }

    /// เปิดและตรวจเนื้อไฟล์ `path` ครั้งเดียวต่อไฟล์จริง (path หลังตาม symlink) แล้วจำผลไว้
    fn check_file(&self, path: &Path) -> Result<(), AssetError> {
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
        let result =
            open_inside(&self.root, path).and_then(|file| check_image(&mut BufReader::new(file)));
        lock().insert(real, result.clone());
        result
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, HashMap<String, Result<VaultImage, AssetError>>> {
        // cache เสียหายได้แค่เมื่อ thread อื่น panic ระหว่างเขียน; ใช้ค่าที่มีต่อได้
        self.resolved
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn locate(&self, href: &str) -> Result<PathBuf, AssetError> {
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
        if relative.components().count() != 1 {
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

/// ดูชนิดรูปจากเนื้อไฟล์แล้วตรวจตามชนิด: raster อ่านขนาดจากหัวไฟล์ไม่ให้เกิน [`MAX_IMAGE_PIXELS`]
/// SVG ต้องไม่อ้างไฟล์ภายนอก และยาวไม่เกิน [`MAX_SVG_BYTES`] (กันอ่านไฟล์มหึมาเข้าหน่วยความจำ)
fn check_image(reader: &mut BufReader<File>) -> Result<(), AssetError> {
    let head = reader.fill_buf().map_err(|error| unreadable(&error))?;
    if image::guess_format(head).is_ok() {
        let size = imagesize::reader_size(&mut *reader).map_err(|error| unreadable(&error))?;
        return check_pixels(size.width as u64, size.height as u64);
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
    check_svg(&text)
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

/// ตรวจข้อความ SVG ด้วยตัวอ่าน XML: element รากต้องเป็น `svg` และต้องไม่อ้างไฟล์อื่น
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
    Ok(())
}
