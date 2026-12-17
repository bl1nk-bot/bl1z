//! Execution probe for the offscreen GPUI path: renders one fixed plan and
//! fails (exit 1) if the resulting image is blank.
use base_gpui_thumbnail::{render_thumbnail, RenderColumn, RenderPlan, RenderRow, ThumbnailSize};
use std::collections::BTreeMap;

const BACKGROUND: [u8; 4] = [0x20, 0x24, 0x2b, 0xff];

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
    };

    let image = match render_thumbnail(&plan, ThumbnailSize::new(320, 180)) {
        Ok(image) => image,
        Err(error) => {
            eprintln!("headless render unavailable: {error:#}");
            std::process::exit(2);
        }
    };
    let drawn = image.pixels().filter(|pixel| pixel.0 != BACKGROUND).count();
    println!(
        "rendered {}x{}, {drawn} painted pixels",
        image.width(),
        image.height()
    );
    image.save("target/base-gpui-thumbnail-probe.png").unwrap();
    if drawn < 50 {
        eprintln!("render produced a blank image");
        std::process::exit(1);
    }
}
