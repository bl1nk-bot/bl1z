//! รูปหน้าการ์ดของแถวหนึ่ง (ไม่ผูก GPUI)
//!
//! ตารางไม่แสดงรูป รูปแสดงที่การ์ด โดยหาจาก 3 ที่ตามลำดับ
//! 1. property cover ของวิว (`image:` ของวิว cards) ที่ชี้รูป
//! 2. ถ้า cover เป็นลิงก์ไปโน้ตอื่น (เช่นโน้ตในตารางอื่น): รูปของโน้ตนั้น อ่านอย่างเดียว
//!    คือ cover ของโน้ตนั้น (property ชื่อเดียวกัน) หรือรูปแรกในเนื้อหาของโน้ตนั้น ตามลิงก์ชั้นเดียว
//! 3. รูปแรกที่ลิงก์หรือฝังในเนื้อหาของโน้ตเอง
//!
//! ทุกไฟล์ (รูปและโน้ตที่ลิงก์มา) ผ่านตัวหาของ vault: ไม่ออกนอก vault ทั้งทาง `..` path เต็ม และ symlink

use crate::asset::{open_inside, AssetError, AssetIndex, VaultImage};
use crate::property_display::{image_targets, split_link_list};
use crate::{display_property_value, DisplayContext, DisplayValue};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

/// ขนาดสูงสุดของโน้ตที่ลิงก์มาที่อ่าน (byte) โน้ตที่ยาวกว่าไม่ใช้หารูป
const MAX_LINKED_NOTE_BYTES: u64 = 4 * 1024 * 1024;

/// ที่มาของรูปหน้าการ์ด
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardImage {
    pub image: VaultImage,
    pub origin: CardImageOrigin,
}

/// สิ่งที่แสดงที่หน้าการ์ด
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
/// * `assets` - ตัวหารูปของ vault (ผลการหารูปเก็บใน cache ของตัวนี้)
/// * `cells` - ค่าของแถว (ต้องมี `file.embeds` / `file.outlinks` จากตัวโหลดตาราง เพื่อหารูปในเนื้อหา)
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
    let cover_value = cover.and_then(|key| Some((key, cells.get(key)?)));
    if let Some((key, value)) = cover_value.filter(|(_, value)| !value.trim().is_empty()) {
        let linked = match display_property_value(key, value, DisplayContext::preview()) {
            DisplayValue::Image { source } => {
                return Some(match assets.resolve_image(&source) {
                    Ok(image) => CardCover::Image(CardImage {
                        image,
                        origin: CardImageOrigin::Cover,
                    }),
                    Err(error) => CardCover::Broken { source, error },
                });
            }
            DisplayValue::UnderlinedUrl { href, .. } => vec![href],
            DisplayValue::UnderlinedUrls { urls } => urls,
            DisplayValue::Text(_) | DisplayValue::Source(_) => Vec::new(),
        };
        if let Some(found) = linked
            .iter()
            .find_map(|href| linked_note_image(assets, href, key))
        {
            return Some(CardCover::Image(found));
        }
    }
    let content = ["file.embeds", "file.outlinks"]
        .iter()
        .filter_map(|key| cells.get(*key))
        .flat_map(|value| split_link_list(value))
        .collect::<Vec<_>>();
    first_image(assets, content.iter().map(String::as_str)).map(|image| {
        CardCover::Image(CardImage {
            image,
            origin: CardImageOrigin::Content,
        })
    })
}

/// รูปแรกใน `targets` ที่หาเจอใน vault และใช้ได้
fn first_image<'a>(
    assets: &AssetIndex,
    targets: impl IntoIterator<Item = &'a str>,
) -> Option<VaultImage> {
    image_targets(targets)
        .iter()
        .find_map(|href| assets.resolve_image(href).ok())
}

/// รูปของโน้ตที่ `href` ชี้: cover (property `key`) ของโน้ตนั้น หรือรูปแรกในเนื้อหา ไม่ตามลิงก์ต่อ
fn linked_note_image(assets: &AssetIndex, href: &str, key: &str) -> Option<CardImage> {
    let path = locate_note(assets, href)?;
    let file = open_inside(assets.root(), &path).ok()?;
    let mut text = String::new();
    file.take(MAX_LINKED_NOTE_BYTES + 1)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() as u64 > MAX_LINKED_NOTE_BYTES {
        return None;
    }
    let (cover, links) = crate::dataset::note_property_and_links(&text, key);
    let cover_image = cover.and_then(|value| {
        match display_property_value(key, &value, DisplayContext::preview()) {
            DisplayValue::Image { source } => assets.resolve_image(&source).ok(),
            _ => None,
        }
    });
    let image = cover_image.or_else(|| first_image(assets, links.iter().map(String::as_str)))?;
    let note = path.file_stem()?.to_string_lossy().into_owned();
    Some(CardImage {
        image,
        origin: CardImageOrigin::Linked { note },
    })
}

/// path ของโน้ต markdown ที่ลิงก์ `href` ชี้ใน vault (ลิงก์แบบ Obsidian ละ `.md` ได้)
fn locate_note(assets: &AssetIndex, href: &str) -> Option<std::path::PathBuf> {
    let is_note = |path: &Path| {
        path.extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
    };
    if is_note(Path::new(href)) {
        return assets.locate(href).ok();
    }
    assets
        .locate(&format!("{href}.md"))
        .ok()
        .filter(|path| is_note(path))
}
