//! หาไฟล์จริงของรูปที่อ้างใน property หรือโน้ต (ไม่ผูก GPUI)
//!
//! ลำดับแบบ Obsidian: path สัมพัทธ์จาก vault ก่อน แล้วค่อยหาตามชื่อไฟล์ทั้ง vault
//! (ไฟล์ที่ตื้นสุดชนะ ไม่ดูโฟลเดอร์ซ่อนและ symlink) path ที่ออกนอก vault ทั้งทาง `..`,
//! path เต็ม และ symlink ไม่ถูกใช้ และรูปที่ใหญ่เกิน [`MAX_IMAGE_PIXELS`] ไม่ถูกส่งไปถอดรหัส

use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// เพดานจำนวน pixel ของรูปที่ยอมให้ถอดรหัส (4096x4096 ≈ 64 MB เมื่อเป็น RGBA)
pub const MAX_IMAGE_PIXELS: u64 = 4096 * 4096;

/// เหตุที่ใช้รูปไม่ได้ ให้ผู้เรียกแสดงแทนรูป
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

/// ตัวหารูปของ vault หนึ่ง เก็บผลไว้ใช้ซ้ำ (สร้างครั้งเดียวต่อการโหลดตาราง/ภาพย่อ)
///
/// สารบัญชื่อไฟล์ทั้ง vault สร้างครั้งเดียวเมื่อมีการหาตามชื่อไฟล์ครั้งแรก
#[derive(Debug)]
pub struct AssetIndex {
    root: PathBuf,
    names: OnceLock<HashMap<OsString, PathBuf>>,
    resolved: Mutex<HashMap<String, Result<PathBuf, AssetError>>>,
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
        }
    }

    /// หาไฟล์รูปของ `href` ภายใน vault และตรวจขนาดจากหัวไฟล์ (ไม่ถอดรหัสภาพ)
    ///
    /// # Arguments
    ///
    /// * `href` - ค่าที่ได้จาก [`crate::DisplayValue::Image`] เช่น `attachments/cover.png` หรือ `cover.png`
    ///
    /// # Returns
    ///
    /// path ของไฟล์ หรือ [`AssetError`] ที่บอกว่าทำไมใช้ไม่ได้
    ///
    /// # Examples
    ///
    /// ```
    /// use base_view::asset::{AssetError, AssetIndex};
    /// let index = AssetIndex::new(std::env::temp_dir());
    /// assert_eq!(index.resolve_image("../x.png"), Err(AssetError::OutsideVault));
    /// ```
    pub fn resolve_image(&self, href: &str) -> Result<PathBuf, AssetError> {
        if let Some(found) = self.cache().get(href) {
            return found.clone();
        }
        let result = self
            .locate(href)
            .and_then(|path| check_size(&path).map(|()| path));
        self.cache().insert(href.to_owned(), result.clone());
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
                    let _ = self.resolve_image(&source);
                }
            }
        }
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, HashMap<String, Result<PathBuf, AssetError>>> {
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
        if direct.exists() {
            return self.confine(direct);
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

    /// path ที่ตาม symlink แล้วต้องยังอยู่ใต้ vault และเป็นไฟล์
    fn confine(&self, path: PathBuf) -> Result<PathBuf, AssetError> {
        let root = fs::canonicalize(&self.root).map_err(|_| AssetError::NotFound)?;
        let real = fs::canonicalize(&path).map_err(|_| AssetError::NotFound)?;
        if !real.starts_with(&root) {
            return Err(AssetError::OutsideVault);
        }
        if !real.is_file() {
            return Err(AssetError::NotFound);
        }
        Ok(path)
    }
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

/// อ่านขนาดจากหัวไฟล์ไม่ให้เกิน [`MAX_IMAGE_PIXELS`]; SVG วาดตามขนาดที่แสดงจึงไม่ตรวจขนาด
/// แต่ต้องไม่อ้างไฟล์ภายนอก
fn check_size(path: &Path) -> Result<(), AssetError> {
    let is_svg = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
    if is_svg {
        let text =
            fs::read_to_string(path).map_err(|error| AssetError::Unreadable(error.to_string()))?;
        if svg_has_external_reference(&text) {
            return Err(AssetError::ExternalReference);
        }
        return Ok(());
    }
    let size = imagesize::size(path).map_err(|error| AssetError::Unreadable(error.to_string()))?;
    check_pixels(size.width as u64, size.height as u64)
}

fn check_pixels(width: u64, height: u64) -> Result<(), AssetError> {
    if width.saturating_mul(height) > MAX_IMAGE_PIXELS {
        return Err(AssetError::TooLarge { width, height });
    }
    Ok(())
}

/// ตัววาด SVG อ่านไฟล์ที่ `href` ชี้จากดิสก์เองโดยไม่ผ่าน vault จึงยอมแค่ `#id` และ `data:`
/// ค่าอื่นทั้งหมด (path, URL, ค่าที่เขียนด้วย entity) นับเป็นการอ้างภายนอก
fn svg_has_external_reference(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let mut rest = lower.as_str();
    while let Some(at) = rest.find("href") {
        rest = &rest[at + "href".len()..];
        let Some(after_eq) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let after_eq = after_eq.trim_start();
        let Some(quote) = after_eq.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            continue;
        };
        let value = after_eq[1..].split(quote).next().unwrap_or_default().trim();
        if !(value.starts_with('#') || value.starts_with("data:")) {
            return true;
        }
    }
    false
}

/// ถอดรหัสรูปแล้วย่อให้พอดีกรอบ `max_width` x `max_height` สำหรับแสดงในช่องตารางหรือการ์ด
///
/// ถอดรหัสเต็มขนาดก่อนแล้วจึงย่อ (ตัวถอดรหัสย่อระหว่างถอดไม่ได้): รูปเต็มอยู่ในหน่วยความจำ
/// แค่ระหว่างย่อ ส่วนที่ถูกเก็บไว้วาดคือรูปเล็ก ย่อตามสัดส่วนเดิมให้ไม่เกินทั้งกว้างและสูง
/// (รูปกว้างมากจึงไม่ค้างแถว pixel ยาวเท่ารูปจริง) และไม่ขยายรูปที่เล็กกว่ากรอบ
/// ตรวจขนาดเทียบ [`MAX_IMAGE_PIXELS`] เองก่อนถอดรหัส ทั้งจากหัวไฟล์และจากตัวถอดรหัส;
/// SVG ไม่รองรับ (วาดตามขนาดที่แสดงอยู่แล้ว)
///
/// # Arguments
///
/// * `path` - ไฟล์รูป
/// * `max_width` - ความกว้างสูงสุดเป็น pixel จริงของจอ
/// * `max_height` - ความสูงสูงสุดเป็น pixel จริงของจอ
///
/// # Returns
///
/// รูปย่อแบบ RGBA, [`AssetError::TooLarge`] เมื่อรูปใหญ่เกินเพดาน
/// หรือ [`AssetError::Unreadable`] เมื่อเปิดหรือถอดรหัสไม่ได้
///
/// # Examples
///
/// ```
/// let dir = std::env::temp_dir().join(format!("preview-doc-{}", std::process::id()));
/// std::fs::create_dir_all(&dir).unwrap();
/// let path = dir.join("a.png");
/// image::RgbaImage::new(40, 20).save(&path).unwrap();
/// let preview = base_view::asset::decode_preview(&path, 100, 10).unwrap();
/// assert_eq!(preview.dimensions(), (20, 10));
/// std::fs::remove_dir_all(dir).unwrap();
/// ```
pub fn decode_preview(
    path: &Path,
    max_width: u32,
    max_height: u32,
) -> Result<image::RgbaImage, AssetError> {
    use image::ImageDecoder;
    let unreadable = |error: &dyn std::fmt::Display| AssetError::Unreadable(error.to_string());
    // ตรวจขนาดเองก่อนถอดรหัส ไม่พึ่งว่าผู้เรียกผ่าน resolve_image มาแล้ว
    check_size(path)?;
    let mut decoder = image::ImageReader::open(path)
        .map_err(|error| unreadable(&error))?
        .with_guessed_format()
        .map_err(|error| unreadable(&error))?
        .into_decoder()
        .map_err(|error| unreadable(&error))?;
    // ไฟล์อาจถูกเปลี่ยนระหว่างตรวจหัวไฟล์กับเปิดตัวถอดรหัส: ตรวจขนาดที่ตัวถอดรหัสเห็นอีกครั้ง
    let (width, height) = decoder.dimensions();
    check_pixels(u64::from(width), u64::from(height))?;
    // หมุนตาม EXIF เหมือนที่ GPUI ทำกับรูปเต็ม
    let orientation = decoder.orientation().map_err(|error| unreadable(&error))?;
    let mut decoded =
        image::DynamicImage::from_decoder(decoder).map_err(|error| unreadable(&error))?;
    decoded.apply_orientation(orientation);
    let (width, height) = (u64::from(decoded.width()), u64::from(decoded.height()));
    let (box_width, box_height) = (u64::from(max_width.max(1)), u64::from(max_height.max(1)));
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
