//! ตาราง (read-only) — เส้นตาราง/หัวตาราง/สี ใช้ token จาก Theme
//!
//! ทุกสีมาจากธีม: `tokens.table_head`, `tokens.table`, `table_row_border`,
//! `foreground`, `muted_foreground` — ไม่มีสี hardcode

use crate::views::ViewModel;
use base_view::asset::{AssetIndex, VaultImage};
use base_view::dataset::Row;
use base_view::{
    display_property_value, infer_property_type, DisplayContext, DisplayValue, PropertyType,
    RowGroup,
};
use gpui::component::ActiveTheme;
use gpui::prelude::*;
use gpui::{div, img, px, uniform_list, AnyElement, App, Background, Hsla, SharedString};
use std::rc::Rc;

/// ความสูงหัวตาราง/แถว และ padding ของ cell
const HEAD_H: f32 = 34.0;
pub(crate) const ROW_H: f32 = 32.0;
const CELL_PX: f32 = 10.0;

/// หนึ่งบรรทัดของรายการที่ uniform_list วาด (ทุกบรรทัดสูง [`ROW_H`] เท่ากัน)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableLine {
    /// หัวกลุ่มที่ `index` ใน `groups`
    Group { index: usize },
    /// แถวที่ `index` ในกลุ่ม `group` (ไม่มีกลุ่ม = index ใน `table.rows`)
    Row { group: Option<usize>, index: usize },
    /// แถวสรุปท้ายตาราง
    Summary,
}

/// แผ่ตารางเป็นบรรทัดเรียงตามที่แสดง ให้ list ขอวาดเฉพาะช่วงที่มองเห็น
///
/// `groups` = `None` ไม่มี `groupBy` แสดงทุกแถวตรง ๆ; `Some` แสดงหัวกลุ่มตามด้วยแถวของกลุ่ม
/// (`Some` ที่ว่าง = groupOrder ซ่อนทุกกลุ่ม จึงไม่มีแถวให้แสดง)
pub fn table_lines(
    row_count: usize,
    groups: Option<&[RowGroup]>,
    has_summary: bool,
) -> Vec<TableLine> {
    let mut lines = Vec::new();
    match groups {
        None => lines.extend((0..row_count).map(|index| TableLine::Row { group: None, index })),
        Some(groups) => {
            for (group_index, group) in groups.iter().enumerate() {
                lines.push(TableLine::Group { index: group_index });
                lines.extend((0..group.rows.len()).map(|index| TableLine::Row {
                    group: Some(group_index),
                    index,
                }));
            }
        }
    }
    if has_summary {
        lines.push(TableLine::Summary);
    }
    lines
}

/// สีของตารางจากธีม (copy เข้า closure ของ list ได้)
#[derive(Clone, Copy)]
struct TableColors {
    head_bg: Background,
    head_fg: Hsla,
    row_bg: Background,
    row_hover: Hsla,
    line: Hsla,
    fg: Hsla,
    muted: Hsla,
}

impl TableColors {
    fn from(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            head_bg: theme.tokens.table_head.background,
            head_fg: theme.table_head_foreground,
            row_bg: theme.tokens.table.background,
            row_hover: theme.table_hover,
            line: theme.table_row_border,
            fg: theme.foreground,
            muted: theme.muted_foreground,
        }
    }
}

/// วาดตาราง: หัวตารางคงที่ ส่วนแถววาดด้วย uniform_list ซึ่งสร้าง element
/// เฉพาะบรรทัดที่มองเห็น (ตารางหมื่นแถวไม่สร้างหมื่น element ทุก frame)
pub fn render(model: Rc<ViewModel>, cx: &App) -> AnyElement {
    let colors = TableColors::from(cx);
    let header: Vec<AnyElement> = model
        .table
        .columns
        .iter()
        .map(|column| {
            let label = model
                .labels
                .iter()
                .find(|(key, _)| key == column)
                .map(|(_, label)| label.clone())
                .unwrap_or_else(|| column.clone());
            let kind = infer_property_type(
                column,
                model
                    .table
                    .rows
                    .iter()
                    .filter_map(|row| row.cells.get(column))
                    .map(String::as_str),
            );
            cell()
                .bg(colors.head_bg)
                .text_color(colors.head_fg)
                .text_size(px(crate::metrics::FONT_UI))
                .gap(px(6.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                // ไอคอนไม่หดเมื่อชื่อคอลัมน์ยาว; ชื่อที่ยาวเกินถูกตัดด้วย …
                .child(
                    crate::icons::in_app(icon_for(kind))
                        .size(px(12.))
                        .flex_shrink_0()
                        .text_color(colors.muted),
                )
                .child(div().min_w_0().truncate().child(SharedString::from(label)))
                .border_color(colors.line)
                .into_any_element()
        })
        .collect();

    let list_model = model.clone();
    let body = uniform_list(
        "table-body",
        model.lines.len(),
        move |range, _window, cx| {
            let colors = TableColors::from(cx);
            range
                .map(|position| render_line(&list_model, position, colors))
                .collect::<Vec<_>>()
        },
    )
    .flex_1();

    div()
        .flex()
        .flex_col()
        .size_full()
        .rounded(px(crate::metrics::RADIUS_SM))
        .border_1()
        .border_color(colors.line)
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_row()
                .flex_shrink_0()
                .h(px(HEAD_H))
                .border_b_1()
                .border_color(colors.line)
                .children(header),
        )
        .child(body)
        .into_any_element()
}

fn render_line(model: &ViewModel, position: usize, colors: TableColors) -> AnyElement {
    match model.lines[position] {
        TableLine::Group { index } => {
            let group = &model.groups[index];
            let title = if group.key.is_empty() {
                "—".to_owned()
            } else {
                group.key.clone()
            };
            div()
                .id(SharedString::from(format!("line-{position}")))
                .w_full()
                .flex()
                .items_center()
                .h(px(ROW_H))
                .px(px(CELL_PX))
                // ชื่อกลุ่มยาวต้องไม่ล้นทับบรรทัดข้างล่าง (สูงคงที่ ROW_H)
                .overflow_hidden()
                .whitespace_nowrap()
                .bg(colors.head_bg)
                .text_color(colors.head_fg)
                .text_size(px(crate::metrics::FONT_UI))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .border_b_1()
                .border_color(colors.line)
                .child(SharedString::from(format!(
                    "{title} ({})",
                    group.rows.len()
                )))
                .into_any_element()
        }
        TableLine::Row { group, index } => {
            let row = match group {
                Some(group) => &model.groups[group].rows[index],
                None => &model.table.rows[index],
            };
            render_row(model, row, position, colors)
        }
        TableLine::Summary => {
            let cells: Vec<AnyElement> = model
                .table
                .columns
                .iter()
                .map(|column| {
                    let value = model.summaries.get(column).cloned().unwrap_or_default();
                    cell()
                        .bg(colors.head_bg)
                        .text_color(colors.head_fg)
                        .border_color(colors.line)
                        .justify_end()
                        .child(SharedString::from(value))
                        .into_any_element()
                })
                .collect();
            div()
                .id(SharedString::from(format!("line-{position}")))
                .w_full()
                .flex()
                .flex_row()
                .h(px(ROW_H))
                .children(cells)
                .into_any_element()
        }
    }
}

fn render_row(model: &ViewModel, row: &Row, position: usize, colors: TableColors) -> AnyElement {
    let cells: Vec<AnyElement> = model
        .table
        .columns
        .iter()
        .map(|column| {
            let value = row.cells.get(column).cloned().unwrap_or_default();
            let empty = value.is_empty();
            let numeric = base_view::property_type::is_numeric_text(&value);
            let content: AnyElement = if empty {
                SharedString::from("—").into_any_element()
            } else {
                cell_content(column, value, model.assets.as_ref(), ROW_H - 8.0)
            };
            let row_hover = colors.row_hover;
            let mut el = cell()
                .bg(colors.row_bg)
                .hover(move |style| style.bg(row_hover))
                .text_color(if empty { colors.muted } else { colors.fg })
                .border_color(colors.line)
                .child(content);
            if numeric {
                el = el.justify_end();
            }
            el.into_any_element()
        })
        .collect();

    let row_hover = colors.row_hover;
    div()
        .id(SharedString::from(format!("line-{position}")))
        .w_full()
        .flex()
        .flex_row()
        .h(px(ROW_H))
        .border_b_1()
        .border_color(colors.line)
        .hover(move |style| style.bg(row_hover))
        .children(cells)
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

/// element ของช่องตาม [`cell_display`]; รูปสูง `image_h` (ตารางใช้ความสูงแถว การ์ดใช้ภาพหน้าการ์ด)
pub(crate) fn cell_content(
    column: &str,
    value: String,
    assets: Option<&AssetIndex>,
    image_h: f32,
) -> AnyElement {
    match cell_display(column, &value, assets) {
        CellContent::Image { image, source } => {
            // ไฟล์มีแต่ถอดรหัสไม่ได้ = แสดง path พร้อมเตือน ไม่ใช่ช่องว่าง
            let fallback = SharedString::from(format!("⚠ {source}"));
            // ย่อรูปก่อนให้ GPUI เก็บ: cache ถือแค่รูปเล็ก ไม่ถือรูปเต็มขนาดของทุกแถว
            img(crate::preview::source(image, image_h))
                .h(px(image_h))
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
    use super::{cell_display, table_lines, CellContent, TableLine};
    use base_view::asset::AssetIndex;
    use base_view::dataset::Row;
    use base_view::RowGroup;

    fn rows(count: usize) -> Vec<Row> {
        (0..count)
            .map(|i| Row {
                path: format!("n{i}.md"),
                cells: Default::default(),
            })
            .collect()
    }

    // ตาราง 10,000 แถว: ทุกแถวเป็นหนึ่งบรรทัดของ list ตามลำดับ (ไม่มีกลุ่ม)
    // ช่วงบรรทัด 100..130 จึงตรงกับแถวที่ 100 ถึง 129 พอดี (การวาดเฉพาะช่วงที่เห็น
    // ทำโดย uniform_list ของ GPUI ซึ่งรับช่วงบรรทัดนี้)
    #[test]
    fn each_row_is_one_line_so_a_line_range_maps_to_those_rows() {
        let lines = table_lines(10_000, None, false);
        assert_eq!(lines.len(), 10_000);
        let visible = &lines[100..130];
        assert_eq!(visible.len(), 30);
        assert_eq!(
            visible[0],
            TableLine::Row {
                group: None,
                index: 100
            }
        );
        assert_eq!(
            visible[29],
            TableLine::Row {
                group: None,
                index: 129
            }
        );
    }

    // มีกลุ่ม: หัวกลุ่มแทรกก่อนแถวของกลุ่มนั้นตามลำดับ และแถวสรุปอยู่ท้ายสุด
    #[test]
    fn groups_and_summary_become_lines_in_order() {
        let groups = vec![
            RowGroup {
                key: "doing".into(),
                rows: rows(2),
            },
            RowGroup {
                key: "done".into(),
                rows: rows(1),
            },
        ];
        assert_eq!(
            table_lines(3, Some(&groups), true),
            vec![
                TableLine::Group { index: 0 },
                TableLine::Row {
                    group: Some(0),
                    index: 0
                },
                TableLine::Row {
                    group: Some(0),
                    index: 1
                },
                TableLine::Group { index: 1 },
                TableLine::Row {
                    group: Some(1),
                    index: 0
                },
                TableLine::Summary,
            ]
        );
    }

    // จัดกลุ่มแล้วแต่ groupOrder ซ่อนทุกกลุ่ม: ไม่มีแถวให้แสดงเลย เหลือแค่แถวสรุป
    // (ต่างจากไม่มี groupBy ซึ่งแสดงทุกแถวตรง ๆ)
    #[test]
    fn grouped_table_with_every_group_hidden_shows_no_rows() {
        assert_eq!(table_lines(3, Some(&[]), true), vec![TableLine::Summary]);
    }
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
