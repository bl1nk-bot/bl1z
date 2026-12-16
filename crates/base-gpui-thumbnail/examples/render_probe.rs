use base_gpui_thumbnail::{render_thumbnail, RenderColumn, RenderPlan, RenderRow, ThumbnailSize};
use std::collections::BTreeMap;

fn main() {
    let mut cells = BTreeMap::new();
    cells.insert("title".to_owned(), "Embedded Base".to_owned());
    let plan = RenderPlan {
        view_name: "Thumbnail".to_owned(),
        columns: vec![RenderColumn {
            key: "title".to_owned(),
            label: "Title".to_owned(),
        }],
        rows: vec![RenderRow {
            path: "probe.md".to_owned(),
            cells,
        }],
    };

    match render_thumbnail(&plan, ThumbnailSize::new(320, 180)) {
        Ok(image) => {
            println!("rendered {}x{}", image.width(), image.height());
            image.save("target/base-gpui-thumbnail-probe.png").unwrap();
        }
        Err(error) => {
            eprintln!("headless render unavailable: {error:#}");
            std::process::exit(2);
        }
    }
}
