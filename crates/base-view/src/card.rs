//! รูปหน้าการ์ดของแถวหนึ่ง (ไม่ผูก GPUI)
//!
//! ตารางไม่แสดงรูป รูปแสดงที่การ์ด โดยหาจาก 3 ที่ตามลำดับ
//! 1. property cover ของวิว (`image:` ของวิว cards) ที่ชี้รูป
//! 2. ถ้า cover เป็นลิงก์ไปโน้ตอื่น (เช่นโน้ตในตารางอื่น): รูปของโน้ตนั้น อ่านอย่างเดียว
//!    คือ cover ของโน้ตนั้น (property ชื่อเดียวกัน) หรือรูปแรกในเนื้อหาของโน้ตนั้น ตามลิงก์ชั้นเดียว
//! 3. รูปแรกที่ลิงก์หรือฝังในเนื้อหาของโน้ตเอง
//!
//! ลิงก์ที่มี `/` หาจากโฟลเดอร์ของโน้ตที่ลิงก์ก่อน (เช่น `../attachments/a.png`) แล้วค่อยจากราก vault
//! ทุกไฟล์ (รูปและโน้ตที่ลิงก์มา) ผ่านตัวหาของ vault: ไม่ออกนอก vault ทั้งทาง `..` path เต็ม และ symlink
//! โน้ตที่ลิงก์มาอ่านครั้งเดียวต่อตัวหา (ต่อการโหลด) แม้หลายแถวลิงก์โน้ตเดียวกัน

use crate::asset::{open_inside, AssetError, AssetIndex, Lookup, VaultImage};
use crate::dataset::{joined_matches, LIST_SEPARATOR};
use crate::property_display::{image_targets, is_vault_rooted};
use crate::{display_property_value, DisplayContext, DisplayValue};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// ขนาดสูงสุดของโน้ตที่ลิงก์มาที่อ่าน (byte) โน้ตที่ยาวกว่าไม่ใช้หารูป
const MAX_LINKED_NOTE_BYTES: u64 = 4 * 1024 * 1024;

/// นามสกุลของโน้ต markdown ที่ตัวโหลดตารางอ่าน (ลิงก์แบบ Obsidian ละนามสกุลได้)
const NOTE_EXTENSIONS: [&str; 2] = ["md", "markdown"];

/// ที่มาของรูปหน้าการ์ด
///
/// # Arguments
///
/// * `Cover` - รูปจาก property cover ของแถว
/// * `Content` - รูปแรกในเนื้อหาของโน้ต
/// * `Linked` - รูปของโน้ต `note` ที่ cover ลิงก์ไป
///
/// # Returns
///
/// ที่มาของรูปที่ได้จาก [`card_cover`] แบบ `Linked` ให้แสดงชื่อโน้ตกำกับใต้รูป
///
/// # Examples
///
/// ```
/// use base_view::card::CardImageOrigin;
/// let origin = CardImageOrigin::Linked { note: "dune".into() };
/// assert_ne!(origin, CardImageOrigin::Cover);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardImageOrigin {
    /// property cover ของแถวชี้รูปนี้
    Cover,
    /// รูปแรกที่ลิงก์หรือฝังในเนื้อหาของโน้ต
    Content,
    /// รูปของโน้ต `note` ที่ cover ลิงก์ไป (แสดงแบบอ่านอย่างเดียว พร้อมบอกชื่อโน้ต)
    Linked { note: String },
}

/// รูปหน้าการ์ดพร้อมที่มา
///
/// # Arguments
///
/// * `image` - รูปที่ผ่านการตรวจแล้ว
/// * `origin` - ที่มาของรูป
///
/// # Returns
///
/// รูปหน้าการ์ดที่ได้จาก [`card_cover`] พร้อมแสดง
///
/// # Examples
///
/// ```
/// use base_view::card::{card_cover, CardCover};
/// let dir = tempfile::tempdir().unwrap();
/// image::RgbaImage::new(2, 2).save(dir.path().join("pic.png")).unwrap();
/// let cells = std::collections::BTreeMap::from([("file.embeds".to_owned(), "pic.png".to_owned())]);
/// let assets = base_view::asset::AssetIndex::new(dir.path());
/// let Some(CardCover::Image(card)) = card_cover(&assets, &cells, None) else { panic!() };
/// assert!(card.image.path().ends_with("pic.png"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardImage {
    pub image: VaultImage,
    pub origin: CardImageOrigin,
}

/// สิ่งที่แสดงที่หน้าการ์ด
///
/// # Arguments
///
/// * `Image` - รูปที่หาเจอและผ่านการตรวจ
/// * `Broken` - `source` ที่ cover ชี้ และ `error` เหตุที่ใช้ไม่ได้
///
/// # Returns
///
/// สิ่งที่การ์ดแสดงตามผลของ [`card_cover`]: รูป หรือชื่อรูปพร้อมเหตุผล
///
/// # Examples
///
/// ```
/// use base_view::asset::AssetError;
/// use base_view::card::CardCover;
/// let broken = CardCover::Broken { source: "gone.png".into(), error: AssetError::NotFound };
/// assert!(matches!(broken, CardCover::Broken { .. }));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardCover {
    /// รูปที่หาเจอและผ่านการตรวจ
    Image(CardImage),
    /// cover ชี้รูปที่ใช้ไม่ได้: แสดง `source` และเหตุผล ไม่ซ่อน
    Broken { source: String, error: AssetError },
}

/// รูปหน้าการ์ดของแถวที่มีค่า `cells` ตามลำดับที่โมดูลนี้อธิบาย
///
/// # Arguments
///
/// * `assets` - ตัวหารูปของ vault (ผลการหารูปและโน้ตที่ลิงก์มาเก็บใน cache ของตัวนี้)
/// * `cells` - ค่าของแถว (ต้องมี `file.embeds` / `file.outlinks` จากตัวโหลดตาราง เพื่อหารูปในเนื้อหา
///   และ `file.folder` เพื่อหาลิงก์ที่สัมพัทธ์กับโฟลเดอร์ของโน้ต)
/// * `cover` - ชื่อ property cover ของวิว (`image:`) หรือ `None`
///
/// # Returns
///
/// [`CardCover::Image`] พร้อมที่มา, [`CardCover::Broken`] เมื่อ cover ชี้รูปที่ใช้ไม่ได้
/// หรือ `None` เมื่อไม่มีรูปที่ใดเลย
///
/// # Examples
///
/// ```
/// use base_view::asset::AssetIndex;
/// use base_view::card::{card_cover, CardCover, CardImageOrigin};
/// let dir = tempfile::tempdir().unwrap();
/// image::RgbaImage::new(2, 2).save(dir.path().join("pic.png")).unwrap();
/// let cells = std::collections::BTreeMap::from([("file.embeds".to_owned(), "pic.png".to_owned())]);
/// let Some(CardCover::Image(card)) = card_cover(&AssetIndex::new(dir.path()), &cells, None) else {
///     panic!("ต้องได้รูปในเนื้อหา");
/// };
/// assert_eq!(card.origin, CardImageOrigin::Content);
/// ```
pub fn card_cover(
    assets: &AssetIndex,
    cells: &BTreeMap<String, String>,
    cover: Option<&str>,
) -> Option<CardCover> {
    let folder = cells.get("file.folder").map(String::as_str).unwrap_or("");
    let cover_value = cover.and_then(|key| Some((key, cells.get(key)?)));
    if let Some((key, value)) = cover_value.filter(|(_, value)| !value.trim().is_empty()) {
        let rooted = is_vault_rooted(value);
        let linked = match display_property_value(key, value, DisplayContext::preview()) {
            DisplayValue::Image { source } => {
                return Some(match resolve_near(assets, folder, &source, rooted) {
                    Ok(image) => CardCover::Image(CardImage {
                        image,
                        origin: CardImageOrigin::Cover,
                    }),
                    Err(error) => CardCover::Broken { source, error },
                });
            }
            DisplayValue::UnderlinedUrl { href, .. } => vec![(href, rooted)],
            // รายการ file.* เป็นลิงก์ดิบ ดูทีละตัวว่าเขียนจากราก vault หรือไม่
            DisplayValue::UnderlinedUrls { urls } => urls
                .into_iter()
                .map(|url| {
                    let rooted = is_vault_rooted(&url);
                    (url, rooted)
                })
                .collect(),
            DisplayValue::Text(_) | DisplayValue::Source(_) => Vec::new(),
        };
        if let Some(found) = linked.iter().find_map(|(href, rooted)| {
            let note = locate_note(assets, folder, href, *rooted)?;
            assets.linked_image(
                &note,
                key,
                || read_note_links(assets, &note, key),
                |links| linked_note_image(assets, &note, key, links),
            )
        }) {
            return Some(CardCover::Image(found));
        }
    }
    let content = ["file.embeds", "file.outlinks"]
        .iter()
        .filter_map(|key| cells.get(*key))
        .flat_map(|value| value.split(LIST_SEPARATOR))
        .collect::<Vec<_>>();
    first_image(assets, folder, &content).map(|image| {
        CardCover::Image(CardImage {
            image,
            origin: CardImageOrigin::Content,
        })
    })
}

/// รูปแรกในรายการลิงก์ (ข้อความที่คั่นด้วย ", " ดู [`joined_matches`]) ที่หาเจอใน vault และใช้ได้
fn first_image(assets: &AssetIndex, folder: &str, parts: &[&str]) -> Option<VaultImage> {
    joined_matches(parts, |name| link_image(assets, folder, name)).next()
}

/// รูปของลิงก์ `name` หนึ่งตัว (หาจากโฟลเดอร์ `folder` ก่อน ดู [`resolve_near`]) ไม่ใช่รูป = `None`
fn link_image(assets: &AssetIndex, folder: &str, name: &str) -> Option<VaultImage> {
    image_targets([name])
        .first()
        .and_then(|href| resolve_near(assets, folder, href, is_vault_rooted(name)).ok())
}

/// หารูป `href` จากโฟลเดอร์ `folder` ของโน้ตที่ลิงก์ก่อน แล้วค่อยจากราก vault (ชื่อเปล่าหาตามชื่อทั้ง vault)
/// ลิงก์ที่ `rooted` (เขียนขึ้นต้นด้วย `/`) หาที่ path นั้นจากราก vault อย่างเดียว ไม่หาตามชื่อทั้ง vault
fn resolve_near(
    assets: &AssetIndex,
    folder: &str,
    href: &str,
    rooted: bool,
) -> Result<VaultImage, AssetError> {
    if rooted {
        return assets.resolve_rooted_image(href.strip_prefix('/').unwrap_or(href));
    }
    if let Some(near) = near_note(folder, href) {
        match assets.resolve_image(&near) {
            Err(AssetError::NotFound) => {}
            found => return found,
        }
    }
    assets.resolve_image(href)
}

/// path จากราก vault ของ `href` ที่สัมพัทธ์กับโฟลเดอร์ `folder` (คิดจากตัวอักษร ไม่แตะดิสก์)
/// ชื่อเปล่าอย่าง `cover.png` ก็ได้ path ข้างโน้ต เพื่อให้ไฟล์ข้างโน้ตมาก่อนไฟล์ชื่อเดียวกันที่อื่น
///
/// `None` เมื่อ `href` เป็น path เต็ม โน้ตอยู่ที่ราก vault หรือ `..` ถอยเกินราก vault
fn near_note(folder: &str, href: &str) -> Option<String> {
    if folder.is_empty() || href.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in href.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

/// cover (ค่า property `key`) กับลิงก์ในเนื้อหาของโน้ตที่การ์ดลิงก์ไป ตามที่อ่านจากไฟล์
#[derive(Debug, Clone)]
pub(crate) struct NoteLinks {
    cover: Option<String>,
    links: Vec<String>,
}

/// อ่าน cover และลิงก์ของโน้ต `note` (ไม่เกิน [`MAX_LINKED_NOTE_BYTES`]) ไม่ได้ = `None`
fn read_note_links(assets: &AssetIndex, note: &Path, key: &str) -> Option<NoteLinks> {
    let file = open_inside(assets.root(), note).ok()?;
    let mut text = String::new();
    file.take(MAX_LINKED_NOTE_BYTES + 1)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() as u64 > MAX_LINKED_NOTE_BYTES {
        return None;
    }
    let (cover, links) = crate::dataset::note_property_and_links(&text, key);
    Some(NoteLinks { cover, links })
}

/// รูปของโน้ต `note` จาก cover (property `key`) หรือรูปแรกในเนื้อหา ไม่ตามลิงก์ต่อ
/// ชื่อใต้รูปและโฟลเดอร์ที่ใช้หาลิงก์สัมพัทธ์มาจาก `note` ซึ่งเป็น path ที่การ์ดลิงก์
fn linked_note_image(
    assets: &AssetIndex,
    note: &Path,
    key: &str,
    note_links: &NoteLinks,
) -> Option<CardImage> {
    // ลิงก์ในโน้ตนั้นสัมพัทธ์กับโฟลเดอร์ของโน้ตนั้น ไม่ใช่ของการ์ด
    let folder = note
        .strip_prefix(assets.root())
        .ok()
        .and_then(Path::parent)
        .map(|folder| folder.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let cover_image = note_links.cover.as_ref().and_then(|value| {
        match display_property_value(key, value, DisplayContext::preview()) {
            DisplayValue::Image { source } => {
                resolve_near(assets, &folder, &source, is_vault_rooted(value)).ok()
            }
            _ => None,
        }
    });
    // ลิงก์ในเนื้อหาโน้ตอ่านมาแยกกันอยู่แล้ว จึงลองทีละตัว ไม่ต่อเป็นชื่อเดียว
    let image = cover_image.or_else(|| {
        note_links
            .links
            .iter()
            .find_map(|link| link_image(assets, &folder, link))
    })?;
    let name = note.file_stem()?.to_string_lossy().into_owned();
    Some(CardImage {
        image,
        origin: CardImageOrigin::Linked { note: name },
    })
}

/// path ของโน้ต markdown ที่ลิงก์ `href` ชี้ใน vault (ลิงก์แบบ Obsidian ละนามสกุลได้)
/// หาจากโฟลเดอร์ `folder` ของการ์ดก่อน แล้วค่อยจากราก vault (ชื่อเปล่าหาตามชื่อทั้ง vault)
/// ลิงก์ที่ `rooted` (เขียนขึ้นต้นด้วย `/`) หาที่ path นั้นจากราก vault อย่างเดียว ไม่หาตามชื่อทั้ง vault
fn locate_note(assets: &AssetIndex, folder: &str, href: &str, rooted: bool) -> Option<PathBuf> {
    let href = match href.strip_prefix('/') {
        Some(from_root) if rooted => from_root,
        _ => href,
    };
    let is_note = |path: &Path| {
        path.extension().is_some_and(|extension| {
            NOTE_EXTENSIONS
                .iter()
                .any(|note| extension.eq_ignore_ascii_case(note))
        })
    };
    // ที่ใกล้โน้ตก่อน (ลองทุกนามสกุลที่นั่น) แล้วค่อยราก vault
    near_note(folder, href)
        .filter(|_| !rooted)
        .into_iter()
        .chain([href.to_owned()])
        .flat_map(|target| {
            if is_note(Path::new(&target)) {
                vec![target]
            } else {
                NOTE_EXTENSIONS
                    .iter()
                    .map(|extension| format!("{target}.{extension}"))
                    .collect()
            }
        })
        .find_map(|target| {
            let lookup = if rooted {
                Lookup::FromRoot
            } else {
                Lookup::Anywhere
            };
            assets
                .locate(&target, lookup)
                .ok()
                .filter(|path| is_note(path))
        })
}
