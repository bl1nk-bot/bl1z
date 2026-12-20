//! ตาราง (read-only) — เส้นตาราง/หัวตาราง/สี ใช้ token จาก Theme
//!
//! ทุกสีมาจากธีม: `tokens.table_head`, `tokens.table`, `table_row_border`,
//! `foreground`, `muted_foreground` — ไม่มีสี hardcode

use base_view::asset::{AssetIndex, VaultImage};
use base_view::dataset::Row;
use base_view::{
    display_property_value, infer_property_type, DisplayContext, DisplayValue, PropertyType,
    RowGroup, Table,
};
use gpui::component::ActiveTheme;
use gpui::prelude::*;
use gpui::{div, img, px, AnyElement, App, SharedString};
use std::collections::BTreeMap;

/// ความสูงหัวตาราง/แถว และ padding ของ cell
const HEAD_H: f32 = 34.0;
const ROW_H: f32 = 32.0;
const CELL_PX: f32 = 10.0;

/// วาดตาราง: หัวตารางมี bg เฉพาะ, ทุก cell มีเส้นขวา, ทุกแถวมีเส้นล่าง
///
/// `groups` = `None` แสดงแถวตรง ๆ; `Some` แสดงหัวกลุ่มตาม `groupBy` (ว่าง = ไม่มีแถวให้แสดง)
/// `summaries` = แถวสรุปท้ายตาราง
pub fn render(
    table: &Table,
    assets: Option<&AssetIndex>,
    groups: Option<&[RowGroup]>,
    summaries: &BTreeMap<String, String>,
    labels: &[(String, String)],
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let head_bg = theme.tokens.table_head;
    let head_fg = theme.table_head_foreground;
    let row_bg = theme.tokens.table;
    let row_hover = theme.table_hover;
    let line = theme.table_row_border;
    let fg = theme.foreground;
    let muted = theme.muted_foreground;

    let header: Vec<AnyElement> = table
        .columns
        .iter()
        .map(|column| {
            let label = labels
                .iter()
                .find(|(key, _)| key == column)
                .map(|(_, label)| label.clone())
                .unwrap_or_else(|| column.clone());
            let kind = infer_property_type(
                column,
                table
                    .rows
                    .iter()
                    .filter_map(|row| row.cells.get(column))
                    .map(String::as_str),
            );
            cell()
                .bg(head_bg)
                .text_color(head_fg)
                .text_size(px(crate::metrics::FONT_UI))
                .gap(px(6.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                // ไอคอนไม่หดเมื่อชื่อคอลัมน์ยาว; ชื่อที่ยาวเกินถูกตัดด้วย …
                .child(
                    crate::icons::in_app(icon_for(kind))
                        .size(px(12.))
                        .flex_shrink_0()
                        .text_color(muted),
                )
                .child(div().min_w_0().truncate().child(SharedString::from(label)))
                .border_color(line)
                .into_any_element()
        })
        .collect();

    let render_row = |key: String, row: &Row| -> AnyElement {
        let cells: Vec<AnyElement> = table
            .columns
            .iter()
            .map(|column| {
                let value = row.cells.get(column).cloned().unwrap_or_default();
                let empty = value.is_empty();
                let numeric = base_view::property_type::is_numeric_text(&value);
                let content: AnyElement = if empty {
                    SharedString::from("—").into_any_element()
                } else {
                    cell_content(column, &value, assets)
                };
                let mut el = cell()
                    .bg(row_bg)
                    .hover(move |style| style.bg(row_hover))
                    .text_color(if empty { muted } else { fg })
                    .border_color(line)
                    .child(content);
                if numeric {
                    el = el.justify_end();
                }
                el.into_any_element()
            })
            .collect();

        div()
            .id(SharedString::from(key))
            .flex()
            .flex_row()
            .h(px(ROW_H))
            .border_b_1()
            .border_color(line)
            .hover(move |style| style.bg(row_hover))
            .children(cells)
            .into_any_element()
    };

    let mut rows: Vec<AnyElement> = Vec::new();
    match groups {
        None => {
            for (index, row) in table.rows.iter().enumerate() {
                rows.push(render_row(format!("row-{index}"), row));
            }
        }
        Some(groups) => {
            for (group_index, group) in groups.iter().enumerate() {
                let title = if group.key.is_empty() {
                    "—".to_owned()
                } else {
                    group.key.clone()
                };
                rows.push(
                    div()
                        .flex()
                        .items_center()
                        .h(px(ROW_H))
                        .px(px(CELL_PX))
                        // ชื่อกลุ่มยาวต้องไม่ล้นทับแถวข้างล่าง (สูงคงที่ ROW_H)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .bg(head_bg)
                        .text_color(head_fg)
                        .text_size(px(crate::metrics::FONT_UI))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .border_b_1()
                        .border_color(line)
                        .child(SharedString::from(format!(
                            "{title} ({})",
                            group.rows.len()
                        )))
                        .into_any_element(),
                );
                for (index, row) in group.rows.iter().enumerate() {
                    rows.push(render_row(format!("row-{group_index}-{index}"), row));
                }
            }
        }
    }
    if !summaries.is_empty() {
        let cells: Vec<AnyElement> = table
            .columns
            .iter()
            .map(|column| {
                let value = summaries.get(column).cloned().unwrap_or_default();
                cell()
                    .bg(head_bg)
                    .text_color(head_fg)
                    .border_color(line)
                    .justify_end()
                    .child(SharedString::from(value))
                    .into_any_element()
            })
            .collect();
        rows.push(
            div()
                .flex()
                .flex_row()
                .h(px(ROW_H))
                .children(cells)
                .into_any_element(),
        );
    }

    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(crate::metrics::RADIUS_SM))
        .border_1()
        .border_color(line)
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_row()
                .h(px(HEAD_H))
                .border_b_1()
                .border_color(line)
                .children(header),
        )
        .child(
            div()
                .id("table-body")
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .children(rows),
        )
        .into_any_element()
}

/// สิ่งที่ช่องหนึ่งแสดง ตัดสินจากค่าและไฟล์ใน vault (แยกจากการสร้าง element เพื่อทดสอบได้)
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CellContent {
    /// รูปที่หาเจอใน vault (`source` คือค่าที่อ้าง ใช้แสดงแทนเมื่อถอดรหัสไม่ได้)
    Image {
        image: VaultImage,
        source: String,
    },
    /// รูปที่ใช้ไม่ได้: แสดง path และเหตุผลให้เห็น ไม่ซ่อน
    Warning(String),
    /// ลิงก์ขีดเส้นใต้ (หลายลิงก์คั่นด้วย " · ")
    Link(String),
    Text(String),
}

/// ค่าในช่องตามนโยบายแสดงผลของ base-view: รูปเป็นรูป, ลิงก์ขีดเส้นใต้
pub(crate) fn cell_display(column: &str, value: &str, assets: Option<&AssetIndex>) -> CellContent {
    match display_property_value(column, value, DisplayContext::preview()) {
        DisplayValue::Image { source } => {
            let resolved = assets
                .map(|assets| assets.resolve_image(&source))
                .unwrap_or(Err(base_view::asset::AssetError::NotFound));
            match resolved {
                Ok(image) => CellContent::Image { image, source },
                Err(error) => CellContent::Warning(format!("⚠ {source}: {error}")),
            }
        }
        DisplayValue::UnderlinedUrl { label, .. } => CellContent::Link(label),
        DisplayValue::UnderlinedUrls { urls } => CellContent::Link(urls.join(" · ")),
        DisplayValue::Text(text) | DisplayValue::Source(text) => CellContent::Text(text),
    }
}

fn cell_content(column: &str, value: &str, assets: Option<&AssetIndex>) -> AnyElement {
    match cell_display(column, value, assets) {
        CellContent::Image { image, source } => {
            // ไฟล์มีแต่ถอดรหัสไม่ได้ = แสดง path พร้อมเตือน ไม่ใช่ช่องว่าง
            let fallback = SharedString::from(format!("⚠ {source}"));
            // ย่อรูปก่อนให้ GPUI เก็บ: cache ถือแค่รูปเล็ก ไม่ถือรูปเต็มขนาดของทุกแถว
            img(crate::preview::source(image, ROW_H - 8.0))
                .h(px(ROW_H - 8.0))
                .rounded(px(crate::metrics::RADIUS_SM))
                .with_fallback(move || fallback.clone().into_any_element())
                .into_any_element()
        }
        CellContent::Warning(text) | CellContent::Text(text) => {
            SharedString::from(text).into_any_element()
        }
        CellContent::Link(label) => div()
            .underline()
            .child(SharedString::from(label))
            .into_any_element(),
    }
}

/// ไอคอนประจำชนิด property
fn icon_for(kind: PropertyType) -> crate::icons::AppIcon {
    use crate::icons::AppIcon;
    match kind {
        PropertyType::Text => AppIcon::TextProperty,
        PropertyType::Number => AppIcon::NumberProperty,
        PropertyType::Date => AppIcon::Calendar,
        PropertyType::List => AppIcon::ListProperty,
        PropertyType::MultiSelect => AppIcon::MultiSelectProperty,
        PropertyType::Formula => AppIcon::FormulaProperty,
        PropertyType::File => AppIcon::Document,
        PropertyType::Link => AppIcon::LinkProperty,
        PropertyType::Email => AppIcon::MailProperty,
    }
}

fn cell() -> gpui::Div {
    div()
        .flex()
        .items_center()
        .flex_1()
        .min_w_0()
        .h_full()
        .px(px(CELL_PX))
        .border_r_1()
        .text_size(px(crate::metrics::FONT_CONTENT))
        .overflow_hidden()
}

#[cfg(test)]
mod tests {
    use super::*;

    // vault ที่มีรูป cover.png: ช่องที่อ้างรูปที่มีได้รูปพร้อม path, รูปที่ไม่มีได้ข้อความเตือน
    // พร้อมเหตุผล, ลิงก์ note ได้ลิงก์, ลิงก์หลายตัวได้ลิงก์คั่น " · ", ข้อความธรรมดาได้ข้อความ
    #[test]
    fn cells_show_images_links_and_warnings_by_value() {
        let vault = tempfile::tempdir().unwrap();
        let png = image::RgbaImage::new(2, 2);
        png.save(vault.path().join("cover.png")).unwrap();
        let assets = AssetIndex::new(vault.path());
        assert_eq!(
            cell_display("cover", "[[cover.png]]", Some(&assets)),
            CellContent::Image {
                image: assets.resolve_image("cover.png").unwrap(),
                source: "cover.png".into(),
            }
        );
        match cell_display("cover", "[[cover.png]]", Some(&assets)) {
            CellContent::Image { image, .. } => {
                assert_eq!(image.path(), vault.path().join("cover.png"))
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            cell_display("cover", "[[gone.png]]", Some(&assets)),
            CellContent::Warning("⚠ gone.png: ไม่พบไฟล์ใน vault".into())
        );
        assert_eq!(
            cell_display("related", "[[notes/a]]", Some(&assets)),
            CellContent::Link("notes/a".into())
        );
        assert_eq!(
            cell_display("file.outlinks", "notes/a, notes/b", Some(&assets)),
            CellContent::Link("notes/a · notes/b".into())
        );
        assert_eq!(
            cell_display("title", "Plain", Some(&assets)),
            CellContent::Text("Plain".into())
        );
    }
}
