//! contract: ค่า embed/รูปใน property หาไฟล์จริงใน vault ได้แบบ Obsidian
//! (path สัมพัทธ์ก่อน แล้วค่อยหาตามชื่อไฟล์ โดยตื้นสุดชนะ) ไม่หลุดออกนอก vault
//! ทั้งทาง `..` และทาง symlink และไม่ส่งรูปที่ใหญ่เกินไปให้ถอดรหัส

use base_view::asset::{AssetError, AssetIndex, MAX_IMAGE_PIXELS};
use std::fs;
use std::path::{Path, PathBuf};

/// โฟลเดอร์ทดสอบ: `<tempdir>/vault` คือ vault และ `<tempdir>/outside.png` อยู่นอก vault
/// tempdir ตั้งชื่อไม่ซ้ำและลบทั้งหมดเองเมื่อจบเทสต์
struct Fixture(tempfile::TempDir);

impl Fixture {
    fn new() -> Self {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join("vault");
        fs::create_dir_all(root.join("attachments/deep")).unwrap();
        fs::write(root.join("attachments/cover.png"), png(2, 2)).unwrap();
        fs::write(root.join("attachments/deep/logo.png"), png(2, 2)).unwrap();
        fs::write(base.path().join("outside.png"), png(2, 2)).unwrap();
        Self(base)
    }

    fn root(&self) -> PathBuf {
        self.0.path().join("vault")
    }

    fn write(&self, relative: &str, bytes: &[u8]) {
        let path = self.root().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

/// หัวไฟล์ PNG ที่บอกขนาด `width`x`height` (พอให้อ่านขนาดได้โดยไม่ต้องถอดรหัสภาพ)
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    bytes
}

fn resolve(root: &Path, href: &str) -> Result<PathBuf, AssetError> {
    AssetIndex::new(root).resolve_image(href)
}

#[test]
fn relative_path_inside_vault_resolves() {
    let vault = Fixture::new();
    let root = vault.root();
    assert_eq!(
        resolve(&root, "attachments/cover.png"),
        Ok(root.join("attachments/cover.png"))
    );
}

#[test]
fn bare_file_name_is_found_anywhere_in_vault() {
    let vault = Fixture::new();
    let root = vault.root();
    assert_eq!(
        resolve(&root, "logo.png"),
        Ok(root.join("attachments/deep/logo.png"))
    );
}

#[test]
fn missing_file_is_not_found() {
    let vault = Fixture::new();
    assert_eq!(
        resolve(&vault.root(), "nope.png"),
        Err(AssetError::NotFound)
    );
}

// มีไฟล์จริงอยู่นอก vault: `..` และ path เต็มต้องถูกปฏิเสธ ไม่ใช่แค่หาไม่เจอ
#[test]
fn escape_by_parent_or_absolute_path_is_rejected() {
    let vault = Fixture::new();
    let root = vault.root();
    assert!(root.join("../outside.png").is_file());
    assert_eq!(
        resolve(&root, "../outside.png"),
        Err(AssetError::OutsideVault)
    );
    let absolute = vault.0.path().join("outside.png");
    assert_eq!(
        resolve(&root, absolute.to_str().unwrap()),
        Err(AssetError::OutsideVault)
    );
}

// symlink ในvault ที่ชี้ออกนอก vault (ทั้งไฟล์และโฟลเดอร์) ต้องไม่ถูกใช้
#[cfg(unix)]
#[test]
fn symlinks_leading_outside_the_vault_are_rejected() {
    let vault = Fixture::new();
    let root = vault.root();
    std::os::unix::fs::symlink(vault.0.path().join("outside.png"), root.join("leak.png")).unwrap();
    std::os::unix::fs::symlink(vault.0.path(), root.join("up")).unwrap();
    assert_eq!(resolve(&root, "leak.png"), Err(AssetError::OutsideVault));
    assert_eq!(
        resolve(&root, "up/outside.png"),
        Err(AssetError::OutsideVault)
    );
    // หาตามชื่อไฟล์ต้องไม่หยิบ symlink ด้วย
    std::os::unix::fs::symlink(
        vault.0.path().join("outside.png"),
        root.join("attachments/byname.png"),
    )
    .unwrap();
    assert_eq!(resolve(&root, "byname.png"), Err(AssetError::NotFound));
}

// หาตามชื่อไฟล์: ไฟล์ที่ตื้นกว่าชนะ แม้โฟลเดอร์ที่ลึกกว่าจะเรียงชื่อมาก่อน
// และสำเนาในโฟลเดอร์ซ่อน (.trash, .obsidian) ไม่บังไฟล์จริง
#[test]
fn bare_name_prefers_shallowest_and_skips_hidden_folders() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write("aaa/sub/pic.png", &png(2, 2));
    vault.write("zzz/pic.png", &png(2, 2));
    vault.write(".trash/cover2.png", &png(2, 2));
    vault.write("notes/cover2.png", &png(2, 2));
    assert_eq!(resolve(&root, "pic.png"), Ok(root.join("zzz/pic.png")));
    assert_eq!(
        resolve(&root, "cover2.png"),
        Ok(root.join("notes/cover2.png"))
    );
}

// รูปที่ขนาดจริงเกินเพดาน (เช่นไฟล์เล็กที่ประกาศ 20000x20000) ไม่ถูกส่งไปถอดรหัส
#[test]
fn oversized_image_is_rejected_before_decoding() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write("huge.png", &png(20_000, 20_000));
    const { assert!(20_000u64 * 20_000 > MAX_IMAGE_PIXELS) };
    assert_eq!(
        resolve(&root, "huge.png"),
        Err(AssetError::TooLarge {
            width: 20_000,
            height: 20_000
        })
    );
}

// รูป 2000x1000 ที่แสดงสูง 24 จุด: ต้องได้รูปย่อสูง 24 กว้าง 48 (สัดส่วนเดิม)
#[test]
fn preview_is_decoded_at_the_display_height() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("big.png");
    image::RgbaImage::from_pixel(2000, 1000, image::Rgba([255, 0, 0, 255]))
        .save(&path)
        .unwrap();
    let preview = base_view::asset::decode_preview(&path, 1000, 24).unwrap();
    assert_eq!(preview.dimensions(), (48, 24));
    // RgbaImage ต้องเป็น RGBA จริง: แดงคือ [255, 0, 0, 255] (การสลับเป็น BGRA เป็นงานของฝั่ง GPUI)
    assert_eq!(preview.get_pixel(0, 0).0, [255, 0, 0, 255]);
}

// รูปที่เล็กกว่าความสูงที่แสดงอยู่แล้วไม่ถูกขยาย
#[test]
fn small_preview_is_not_enlarged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("small.png");
    image::RgbaImage::from_pixel(10, 5, image::Rgba([0, 0, 255, 255]))
        .save(&path)
        .unwrap();
    let preview = base_view::asset::decode_preview(&path, 1000, 24).unwrap();
    assert_eq!(preview.dimensions(), (10, 5));
}

// รูปกว้างมากแต่เตี้ย (400x30) ในกรอบกว้าง 100 สูง 24: ต้องย่อให้พอดีทั้งกว้างและสูง
// ตามสัดส่วนเดิม ได้ 100x8 ไม่ใช่ย่อแค่ความสูงจนเหลือกว้าง 320
#[test]
fn wide_preview_fits_the_shown_width() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wide.png");
    image::RgbaImage::from_pixel(400, 30, image::Rgba([0, 255, 0, 255]))
        .save(&path)
        .unwrap();
    let preview = base_view::asset::decode_preview(&path, 100, 24).unwrap();
    assert_eq!(preview.dimensions(), (100, 8));
}

// ไฟล์ที่ไม่ใช่รูปจริงต้องได้ error บอกเหตุ ไม่ใช่ panic
#[test]
fn broken_preview_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken.png");
    std::fs::write(&path, b"not an image").unwrap();
    assert!(base_view::asset::decode_preview(&path, 1000, 24).is_err());
}

// decode_preview ตรวจขนาดจากหัวไฟล์เองก่อนถอดรหัส: ไฟล์ที่ประกาศ 20000x20000 ได้ TooLarge
// แม้ผู้เรียกไม่ผ่าน resolve_image หรือไฟล์ถูกเปลี่ยนหลังตรวจ (ไม่ใช่ถอดรหัสจนหน่วยความจำหมด)
#[test]
fn preview_rejects_oversized_image_before_decoding() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("huge.png");
    std::fs::write(&path, png(20_000, 20_000)).unwrap();
    assert_eq!(
        base_view::asset::decode_preview(&path, 1000, 24),
        Err(AssetError::TooLarge {
            width: 20_000,
            height: 20_000
        })
    );
}

// SVG ที่อ้างไฟล์ภายนอกด้วย href (path เต็มหรือ path สัมพัทธ์) ใช้ไม่ได้ เพราะตัววาด SVG
// จะไปอ่านไฟล์นั้นจากดิสก์โดยไม่ผ่านการกันนอก vault; อ้างภายในไฟล์ (`#id`) และ `data:` ใช้ได้
#[test]
fn svg_with_external_references_is_rejected() {
    let vault = Fixture::new();
    let root = vault.root();
    let outside = vault.0.path().join("outside.png");
    let absolute = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg"><image href="{}"/></svg>"#,
        outside.display()
    );
    vault.write("absolute.svg", absolute.as_bytes());
    vault.write(
        "relative.svg",
        br#"<svg xmlns:xlink="http://www.w3.org/1999/xlink"><image xlink:href = '../outside.png'/></svg>"#,
    );
    vault.write(
        "inline.svg",
        br##"<svg><defs><rect id="r"/></defs><use href="#r"/><image href="data:image/png;base64,AA=="/></svg>"##,
    );
    assert_eq!(
        resolve(&root, "absolute.svg"),
        Err(AssetError::ExternalReference)
    );
    assert_eq!(
        resolve(&root, "relative.svg"),
        Err(AssetError::ExternalReference)
    );
    assert_eq!(resolve(&root, "inline.svg"), Ok(root.join("inline.svg")));
}

// ตารางที่ช่อง cover อ้างรูป: หลังหารูปทั้งตารางไว้ล่วงหน้า ถึงลบไฟล์ออกจากดิสก์แล้ว
// การหาซ้ำ (ตอนวาดแต่ละ frame) ยังได้ path เดิมจาก cache คือไม่แตะดิสก์อีก
// ส่วนคอลัมน์ที่ตารางไม่แสดง (secret) ไม่ถูกหา
#[test]
fn table_images_are_resolved_before_drawing() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write("notes/hidden.png", &png(2, 2));
    let table = base_view::Table {
        columns: vec!["cover".into()],
        rows: vec![base_view::dataset::Row {
            path: "a.md".into(),
            cells: std::collections::BTreeMap::from([
                ("cover".to_owned(), "[[cover.png]]".to_owned()),
                ("secret".to_owned(), "[[hidden.png]]".to_owned()),
            ]),
        }],
    };
    let index = AssetIndex::new(&root);
    index.resolve_table_images(&table);
    fs::remove_file(root.join("attachments/cover.png")).unwrap();
    fs::remove_file(root.join("notes/hidden.png")).unwrap();
    assert_eq!(
        index.resolve_image("cover.png"),
        Ok(root.join("attachments/cover.png"))
    );
    // hidden.png ไม่ได้อยู่ใน cache จึงถูกหาใหม่จากดิสก์ตอนนี้ และไฟล์ถูกลบไปแล้ว
    assert!(index.resolve_image("hidden.png").is_err());
}
