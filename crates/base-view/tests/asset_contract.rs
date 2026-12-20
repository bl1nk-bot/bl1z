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
    AssetIndex::new(root)
        .resolve_image(href)
        .map(|image| image.path().to_path_buf())
}

/// รูปย่อของ `href` ผ่านทางเดียวที่แอปใช้: หาใน vault แล้วถอดรหัสจากไฟล์ที่หาเจอ
fn preview(
    root: &Path,
    href: &str,
    width: u32,
    height: u32,
) -> Result<image::RgbaImage, AssetError> {
    AssetIndex::new(root)
        .resolve_image(href)?
        .decode_preview(width, height)
}

/// SVG สี่เหลี่ยมแดงเต็มพื้นที่ ขนาด `side`x`side`
fn red_svg(side: u32) -> Vec<u8> {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{side}" height="{side}"><rect width="{side}" height="{side}" fill="red"/></svg>"#
    )
    .into_bytes()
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
    let vault = Fixture::new();
    image::RgbaImage::from_pixel(2000, 1000, image::Rgba([255, 0, 0, 255]))
        .save(vault.root().join("big.png"))
        .unwrap();
    let preview = preview(&vault.root(), "big.png", 1000, 24).unwrap();
    assert_eq!(preview.dimensions(), (48, 24));
    // RgbaImage ต้องเป็น RGBA จริง: แดงคือ [255, 0, 0, 255] (การสลับเป็น BGRA เป็นงานของฝั่ง GPUI)
    assert_eq!(preview.get_pixel(0, 0).0, [255, 0, 0, 255]);
}

// รูปที่เล็กกว่าความสูงที่แสดงอยู่แล้วไม่ถูกขยาย
#[test]
fn small_preview_is_not_enlarged() {
    let vault = Fixture::new();
    image::RgbaImage::from_pixel(10, 5, image::Rgba([0, 0, 255, 255]))
        .save(vault.root().join("small.png"))
        .unwrap();
    let preview = preview(&vault.root(), "small.png", 1000, 24).unwrap();
    assert_eq!(preview.dimensions(), (10, 5));
}

// รูปกว้างมากแต่เตี้ย (400x30) ในกรอบกว้าง 100 สูง 24: ต้องย่อให้พอดีทั้งกว้างและสูง
// ตามสัดส่วนเดิม ได้ 100x8 ไม่ใช่ย่อแค่ความสูงจนเหลือกว้าง 320
#[test]
fn wide_preview_fits_the_shown_width() {
    let vault = Fixture::new();
    image::RgbaImage::from_pixel(400, 30, image::Rgba([0, 255, 0, 255]))
        .save(vault.root().join("wide.png"))
        .unwrap();
    let preview = preview(&vault.root(), "wide.png", 100, 24).unwrap();
    assert_eq!(preview.dimensions(), (100, 8));
}

// ไฟล์ที่ไม่ใช่รูปจริงต้องได้ error บอกเหตุ ไม่ใช่ panic
#[test]
fn broken_preview_is_an_error() {
    let vault = Fixture::new();
    vault.write("broken.png", b"not an image");
    assert!(preview(&vault.root(), "broken.png", 1000, 24).is_err());
}

// decode_preview ตรวจขนาดจากหัวไฟล์เองก่อนถอดรหัส: ไฟล์ที่ผ่านตอนหา แล้วถูกเขียนทับ
// เป็นหัวไฟล์ที่ประกาศ 20000x20000 ได้ TooLarge (ไม่ใช่ถอดรหัสจนหน่วยความจำหมด)
#[test]
fn preview_rejects_oversized_image_before_decoding() {
    let vault = Fixture::new();
    let found = AssetIndex::new(vault.root())
        .resolve_image("cover.png")
        .unwrap();
    vault.write("attachments/cover.png", &png(20_000, 20_000));
    assert_eq!(
        found.decode_preview(1000, 24),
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
        index
            .resolve_image("cover.png")
            .map(|image| image.path().to_path_buf()),
        Ok(root.join("attachments/cover.png"))
    );
    // hidden.png ไม่ได้อยู่ใน cache จึงถูกหาใหม่จากดิสก์ตอนนี้ และไฟล์ถูกลบไปแล้ว
    assert!(index.resolve_image("hidden.png").is_err());
}

// ชนิดรูปดูจากเนื้อไฟล์ ไม่ใช่นามสกุล: PNG ที่ตั้งชื่อ .svg ถอดเป็น PNG (ย่อตามกรอบ)
// และ SVG ที่ตั้งชื่อ .png วาดเป็น SVG เต็มกรอบ (สี่เหลี่ยมแดงทั้งรูป)
#[test]
fn image_kind_comes_from_the_bytes_not_the_name() {
    let vault = Fixture::new();
    let root = vault.root();
    image::RgbaImage::from_pixel(40, 20, image::Rgba([0, 0, 255, 255]))
        .save_with_format(root.join("cover.svg"), image::ImageFormat::Png)
        .unwrap();
    assert_eq!(
        preview(&root, "cover.svg", 100, 10).unwrap().dimensions(),
        (20, 10)
    );
    vault.write("icon.png", &red_svg(10));
    let drawn = preview(&root, "icon.png", 100, 20).unwrap();
    assert_eq!(drawn.dimensions(), (20, 20));
    assert_eq!(drawn.get_pixel(10, 10).0, [255, 0, 0, 255]);
}

// SVG ที่ประกาศขนาด 100000x100000 ถูกวาดในกรอบที่แสดง (24x24) ไม่ใช่ตามขนาดที่ประกาศ
#[test]
fn huge_svg_is_drawn_inside_the_box() {
    let vault = Fixture::new();
    vault.write("huge.svg", &red_svg(100_000));
    assert_eq!(
        preview(&vault.root(), "huge.svg", 100, 24)
            .unwrap()
            .dimensions(),
        (24, 24)
    );
}

// ไฟล์เดิมที่ไม่เปลี่ยนได้รุ่นเดิม (ใช้รูปย่อใน cache ต่อได้) ส่วนไฟล์ที่ถูกเขียนทับได้รุ่นใหม่
// (key ของ cache รูปย่อต่างจากเดิม จึงไม่แสดงรูปเก่าค้าง)
#[test]
fn replaced_file_gets_a_new_version() {
    let vault = Fixture::new();
    let root = vault.root();
    let first = AssetIndex::new(&root).resolve_image("cover.png").unwrap();
    let again = AssetIndex::new(&root).resolve_image("cover.png").unwrap();
    assert_eq!(first, again);
    // ขนาดไฟล์ต่างจากเดิมหนึ่ง byte: รุ่นต้องเปลี่ยนแม้เวลาแก้ไขของระบบไฟล์จะหยาบ
    let mut bytes = png(2, 2);
    bytes.push(0);
    vault.write("attachments/cover.png", &bytes);
    let replaced = AssetIndex::new(&root).resolve_image("cover.png").unwrap();
    assert_ne!(first, replaced);
}

// ไฟล์ที่หาเจอใน vault แล้วถูกสลับเป็น symlink ชี้รูปนอก vault ก่อนถอดรหัส:
// ตอนถอดรหัสต้องปฏิเสธ ไม่อ่านรูปข้างนอก (ตรวจที่ไฟล์ที่เปิดจริง ไม่ใช่ผลตรวจครั้งก่อน)
#[cfg(unix)]
#[test]
fn file_swapped_for_a_link_outside_is_not_decoded() {
    let vault = Fixture::new();
    let root = vault.root();
    let outside = vault.0.path().join("real-outside.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 255, 0, 255]))
        .save(&outside)
        .unwrap();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]))
        .save(root.join("swap.png"))
        .unwrap();
    let found = AssetIndex::new(&root).resolve_image("swap.png").unwrap();
    fs::remove_file(root.join("swap.png")).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("swap.png")).unwrap();
    assert_eq!(found.decode_preview(100, 24), Err(AssetError::OutsideVault));
}

// ลิงก์ <a href="https://..."> ใน SVG เป็นแค่ลิงก์ ตัววาดไม่โหลดอะไร จึงต้องไม่ทำให้ SVG ถูกปฏิเสธ
// ส่วน <image>/<feImage> ที่อ้างไฟล์ภายนอกยังถูกปฏิเสธเหมือนเดิม
#[test]
fn svg_hyperlinks_are_not_external_references() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write(
        "linked.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><a href="https://example.org"><rect width="10" height="10" fill="red"/></a></svg>"#,
    );
    vault.write(
        "filter.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg"><filter id="f"><feImage href="../outside.png"/></filter></svg>"#,
    );
    let drawn = preview(&root, "linked.svg", 100, 10).unwrap();
    assert_eq!(drawn.get_pixel(5, 5).0, [255, 0, 0, 255]);
    assert_eq!(
        resolve(&root, "filter.svg"),
        Err(AssetError::ExternalReference)
    );
}

// SVG ซ้อนใน data: (ตัวสแกนอ่าน base64 ไม่ออก) ที่อ้างรูปนอก vault: ตัววาดไม่โหลดรูปนั้น
// พื้นที่ของรูปซ้อนจึงว่าง ไม่ใช่สีเขียวของรูปข้างนอก
#[test]
fn nested_svg_cannot_load_files_outside() {
    use base64::Engine;
    let vault = Fixture::new();
    let root = vault.root();
    let outside = vault.0.path().join("green.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 255, 0, 255]))
        .save(&outside)
        .unwrap();
    let inner = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="{}" width="10" height="10"/></svg>"#,
        outside.display()
    );
    let encoded = base64::engine::general_purpose::STANDARD.encode(inner);
    vault.write(
        "nested.svg",
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="data:image/svg+xml;base64,{encoded}" width="10" height="10"/></svg>"#
        )
        .as_bytes(),
    );
    let drawn = preview(&root, "nested.svg", 100, 10).unwrap();
    assert_ne!(drawn.get_pixel(5, 5).0, [0, 255, 0, 255]);
}
