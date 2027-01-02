//! ปลั๊กอินชุดไอคอน: ชุดหนึ่ง = โฟลเดอร์ที่มี `plugin.json` กับไฟล์ `<ชื่อ>.svg`
//!
//! core ปลั๊กอิน (ตัวอย่างของรูปแบบนี้) ฝังมากับแอป: Fluent Color, Fluent Emoji และ Fluent filled
//! ชุดที่ `plugin.json` มี `"color": true` วาดเป็นภาพสี ที่เหลือย้อมตามสีธีม
//! ชุดของผู้ใช้วางที่ `<โฟลเดอร์ชุดไอคอน>/<id>/`  ไอคอนอ้างด้วย id `<ชุด>:<ชื่อ>`

use std::borrow::Cow;
use std::path::Path;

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

/// ชุดไอคอนทั้งหมด: core ก่อน ตามด้วยชุดของผู้ใช้
///
/// # Arguments
///
/// * `user_dir` - โฟลเดอร์ชุดไอคอนของผู้ใช้
///
/// # Returns
///
/// ชุดที่มี `plugin.json` อ่านได้ (ชุดที่เสียถูกข้าม)
///
/// # Examples
///
/// ```
/// let packs = plugin::icons::packs("/no/such".as_ref());
/// assert!(packs[0].core && packs[0].color);
/// ```
pub fn packs(user_dir: &Path) -> Vec<IconPack> {
    let manifest = |id: String, core: bool, bytes: &[u8]| -> Option<IconPack> {
        let value = serde_json::from_slice::<serde_json::Value>(bytes).ok()?;
        Some(IconPack {
            id,
            name: value["name"].as_str()?.to_owned(),
            core,
            color: value["color"] == true,
        })
    };
    let mut all: Vec<IconPack> = CORE
        .iter()
        .filter_map(|(id, (get, _))| manifest((*id).to_owned(), true, &get("plugin.json")?.data))
        .collect();
    let mut user: Vec<IconPack> = std::fs::read_dir(user_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().into_string().ok()?;
            let bytes = std::fs::read(entry.path().join("plugin.json")).ok()?;
            (safe(&id) && core(&id).is_none()).then(|| manifest(id, false, &bytes))?
        })
        .collect();
    user.sort_by(|a, b| a.id.cmp(&b.id));
    all.append(&mut user);
    all
}

/// id ของไอคอนทั้งหมดจากทุกชุด
///
/// # Arguments
///
/// * `user_dir` - โฟลเดอร์ชุดไอคอนของผู้ใช้
///
/// # Returns
///
/// `<ชุด>:<ชื่อ>` เรียงตามชุดแล้วตามชื่อ
///
/// # Examples
///
/// ```
/// let ids = plugin::icons::ids("/no/such".as_ref());
/// assert!(ids.iter().any(|id| id == "fluent:rocket"));
/// assert!(ids.iter().any(|id| id == "emoji:fire") && ids[0].starts_with("color:"));
/// ```
pub fn ids(user_dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for pack in packs(user_dir) {
        let mut names: Vec<String> = if let Some((_, list)) = core(&pack.id) {
            list().into_iter().map(Cow::into_owned).collect()
        } else {
            std::fs::read_dir(user_dir.join(&pack.id))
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

/// เนื้อ SVG ของไอคอน
///
/// # Arguments
///
/// * `user_dir` - โฟลเดอร์ชุดไอคอนของผู้ใช้
/// * `id` - `<ชุด>:<ชื่อ>`
///
/// # Returns
///
/// `None` เมื่อ id ไม่ถูกรูปแบบ ไม่มีไอคอนนั้น หรือไฟล์ใหญ่เกินไป
///
/// # Examples
///
/// ```
/// let dir = "/no/such".as_ref();
/// assert!(plugin::icons::load(dir, "fluent:rocket").is_some());
/// assert!(plugin::icons::load(dir, "fluent:../secret").is_none());
/// ```
pub fn load(user_dir: &Path, id: &str) -> Option<Cow<'static, [u8]>> {
    let (pack, name) = id.split_once(':')?;
    if !safe(pack) || !safe(name) {
        return None;
    }
    let file = format!("{name}.svg");
    if let Some((get, _)) = core(pack) {
        return get(&file).map(|f| f.data);
    }
    let path = user_dir.join(pack).join(file);
    if std::fs::metadata(&path).ok()?.len() > MAX_BYTES {
        return None;
    }
    std::fs::read(path).ok().map(Cow::Owned)
}

#[cfg(test)]
mod tests {
    // ชุดของผู้ใช้: โฟลเดอร์ + plugin.json + svg ใช้ได้เหมือน core
    #[test]
    fn a_user_pack_is_listed_and_loaded() {
        let dir = std::env::temp_dir().join(format!("icon-pack-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("mine")).unwrap();
        std::fs::write(dir.join("mine/plugin.json"), r#"{"name":"Mine"}"#).unwrap();
        std::fs::write(dir.join("mine/dot.svg"), "<svg/>").unwrap();
        std::fs::write(dir.join("mine/Bad Name.svg"), "<svg/>").unwrap();
        let packs = super::packs(&dir);
        assert_eq!((packs.len(), packs[3].name.as_str()), (4, "Mine"));
        let ids = super::ids(&dir);
        assert!(ids.contains(&"mine:dot".to_owned()) && !ids.iter().any(|i| i.contains("Bad")));
        assert_eq!(super::load(&dir, "mine:dot").unwrap().as_ref(), b"<svg/>");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
