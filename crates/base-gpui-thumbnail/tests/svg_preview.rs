//! contract: SVG ในช่องตาราง/การ์ดถูกวาดในกรอบที่แสดง ไม่อ่านไฟล์อื่นจากดิสก์
//! (base-view หาและตรวจ SVG ส่วนการวาดเป็น pixel อยู่ที่ crate นี้)

use base_gpui_thumbnail::decode_preview;
use base_view::asset::AssetIndex;
use image::RgbaImage;
use std::fs;

/// SVG สี่เหลี่ยมแดงเต็มพื้นที่ ขนาด `side`x`side`
fn red_svg(side: u32) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{side}" height="{side}"><rect width="{side}" height="{side}" fill="red"/></svg>"#
    )
}

/// วาด `href` ใน vault `root` ให้พอดีกรอบ
fn draw(root: &std::path::Path, href: &str, width: u32, height: u32) -> RgbaImage {
    let found = AssetIndex::new(root).resolve_image(href).unwrap();
    decode_preview(&found, width, height).unwrap()
}

// SVG ที่ตั้งชื่อ .png ถูกวาดเป็น SVG เต็มกรอบตามสัดส่วนเดิม (สี่เหลี่ยมแดงทั้งรูป)
#[test]
fn svg_named_png_is_drawn_as_svg() {
    let vault = tempfile::tempdir().unwrap();
    fs::write(vault.path().join("icon.png"), red_svg(10)).unwrap();
    let drawn = draw(vault.path(), "icon.png", 100, 20);
    assert_eq!(drawn.dimensions(), (20, 20));
    assert_eq!(drawn.get_pixel(10, 10).0, [255, 0, 0, 255]);
}

// SVG ที่ประกาศขนาด 100000x100000 ถูกวาดในกรอบที่แสดง (24x24) ไม่ใช่ตามขนาดที่ประกาศ
#[test]
fn huge_svg_is_drawn_inside_the_box() {
    let vault = tempfile::tempdir().unwrap();
    fs::write(vault.path().join("huge.svg"), red_svg(100_000)).unwrap();
    assert_eq!(
        draw(vault.path(), "huge.svg", 100, 24).dimensions(),
        (24, 24)
    );
}

// ลิงก์ a href ใน SVG ไม่ขวางการวาด: ส่วนที่อยู่ในลิงก์ยังถูกวาด
#[test]
fn svg_with_a_hyperlink_is_drawn() {
    let vault = tempfile::tempdir().unwrap();
    fs::write(
        vault.path().join("linked.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><a href="https://example.org"><rect width="10" height="10" fill="red"/></a></svg>"#,
    )
    .unwrap();
    assert_eq!(
        draw(vault.path(), "linked.svg", 100, 10).get_pixel(5, 5).0,
        [255, 0, 0, 255]
    );
}

// SVG ซ้อนใน data: (ตัวสแกนอ่าน base64 ไม่ออก) ที่อ้างรูปนอก vault: ตัววาดไม่โหลดรูปนั้น
// พื้นที่ของรูปซ้อนจึงว่าง ไม่ใช่สีเขียวของรูปข้างนอก
#[test]
fn nested_svg_cannot_load_files_outside() {
    use base64::Engine;
    let base = tempfile::tempdir().unwrap();
    let root = base.path().join("vault");
    fs::create_dir_all(&root).unwrap();
    let outside = base.path().join("green.png");
    RgbaImage::from_pixel(4, 4, image::Rgba([0, 255, 0, 255]))
        .save(&outside)
        .unwrap();
    let inner = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="{}" width="10" height="10"/></svg>"#,
        outside.display()
    );
    let encoded = base64::engine::general_purpose::STANDARD.encode(inner);
    fs::write(
        root.join("nested.svg"),
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="data:image/svg+xml;base64,{encoded}" width="10" height="10"/></svg>"#
        ),
    )
    .unwrap();
    assert_eq!(
        draw(&root, "nested.svg", 100, 10).get_pixel(5, 5).0,
        [0, 0, 0, 0]
    );
}

// SVG แคบมาก (1x100 แดงเต็ม) ย่อใส่กรอบ 50x10: ความกว้างปัดขึ้นเป็น 1 pixel ได้ แต่ต้องย่อทั้งสองด้าน
// ด้วยอัตราเดียวกัน (0.1) จุดเดียวที่วาดจึงทึบราว 10% ไม่ใช่ยืดด้านกว้าง 10 เท่าจนทึบเต็ม
#[test]
fn narrow_svg_keeps_its_aspect_ratio() {
    let vault = tempfile::tempdir().unwrap();
    fs::write(
        vault.path().join("thin.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="100"><rect width="1" height="100" fill="red"/></svg>"#,
    )
    .unwrap();
    let drawn = draw(vault.path(), "thin.svg", 50, 10);
    assert_eq!(drawn.dimensions(), (1, 10));
    let alpha = drawn.get_pixel(0, 5).0[3];
    assert!(alpha < 64, "ยืดด้านกว้าง: alpha {alpha}");
}

// SVG ที่ฝังใน data: ผ่านการตรวจเดียวกับไฟล์ SVG: ชั้นในที่ใช้ตัวกรองที่วาดช้า (feMorphology)
// ไม่ถูกวาด พื้นที่ของรูปซ้อนจึงว่าง ไม่ใช่สีเขียวของรูปชั้นใน
#[test]
fn nested_svg_with_a_slow_filter_is_not_drawn() {
    use base64::Engine;
    let vault = tempfile::tempdir().unwrap();
    let inner = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><filter id="f"><feMorphology radius="1"/></filter><rect width="10" height="10" fill="lime" filter="url(#f)"/></svg>"#;
    let encoded = base64::engine::general_purpose::STANDARD.encode(inner);
    fs::write(
        vault.path().join("nested.svg"),
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="data:image/svg+xml;base64,{encoded}" width="10" height="10"/></svg>"#
        ),
    )
    .unwrap();
    assert_eq!(
        draw(vault.path(), "nested.svg", 100, 10).get_pixel(5, 5).0,
        [0, 0, 0, 0]
    );
}

// SVG ที่ฝังใน data: เป็นข้อมูล gzip (svgz) ไม่ถูกคลาย: ขนาดหลังคลายไม่มีเพดาน
// พื้นที่ของรูปซ้อนจึงว่าง ไม่ใช่สีเขียวของรูปชั้นใน
#[test]
fn gzip_nested_svg_is_not_expanded() {
    use base64::Engine;
    use std::io::Write;
    let vault = tempfile::tempdir().unwrap();
    let inner = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="lime"/></svg>"#;
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gzip.write_all(inner.as_bytes()).unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(gzip.finish().unwrap());
    fs::write(
        vault.path().join("nested.svg"),
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="data:image/svg+xml;base64,{encoded}" width="10" height="10"/></svg>"#
        ),
    )
    .unwrap();
    assert_eq!(
        draw(vault.path(), "nested.svg", 100, 10).get_pixel(5, 5).0,
        [0, 0, 0, 0]
    );
}
