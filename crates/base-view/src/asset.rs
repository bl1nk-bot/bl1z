//! หาไฟล์จริงของรูปที่อ้างใน property หรือโน้ต (ไม่ผูก GPUI)
//!
//! ลำดับแบบ Obsidian: path สัมพัทธ์จาก vault ก่อน แล้วค่อยหาตามชื่อไฟล์ทั้ง vault
//! (ไฟล์ที่ตื้นสุดชนะ ไม่ดูโฟลเดอร์ซ่อนและ symlink) path ที่ออกนอก vault ทั้งทาง `..`,
//! path เต็ม และ symlink ไม่ถูกใช้ และรูปที่ใหญ่เกิน [`MAX_IMAGE_PIXELS`] ไม่ถูกส่งไปถอดรหัส
//!
//! ทุกครั้งที่อ่านไฟล์ (ตอนหาและตอนถอดรหัส) เปิดไฟล์ก่อนแล้วตรวจว่าไฟล์ที่เปิดอยู่จริงคือไฟล์ใต้ vault
//! จึงสลับไฟล์ระหว่างตรวจกับอ่านไม่ได้ ชนิดรูปดูจากเนื้อไฟล์ไม่ใช่นามสกุล
//! และ SVG ถูกวาดที่นี่ในกรอบที่แสดงโดยไม่ให้อ่านไฟล์อื่นจากดิสก์

use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::SystemTime;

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

/// รูปที่หาเจอใน vault: path พร้อมรุ่นของไฟล์ ณ ตอนหา
///
/// ใช้เป็น key ของ cache รูปย่อได้ตรง ๆ: ไฟล์ที่ถูกเขียนทับได้รุ่นใหม่ (ขนาดหรือเวลาแก้ไขเปลี่ยน)
/// เมื่อหาใหม่ จึงไม่แสดงรูปย่อเก่าค้าง
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VaultImage {
    root: PathBuf,
    path: PathBuf,
    version: FileVersion,
}

/// รุ่นของไฟล์จาก metadata ของไฟล์ที่เปิดอยู่
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FileVersion {
    len: u64,
    modified: Option<SystemTime>,
}

/// ตัวหารูปของ vault หนึ่ง เก็บผลไว้ใช้ซ้ำ (สร้างครั้งเดียวต่อการโหลดตาราง/ภาพย่อ)
///
/// สารบัญชื่อไฟล์ทั้ง vault สร้างครั้งเดียวเมื่อมีการหาตามชื่อไฟล์ครั้งแรก
#[derive(Debug)]
pub struct AssetIndex {
    root: PathBuf,
    names: OnceLock<HashMap<OsString, PathBuf>>,
    resolved: Mutex<HashMap<String, Result<VaultImage, AssetError>>>,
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
            let file = open_inside(&self.root, &path)?;
            let version = file_version(&file)?;
            check_image(&mut BufReader::new(file))?;
            Ok(VaultImage {
                root: self.root.clone(),
                path,
                version,
            })
        });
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

    /// ถอดรหัสรูปแล้วย่อให้พอดีกรอบ `max_width` x `max_height` สำหรับแสดงในช่องตารางหรือการ์ด
    ///
    /// เปิดไฟล์ใหม่และตรวจว่าไฟล์ที่เปิดอยู่จริงยังอยู่ใต้ vault (ไฟล์อาจถูกสลับหลังหา)
    /// ชนิดรูปดูจากเนื้อไฟล์ รูป raster ตรวจขนาดเทียบ [`MAX_IMAGE_PIXELS`] ก่อนถอดรหัส
    /// แล้วถอดแค่เฟรมแรก (GIF เคลื่อนไหวเหลือภาพเดียว) ย่อตามสัดส่วนเดิมโดยไม่ขยายรูปที่เล็กกว่ากรอบ
    /// SVG วาดให้พอดีกรอบตามสัดส่วนเดิม (ไม่วาดตามขนาดที่ไฟล์ประกาศ) และอ่านไฟล์อื่นไม่ได้
    ///
    /// # Arguments
    ///
    /// * `max_width` - ความกว้างสูงสุดเป็น pixel จริงของจอ
    /// * `max_height` - ความสูงสูงสุดเป็น pixel จริงของจอ
    ///
    /// # Returns
    ///
    /// รูปย่อแบบ RGBA, [`AssetError::OutsideVault`] เมื่อไฟล์ที่เปิดอยู่นอก vault,
    /// [`AssetError::TooLarge`] เมื่อรูปใหญ่เกินเพดาน หรือ [`AssetError::Unreadable`] เมื่อเปิดหรือถอดรหัสไม่ได้
    ///
    /// # Examples
    ///
    /// ```
    /// let dir = tempfile::tempdir().unwrap();
    /// image::RgbaImage::new(40, 20).save(dir.path().join("a.png")).unwrap();
    /// let found = base_view::asset::AssetIndex::new(dir.path()).resolve_image("a.png").unwrap();
    /// assert_eq!(found.decode_preview(100, 10).unwrap().dimensions(), (20, 10));
    /// ```
    pub fn decode_preview(
        &self,
        max_width: u32,
        max_height: u32,
    ) -> Result<image::RgbaImage, AssetError> {
        let (box_width, box_height) = (max_width.max(1), max_height.max(1));
        let mut reader = BufReader::new(open_inside(&self.root, &self.path)?);
        match check_image(&mut reader)? {
            ImageContent::Svg(text) => render_svg(&text, box_width, box_height),
            ImageContent::Raster(format) => {
                reader.rewind().map_err(|error| unreadable(&error))?;
                decode_raster(reader, format, box_width, box_height)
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

/// เปิดไฟล์ที่ `path` แล้วตรวจว่าไฟล์ที่เปิดอยู่จริง (ตาม symlink แล้ว) เป็นไฟล์ใต้ `root`
///
/// เปิดก่อนแล้วเทียบ handle กับ path จริง: ถ้าไฟล์ถูกสลับระหว่างเปิดกับตรวจ handle จะไม่ตรงกัน
/// ผู้เรียกอ่านจาก handle ที่คืนไปเท่านั้น จึงไม่มีช่องให้สลับไฟล์หลังตรวจ
fn open_inside(root: &Path, path: &Path) -> Result<File, AssetError> {
    let file = File::open(path).map_err(|_| AssetError::NotFound)?;
    let root = fs::canonicalize(root).map_err(|_| AssetError::NotFound)?;
    let real = fs::canonicalize(path).map_err(|_| AssetError::NotFound)?;
    if !real.starts_with(&root) {
        return Err(AssetError::OutsideVault);
    }
    let opened = same_file::Handle::from_file(file.try_clone().map_err(|e| unreadable(&e))?)
        .map_err(|error| unreadable(&error))?;
    let at_real = same_file::Handle::from_path(&real).map_err(|_| AssetError::NotFound)?;
    if opened != at_real {
        return Err(AssetError::OutsideVault);
    }
    if !file.metadata().map_err(|e| unreadable(&e))?.is_file() {
        return Err(AssetError::NotFound);
    }
    Ok(file)
}

fn file_version(file: &File) -> Result<FileVersion, AssetError> {
    let metadata = file.metadata().map_err(|error| unreadable(&error))?;
    Ok(FileVersion {
        len: metadata.len(),
        modified: metadata.modified().ok(),
    })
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

/// ชนิดรูปที่ดูจากเนื้อไฟล์
enum ImageContent {
    /// ข้อความ SVG ทั้งไฟล์
    Svg(Vec<u8>),
    /// รูป raster ที่ตัวถอดรหัสรู้จัก (ขนาดผ่านเพดานแล้ว)
    Raster(image::ImageFormat),
}

/// ดูชนิดรูปจากเนื้อไฟล์แล้วตรวจตามชนิด: raster อ่านขนาดจากหัวไฟล์ไม่ให้เกิน [`MAX_IMAGE_PIXELS`]
/// SVG ต้องไม่อ้างไฟล์ภายนอก และข้อความยาวไม่เกินขนาดรูป RGBA ที่ใหญ่สุดที่ยอม (กันอ่านไฟล์มหึมาเข้าหน่วยความจำ)
fn check_image(reader: &mut BufReader<File>) -> Result<ImageContent, AssetError> {
    let head = reader.fill_buf().map_err(|error| unreadable(&error))?;
    if let Ok(format) = image::guess_format(head) {
        let size = imagesize::reader_size(&mut *reader).map_err(|error| unreadable(&error))?;
        check_pixels(size.width as u64, size.height as u64)?;
        return Ok(ImageContent::Raster(format));
    }
    let limit = MAX_IMAGE_PIXELS * 4;
    let mut text = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut text)
        .map_err(|error| unreadable(&error))?;
    if text.len() as u64 > limit {
        return Err(AssetError::Unreadable("SVG ยาวเกินไป".into()));
    }
    let is_svg = std::str::from_utf8(&text).is_ok_and(|text| text.contains("<svg"));
    if !is_svg {
        return Err(AssetError::Unreadable("ไม่ใช่รูปที่รองรับ".into()));
    }
    if svg_has_external_reference(&String::from_utf8_lossy(&text)) {
        return Err(AssetError::ExternalReference);
    }
    Ok(ImageContent::Svg(text))
}

fn check_pixels(width: u64, height: u64) -> Result<(), AssetError> {
    if width.saturating_mul(height) > MAX_IMAGE_PIXELS {
        return Err(AssetError::TooLarge { width, height });
    }
    Ok(())
}

/// SVG ที่อ้างไฟล์อื่นแสดงไม่ครบ (ตัววาดไม่อ่านไฟล์อื่น) จึงบอกผู้ใช้แทนรูปที่ขาดไปเงียบ ๆ
///
/// ดูเฉพาะแท็กที่ตัววาดโหลดรูปจาก href คือ `<image>` และ `<feImage>`; ลิงก์ `<a href>` และ `<use>`
/// ไม่โหลดไฟล์จึงไม่นับ ในแท็กเหล่านั้นยอมแค่ `#id` และ `data:` ค่าอื่นทั้งหมด
/// (path, URL, ค่าที่เขียนด้วย entity) นับเป็นการอ้างภายนอก
fn svg_has_external_reference(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.split('<').skip(1).any(|tag| {
        let tag = tag.split('>').next().unwrap_or_default();
        let name = tag
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or_default();
        // ชื่อแท็กอาจมี prefix ของ namespace เช่น `svg:image`
        let local = name.rsplit(':').next().unwrap_or_default();
        matches!(local, "image" | "feimage") && has_external_href(tag)
    })
}

/// มี attribute `href` (รวม `xlink:href`) ที่ไม่ใช่ `#id` หรือ `data:` ในข้อความของแท็กหนึ่ง
fn has_external_href(tag: &str) -> bool {
    let mut rest = tag;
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

/// ฟอนต์ของระบบสำหรับข้อความใน SVG โหลดครั้งเดียวต่อโปรเซส (โหลดเมื่อวาด SVG ครั้งแรก)
static SYSTEM_FONTS: LazyLock<Arc<resvg::usvg::fontdb::Database>> = LazyLock::new(|| {
    let mut fonts = resvg::usvg::fontdb::Database::new();
    fonts.load_system_fonts();
    Arc::new(fonts)
});

/// วาด SVG ให้พอดีกรอบตามสัดส่วนเดิม (ขยายได้เพราะเป็นภาพเวกเตอร์)
///
/// href ที่เป็น path/URL ไม่ถูกอ่านเลย ส่วนรูปฝังแบบ `data:` ต้องไม่เกิน [`MAX_IMAGE_PIXELS`]
fn render_svg(
    text: &[u8],
    box_width: u32,
    box_height: u32,
) -> Result<image::RgbaImage, AssetError> {
    use resvg::usvg;
    let options = usvg::Options {
        fontdb: SYSTEM_FONTS.clone(),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|mime, data, options| {
                let bounded = mime == "image/svg+xml"
                    || imagesize::blob_size(&data).is_ok_and(|size| {
                        check_pixels(size.width as u64, size.height as u64).is_ok()
                    });
                bounded
                    .then(|| {
                        (usvg::ImageHrefResolver::default_data_resolver())(mime, data, options)
                    })
                    .flatten()
            }),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_data(text, &options).map_err(|error| unreadable(&error))?;
    let size = tree.size();
    let scale = (box_width as f32 / size.width()).min(box_height as f32 / size.height());
    let width = (size.width() * scale).round().clamp(1.0, box_width as f32) as u32;
    let height = (size.height() * scale)
        .round()
        .clamp(1.0, box_height as f32) as u32;
    check_pixels(u64::from(width), u64::from(height))?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| AssetError::Unreadable("SVG ขนาดไม่ถูกต้อง".into()))?;
    let transform = resvg::tiny_skia::Transform::from_scale(
        width as f32 / size.width(),
        height as f32 / size.height(),
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    // tiny-skia เก็บสีแบบ premultiplied แต่ RgbaImage เป็นสีตรง
    let pixels = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    image::RgbaImage::from_raw(width, height, pixels)
        .ok_or_else(|| AssetError::Unreadable("SVG ขนาดไม่ถูกต้อง".into()))
}
