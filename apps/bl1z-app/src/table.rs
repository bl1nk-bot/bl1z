//! ตาราง (read-only) — เส้นตาราง/หัวตาราง/สี ใช้ token จาก Theme
//!
//! ทุกสีมาจากธีม: `tokens.table_head`, `tokens.table`, `table_row_border`,
//! `foreground`, `muted_foreground` — ไม่มีสี hardcode

use crate::palette::Palette;
use crate::views::ViewModel;
use base_view::asset::{AssetIndex, VaultImage};
use base_view::dataset::Row;
use base_view::layout;
use base_view::{
    display_property_value, infer_property_type, DisplayContext, DisplayValue, PropertyType,
    RowGroup,
};
use gpui::component::WindowExt;
use gpui::prelude::*;
use gpui::{div, img, px, uniform_list, AnyElement, App, SharedString, Window};
use std::rc::Rc;

/// การกระทำเมื่อคลิกช่องที่มีลิงก์หรือรูป
enum Click {
    Url(String),
    Picture(VaultImage),
}

/// ความสูงหัวตาราง/แถว และ padding ของ cell
pub(crate) const HEAD_H: f32 = 34.0;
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

/// เรียกเมื่อคลิกหัวคอลัมน์สูตร พร้อมชื่อสูตร
pub type OnFormula = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// วาดตาราง: หัวตารางคงที่ ส่วนแถววาดด้วย uniform_list ซึ่งสร้าง element
/// เฉพาะบรรทัดที่มองเห็น (ตารางหมื่นแถวไม่สร้างหมื่น element ทุก frame)
pub fn render(model: Rc<ViewModel>, on_formula: OnFormula, cx: &App) -> AnyElement {
    let colors = Palette::from(cx);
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
            let head = cell()
                .bg(colors.table_head)
                .text_color(colors.table_head_text)
                .text_size(px(crate::metrics::FONT_UI))
                .gap(px(6.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                // ไอคอนไม่หดเมื่อชื่อคอลัมน์ยาว; ชื่อที่ยาวเกินถูกตัดด้วย …
                .child(
                    crate::icons::in_app(
                        icon_for(kind),
                        crate::icons::IconState::Idle,
                        crate::settings::IconStyleSetting::Auto,
                    )
                    .size(px(12.))
                    .flex_shrink_0()
                    .text_color(colors.muted),
                )
                .child(div().min_w_0().truncate().child(SharedString::from(label)))
                .border_color(colors.table_line);
            let formula = column
                .strip_prefix("formula.")
                .filter(|_| model.base_path.is_some());
            match formula {
                Some(name) => {
                    let name = name.to_owned();
                    let on_formula = on_formula.clone();
                    head.id(SharedString::from(format!("head-{column}")))
                        .cursor_pointer()
                        .on_click(move |_, window, cx| on_formula(&name, window, cx))
                        .into_any_element()
                }
                None => head.into_any_element(),
            }
        })
        .collect();

    let list_model = model.clone();
    let body = uniform_list(
        "table-body",
        model.lines.len(),
        move |range, _window, cx| {
            let colors = Palette::from(cx);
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
        .border_color(colors.table_line)
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_row()
                .flex_shrink_0()
                .h(px(HEAD_H))
                .border_b_1()
                .border_color(colors.table_line)
                .children(header),
        )
        .child(body)
        .into_any_element()
}

fn render_line(model: &ViewModel, position: usize, colors: Palette) -> AnyElement {
    match model.lines[position] {
        TableLine::Group { index } => {
            let group = &model.groups[index];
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
                .bg(colors.table_head)
                .text_color(colors.table_head_text)
                .text_size(px(crate::metrics::FONT_UI))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .border_b_1()
                .border_color(colors.table_line)
                .child(SharedString::from(layout::group_title(
                    &group.key,
                    group.rows.len(),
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
                        .bg(colors.table_head)
                        .text_color(colors.table_head_text)
                        .border_color(colors.table_line)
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

fn render_row(model: &ViewModel, row: &Row, position: usize, colors: Palette) -> AnyElement {
    let cells: Vec<AnyElement> = model
        .table
        .columns
        .iter()
        .enumerate()
        .map(|(ci, column)| {
            let value = row
                .cells
                .get(column)
                .map(String::as_str)
                .unwrap_or_default();
            let empty = value.is_empty();
            let numeric = base_view::property_type::is_numeric_text(value);
            let content: AnyElement = if empty {
                SharedString::from(layout::EMPTY_VALUE).into_any_element()
            } else {
                cell_content(column, value, model.assets.as_ref())
            };
            let row_hover = colors.table_hover;
            let mut el = cell()
                .bg(colors.table_row)
                .hover(move |style| style.bg(row_hover))
                .text_color(if empty { colors.muted } else { colors.text })
                .border_color(colors.table_line)
                .child(content);
            if numeric {
                el = el.justify_end();
            }
            // ลิงก์เปิดในเบราว์เซอร์ของระบบ, รูปเปิดในไดอะล็อก
            let click = if empty {
                None
            } else {
                match display_property_value(column, value, DisplayContext::preview()) {
                    DisplayValue::UnderlinedUrl { href, .. } => Some(Click::Url(href)),
                    DisplayValue::Image { source } => model
                        .assets
                        .as_ref()
                        .and_then(|assets| assets.resolve_shown_image(value, &source).ok())
                        .map(Click::Picture),
                    _ => None,
                }
            };
            let id = SharedString::from(format!("cell-{position}-{ci}"));
            let (width, height, cover) = (model.card_width, model.image_height, model.image_cover);
            match click {
                Some(Click::Url(href)) => el
                    .id(id)
                    .cursor_pointer()
                    .on_click(move |_, _, cx| cx.open_url(&href))
                    .into_any_element(),
                Some(Click::Picture(image)) => el
                    .id(id)
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        let title = SharedString::from(
                            image
                                .path()
                                .file_name()
                                .map(|name| name.to_string_lossy().into_owned())
                                .unwrap_or_default(),
                        );
                        let image = image.clone();
                        window.open_dialog(cx, move |dialog, window, _| {
                            let image = image.clone();
                            // ไม่กว้างเกินหน้าต่าง: ไดอะล็อกกับรูปหดตามพื้นที่ที่เหลือ
                            let fits = (window.viewport_size().width.as_f32() - 32.0).max(1.0);
                            dialog
                                .w(px((width + 48.).min(fits)))
                                .title(title.clone())
                                .content(move |content, window, cx| {
                                    // ไม่สูงเกินหน้าต่าง: รูปที่เตี้ยกว่านี้ดูครบได้โดยไม่ต้องเลื่อนไดอะล็อก
                                    let shown_h = height.min(
                                        (window.viewport_size().height.as_f32() - 160.0).max(1.0),
                                    );
                                    // ผ่าน preview เดิม: ย่อแล้วเก็บแค่ขนาดที่แสดง และ preview เช็ก vault ก่อนอ่าน
                                    let shown = crate::preview::card_image(
                                        &image,
                                        (width, shown_h),
                                        cover,
                                        window,
                                        cx,
                                    );
                                    let body = match shown {
                                        Some(Ok(rendered)) => img(rendered)
                                            .w(px(width))
                                            .max_w_full()
                                            .h(px(shown_h))
                                            .object_fit(if cover {
                                                gpui::ObjectFit::Cover
                                            } else {
                                                gpui::ObjectFit::Contain
                                            })
                                            .into_any_element(),
                                        Some(Err(error)) => {
                                            SharedString::from(format!("⚠ {error}"))
                                                .into_any_element()
                                        }
                                        None => SharedString::from("…").into_any_element(),
                                    };
                                    content.child(body)
                                })
                        });
                    })
                    .into_any_element(),
                None => el.into_any_element(),
            }
        })
        .collect();

    let row_hover = colors.table_hover;
    div()
        .id(SharedString::from(format!("line-{position}")))
        .w_full()
        .flex()
        .flex_row()
        .h(px(ROW_H))
        .border_b_1()
        .border_color(colors.table_line)
        .hover(move |style| style.bg(row_hover))
        .children(cells)
        .into_any_element()
}

/// สิ่งที่ช่องหนึ่งแสดง ตัดสินจากค่าและไฟล์ใน vault (แยกจากการสร้าง element เพื่อทดสอบได้)
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CellContent {
    /// รูปที่ใช้ไม่ได้: แสดง path และเหตุผลให้เห็น ไม่ซ่อน
    Warning(String),
    /// ลิงก์ขีดเส้นใต้ (หลายลิงก์คั่นด้วย " · ")
    Link(String),
    Text(String),
}

/// ค่าในช่องตามนโยบายแสดงผลของ base-view: ลิงก์ขีดเส้นใต้
///
/// ตารางไม่วาดรูป (รูปแสดงที่หน้าการ์ด [`base_view::card`]) จึงตรวจแค่ที่ตอนหารูปตรวจได้โดยไม่ถอดรหัส:
/// รูปที่หาเจอใน vault แสดงเป็นลิงก์ชื่อไฟล์ ส่วนที่หาไม่เจอ อยู่นอก vault ใหญ่เกิน
/// อ่านหัวไฟล์ไม่ได้ หรือ SVG ที่อ้างไฟล์ภายนอก แสดงเหตุผล ไม่ซ่อน
/// (ข้อมูลภาพที่เสียกลางไฟล์รู้ได้ตอนถอดรหัสเท่านั้น ซึ่งตารางไม่ทำ)
pub(crate) fn cell_display(column: &str, value: &str, assets: Option<&AssetIndex>) -> CellContent {
    match display_property_value(column, value, DisplayContext::preview()) {
        DisplayValue::Image { source } => {
            let resolved = assets
                .map(|assets| assets.resolve_shown_image(value, &source))
                .unwrap_or(Err(base_view::asset::AssetError::NotFound));
            match resolved {
                Ok(_) => CellContent::Link(source),
                Err(error) => CellContent::Warning(format!("⚠ {source}: {error}")),
            }
        }
        DisplayValue::UnderlinedUrl { label, .. } => CellContent::Link(label),
        DisplayValue::UnderlinedUrls { urls } => CellContent::Link(urls.join(" · ")),
        DisplayValue::Text(text) | DisplayValue::Source(text) => CellContent::Text(text),
    }
}

/// element ของช่องตาม [`cell_display`]: ลิงก์ขีดเส้นใต้ ข้อความ หรือคำเตือนของรูปที่ใช้ไม่ได้
/// (ไม่มีรูป: ตารางและรายละเอียดของการ์ดแสดงรูปเป็นชื่อไฟล์ รูปอยู่ที่หน้าการ์ด)
pub(crate) fn cell_content(column: &str, value: &str, assets: Option<&AssetIndex>) -> AnyElement {
    match cell_display(column, value, assets) {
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
    // ตารางไม่วาดรูป: ช่องที่อ้างรูปที่มีใน vault ได้ชื่อไฟล์เป็นลิงก์, รูปที่ไม่มีหรือใช้ไม่ได้ได้ข้อความเตือน
    // พร้อมเหตุผล, ลิงก์ note ได้ลิงก์, ลิงก์หลายตัวได้ลิงก์คั่น " · ", ข้อความธรรมดาได้ข้อความ
    #[test]
    fn cells_show_image_links_and_warnings_by_value() {
        let vault = tempfile::tempdir().unwrap();
        image::RgbaImage::new(2, 2)
            .save(vault.path().join("cover.png"))
            .unwrap();
        let assets = AssetIndex::new(vault.path());
        assert_eq!(
            cell_display("cover", "[[cover.png]]", Some(&assets)),
            CellContent::Link("cover.png".into())
        );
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
