//! ปลั๊กอินชนิด `icons`: โฟลเดอร์ที่มี `plugin.yaml` (`kind: icons`) กับไฟล์ `<ชื่อ>.svg`
//!
//! core ปลั๊กอิน (ตัวอย่างของรูปแบบนี้) ฝังมากับแอป: Fluent Color, Fluent Emoji และ Fluent filled
//! ชุดที่ manifest มี `color: true` วาดเป็นภาพสี ที่เหลือย้อมตามสีธีม
//! ชุดของผู้ใช้ติดตั้ง เปิด ปิด ถอน ด้วยคำสั่งปลั๊กอินเดียวกับชนิดอื่น ไอคอนอ้างด้วย `<ชุด>:<ชื่อ>`

use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// core ปลั๊กอิน (MIT, © Microsoft)
#[derive(rust_embed::RustEmbed)]
#[folder = "assets/fluent-color"]
struct FluentColor;

#[derive(rust_embed::RustEmbed)]
#[folder = "assets/fluent-emoji"]
struct FluentEmoji;

#[derive(rust_embed::RustEmbed)]
#[folder = "assets/fluent-filled"]
struct FluentFilled;

type Files = (
    fn(&str) -> Option<rust_embed::EmbeddedFile>,
    fn() -> Vec<Cow<'static, str>>,
);

/// (id, ไฟล์ของชุด) เรียงตามที่ตัวเลือกไอคอนแสดง: ชุดสีก่อน
const CORE: &[(&str, Files)] = &[
    (
        "color",
        (FluentColor::get, || FluentColor::iter().collect()),
    ),
    (
        "emoji",
        (FluentEmoji::get, || FluentEmoji::iter().collect()),
    ),
    (
        "fluent",
        (FluentFilled::get, || FluentFilled::iter().collect()),
    ),
];

fn core(id: &str) -> Option<&'static Files> {
    CORE.iter().find(|(c, _)| *c == id).map(|(_, files)| files)
}

/// ไฟล์ SVG ของชุดผู้ใช้ใหญ่กว่านี้ไม่โหลด
const MAX_BYTES: u64 = 64 * 1024;

/// ชุดไอคอนหนึ่งชุด
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconPack {
    /// id ของชุด
    pub id: String,
    /// ชื่อที่แสดง
    pub name: String,
    /// `true` = core ปลั๊กอิน (มากับแอป)
    pub core: bool,
    /// `true` = ภาพมีสีของตัวเอง ห้ามย้อม
    pub color: bool,
}

/// id และชื่อไอคอนมาจากไฟล์ของผู้ใช้: ยอมเฉพาะอักขระที่ใช้เป็นชื่อไฟล์ได้อย่างปลอดภัย
fn safe(part: &str) -> bool {
    !part.is_empty()
        && part
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// ชุดของผู้ใช้ที่เปิดใช้อยู่: (id, โฟลเดอร์)
fn installed() -> Vec<(String, PathBuf)> {
    let Ok(state) = crate::formula::load_state() else {
        return Vec::new();
    };
    state
        .into_iter()
        .filter(|(_, entry)| entry.enabled)
        .filter_map(|(id, entry)| Some((id, Path::new(&entry.path).parent()?.to_path_buf())))
        .collect()
}

fn pack_of(id: &str, core_pack: bool, manifest: &[u8]) -> Option<IconPack> {
    let value: serde_yaml::Value = serde_yaml::from_slice(manifest).ok()?;
    (value["kind"].as_str() == Some("icons")).then(|| IconPack {
        id: id.to_owned(),
        name: value["name"].as_str().unwrap_or(id).to_owned(),
        core: core_pack,
        color: value["color"].as_bool() == Some(true),
    })
}

fn packs_from(user: &[(String, PathBuf)]) -> Vec<IconPack> {
    let mut all: Vec<IconPack> = CORE
        .iter()
        .filter_map(|(id, (get, _))| pack_of(id, true, &get("plugin.yaml")?.data))
        .collect();
    all.extend(user.iter().filter_map(|(id, dir)| {
        let manifest = std::fs::read(crate::formula::manifest_in(dir)).ok()?;
        (safe(id) && core(id).is_none()).then(|| pack_of(id, false, &manifest))?
    }));
    all
}

/// ชุดไอคอนทั้งหมด: core ก่อน ตามด้วยชุดของผู้ใช้ที่เปิดใช้อยู่
///
/// # Arguments
///
/// ไม่มี
///
/// # Returns
///
/// ชุดที่ manifest เป็น `kind: icons`
///
/// # Examples
///
/// ```
/// let packs = plugin::icons::packs();
/// assert!(packs[0].core && packs[0].color);
/// ```
pub fn packs() -> Vec<IconPack> {
    packs_from(&installed())
}

fn ids_from(user: &[(String, PathBuf)]) -> Vec<String> {
    let mut out = Vec::new();
    for pack in packs_from(user) {
        let mut names: Vec<String> = if let Some((_, list)) = core(&pack.id) {
            list().into_iter().map(Cow::into_owned).collect()
        } else {
            user.iter()
                .find(|(id, _)| *id == pack.id)
                .and_then(|(_, dir)| std::fs::read_dir(dir).ok())
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .collect()
        };
        names.sort();
        out.extend(
            names
                .iter()
                .filter_map(|n| n.strip_suffix(".svg"))
                .filter(|n| safe(n))
                .map(|n| format!("{}:{n}", pack.id)),
        );
    }
    out
}

/// id ของไอคอนทั้งหมดจากทุกชุด
///
/// # Arguments
///
/// ไม่มี
///
/// # Returns
///
/// `<ชุด>:<ชื่อ>` เรียงตามชุดแล้วตามชื่อ
///
/// # Examples
///
/// ```
/// let ids = plugin::icons::ids();
/// assert!(ids.iter().any(|id| id == "emoji:fire") && ids[0].starts_with("color:"));
/// ```
pub fn ids() -> Vec<String> {
    ids_from(&installed())
}

fn load_from(user: &[(String, PathBuf)], pack: &str, name: &str) -> Option<Cow<'static, [u8]>> {
    let path = &user.iter().find(|(id, _)| id == pack)?.1.join(name);
    if std::fs::metadata(path).ok()?.len() > MAX_BYTES {
        return None;
    }
    std::fs::read(path).ok().map(Cow::Owned)
}

/// เนื้อ SVG ของไอคอน
///
/// # Arguments
///
/// * `id` - `<ชุด>:<ชื่อ>`
///
/// # Returns
///
/// `None` เมื่อ id ไม่ถูกรูปแบบ ไม่มีไอคอนนั้น ชุดถูกปิด หรือไฟล์ใหญ่เกินไป
///
/// # Examples
///
/// ```
/// assert!(plugin::icons::load("color:heart").is_some());
/// assert!(plugin::icons::load("color:../secret").is_none());
/// ```
pub fn load(id: &str) -> Option<Cow<'static, [u8]>> {
    let (pack, name) = id.split_once(':')?;
    if !safe(pack) || !safe(name) {
        return None;
    }
    let file = format!("{name}.svg");
    match core(pack) {
        Some((get, _)) => get(&file).map(|f| f.data),
        None => load_from(&installed(), pack, &file),
    }
}

#[cfg(test)]
mod tests {
    // ชุดของผู้ใช้: โฟลเดอร์ + plugin.yaml + svg ใช้ได้เหมือน core; ชนิดอื่นไม่นับ
    #[test]
    fn a_user_pack_is_listed_and_loaded() {
        let dir = std::env::temp_dir().join(format!("icon-pack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plugin.yaml"), "kind: icons\nname: Mine\n").unwrap();
        std::fs::write(dir.join("dot.svg"), "<svg/>").unwrap();
        std::fs::write(dir.join("Bad Name.svg"), "<svg/>").unwrap();
        let user = [("mine".to_owned(), dir.clone())];
        let packs = super::packs_from(&user);
        assert_eq!((packs.len(), packs[3].name.as_str()), (4, "Mine"));
        let ids = super::ids_from(&user);
        assert!(ids.contains(&"mine:dot".to_owned()) && !ids.iter().any(|i| i.contains("Bad")));
        let svg = super::load_from(&user, "mine", "dot.svg").unwrap();
        assert_eq!(svg.as_ref(), b"<svg/>");
        std::fs::write(dir.join("plugin.yaml"), "name: Formula\n").unwrap();
        assert_eq!(super::packs_from(&user).len(), 3);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
