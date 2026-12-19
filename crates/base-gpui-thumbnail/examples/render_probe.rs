//! Execution probe ของเส้นทาง GPUI แบบ offscreen: render plan คงที่หนึ่งอัน
//! แล้ว exit 1 ถ้าภาพว่างหรือเป็นสีเดียว (รวมภาพดำล้วน)
use base_gpui_thumbnail::{
    is_renderer_unavailable, render_thumbnail, RenderColumn, RenderPlan, RenderRow, ThumbnailSize,
    BACKGROUND,
};
use std::collections::{BTreeMap, BTreeSet};

fn main() {
    let plan = RenderPlan {
        view_name: "Thumbnail".to_owned(),
        columns: vec![RenderColumn {
            key: "title".to_owned(),
            label: "Title".to_owned(),
        }],
        rows: vec![RenderRow {
            path: "probe.md".to_owned(),
            cells: BTreeMap::from([("title".to_owned(), "Embedded Base".to_owned())]),
        }],
        cell_errors: Vec::new(),
        total_rows: 1,
        asset_root: std::path::PathBuf::new(),
        layout: base_gpui_thumbnail::PlanLayout::Table,
    };

    let image = match render_thumbnail(&plan, ThumbnailSize::new(320, 180)) {
        Ok(image) => image,
        // exit 2 = agent ไม่มี headless renderer หรือ GPU adapter (ข้ามได้); error อื่น = fail
        Err(error) if is_renderer_unavailable(&error) => {
            eprintln!("headless render unavailable: {error:#}");
            std::process::exit(2);
        }
        Err(error) => {
            eprintln!("render failed: {error:#}");
            std::process::exit(1);
        }
    };
    let background = [
        (BACKGROUND >> 16) as u8,
        ((BACKGROUND >> 8) & 0xff) as u8,
        (BACKGROUND & 0xff) as u8,
        0xff,
    ];
    let drawn = image.pixels().filter(|pixel| pixel.0 != background).count();
    let colors: BTreeSet<[u8; 4]> = image.pixels().map(|pixel| pixel.0).collect();
    println!(
        "rendered {}x{}, {drawn} painted pixels, {} colors",
        image.width(),
        image.height(),
        colors.len()
    );
    // บันทึกในโฟลเดอร์ build จริง (CARGO_TARGET_DIR ถ้าตั้งไว้) ไม่ใช่ `target/` ตายตัว
    let out_dir = std::path::PathBuf::from(
        std::env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| "target".to_owned()),
    );
    let out_path = out_dir.join("base-gpui-thumbnail-probe.png");
    if let Err(error) = std::fs::create_dir_all(&out_dir).and_then(|()| {
        image
            .save(&out_path)
            .map_err(|error| std::io::Error::other(error.to_string()))
    }) {
        eprintln!("save probe image {} failed: {error}", out_path.display());
        std::process::exit(1);
    }
    println!("saved {}", out_path.display());
    if drawn < 50 || colors.len() < 2 {
        eprintln!("render produced a blank image");
        std::process::exit(1);
    }
}
