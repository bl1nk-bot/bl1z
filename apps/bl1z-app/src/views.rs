//! วิวของ `.base` ในแอป: table, cards, list, kanban, map
//!
//! ตรรกะของแต่ละวิว (กลุ่ม kanban, กราฟลิงก์ของ map) มาจาก `base_view::layout`
//! ที่นี่แค่วาด สีทั้งหมดมาจากธีม

use crate::palette::Palette;
use crate::table::{cell_content, TableLine, ROW_H};
use base_view::asset::AssetIndex;
use base_view::card::{CardCover, CardImageOrigin};
use base_view::dataset::Row;
use base_view::layout::{self, MapGraph, ViewKind};
use base_view::{RowGroup, Table};
use gpui::prelude::*;
use gpui::{
    canvas, div, img, point, px, relative, uniform_list, AnyElement, App, Div, Hsla, PathBuilder,
    SharedString, Window,
};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// ผลการเตรียมวิวหนึ่งตัว ใช้ร่วมกันทุกเฟรม (Rc) เพื่อให้ list วาดเฉพาะช่วงที่เห็น
pub struct ViewModel {
    pub kind: ViewKind,
    pub table: Table,
    /// สูตรใน `.base` และ path ของไฟล์ (None = เปิดจาก csv/tsv ซึ่งไม่มีที่เก็บสูตร)
    pub formulas: BTreeMap<String, String>,
    /// `displayName` ของสูตรตามที่เขียนในไฟล์ (ชื่อสูตร → ชื่อที่แสดง)
    pub formula_labels: BTreeMap<String, String>,
    pub base_path: Option<std::path::PathBuf>,
    /// ตัวหารูปของ vault ที่อ้างใน property (เก็บผลไว้ใช้ซ้ำทุกเฟรมของวิวนี้)
    pub assets: Option<AssetIndex>,
    pub labels: Vec<(String, String)>,
    /// กลุ่มตาม `groupBy` (table) หรือคอลัมน์ (kanban)
    pub groups: Vec<RowGroup>,
    pub summaries: BTreeMap<String, String>,
    pub lines: Vec<TableLine>,
    /// ความกว้างการ์ด (จุด) จาก `cardSize` ของ view ใน .base; ไดอะล็อกรูปใช้ค่านี้ด้วย
    pub card_width: f32,
    /// ความสูงรูป (จุด) = ความกว้างการ์ด ÷ `imageAspectRatio`
    pub image_height: f32,
    /// `imageFit: cover` = เต็มกรอบ; ไม่ใช่ก็พอดีในกรอบ
    pub image_cover: bool,
    /// รูปหน้าการ์ดของแต่ละแถว (ตามลำดับแถว) หาไว้ตอนโหลด (ที่มาของรูปดู [`base_view::card`])
    pub card_covers: Vec<Option<base_view::card::CardCover>>,
    /// คำนำหน้าชื่อโน้ตใต้รูปที่มาจากโน้ตที่ลิงก์มา (แปลแล้ว)
    pub linked_label: String,
    /// วิว cards มีรูปหน้าการ์ดอย่างน้อยหนึ่งใบ (คิดตอนโหลด การ์ดทุกใบจึงเว้นพื้นที่รูปเท่ากัน)
    pub cards_with_cover: bool,
    /// ความกว้างพื้นที่การ์ดที่วัดได้ตอนวาดครั้งก่อน (กำหนดจำนวนการ์ดต่อแถว)
    pub cards_width: Cell<f32>,
    pub graph: MapGraph,
    /// จำนวนโน้ตในคอลัมน์ kanban ที่เกิน [`MAX_KANBAN_COLUMNS`] (ไม่ได้แสดง)
    pub kanban_hidden: usize,
    /// คำต่อท้ายจำนวนโน้ตที่ไม่ได้แสดงบน map และ kanban (แปลแล้ว)
    pub hidden_label: String,
}

/// จำนวนจุดสูงสุดของ map ในแอป เกินแล้วบอกจำนวนที่ซ่อน
pub const MAX_MAP_NODES: usize = 200;

/// จำนวนคอลัมน์สูงสุดของ kanban ในแอป เกินแล้วบอกจำนวนโน้ตที่ซ่อน
/// (การ์ดในแต่ละคอลัมน์สร้างเฉพาะที่เห็น แต่คอลัมน์ถูกสร้างทุกคอลัมน์ทุก frame)
pub const MAX_KANBAN_COLUMNS: usize = 50;

/// วาดวิวตามชนิด
pub fn render(model: Rc<ViewModel>, on_formula: crate::table::OnFormula, cx: &App) -> AnyElement {
    match model.kind {
        ViewKind::Table => crate::table::render(model, on_formula, cx),
        ViewKind::Cards => render_cards(model, cx),
        ViewKind::List => render_list(model, cx),
        ViewKind::Kanban => render_kanban(model, cx),
        ViewKind::Map => render_map(&model, cx),
    }
}

/// ชื่อของแถว: ค่าคอลัมน์แรก ถ้าว่างใช้ชื่อไฟล์
fn label_of<'a>(model: &'a ViewModel, column: &'a str) -> &'a str {
    model
        .labels
        .iter()
        .find(|(key, _)| key == column)
        .map(|(_, label)| label.as_str())
        .unwrap_or(column)
}

/// กรอบการ์ดที่ใช้ร่วมกัน (การ์ด gallery และการ์ดในคอลัมน์ kanban)
fn card_frame(bg: gpui::Hsla, border: gpui::Hsla, text: gpui::Hsla) -> gpui::Div {
    div()
        .p(px(crate::metrics::SPACE_SM))
        .rounded(px(crate::metrics::RADIUS_MD))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_color(text)
}

/// ความกว้างการ์ดเมื่อ view ไม่ได้ตั้ง `cardSize` ใน .base (จุด)
pub const DEFAULT_CARD_WIDTH: f32 = 200.0;
/// ความสูงหนึ่งบรรทัดในการ์ด (ชื่อการ์ด รายละเอียด และชื่อโน้ตใต้รูป)
const CARD_LINE_H: f32 = 18.0;
/// ความสูงรูปหน้าการ์ดเมื่อ view ไม่ได้ตั้ง `imageAspectRatio` (จุด) — ค่าเริ่มต้น 1.00 (จัตุรัส) ตาม mock
pub const DEFAULT_IMAGE_HEIGHT: f32 = 200.0;

/// ขนาดการ์ดและรูปจาก view ใน .base: `cardSize` คือความกว้าง (จุด) และ `imageAspectRatio` คืออัตราส่วนกว้าง/สูงของรูป
/// ค่าที่ไม่ใช่ตัวเลขบวกใช้ค่าเริ่มต้น คืน (ความกว้างการ์ด, ความสูงรูป)
pub(crate) fn card_box(view: &base_view::View) -> (f32, f32) {
    // ค่าจาก .base ไม่น่าเชื่อถือ (vault ที่ใช้ร่วมกันได้): จำกัดช่วงก่อนใช้กำหนดขนาดรูปที่ถอดรหัส
    let number = |key: &str| {
        view.extra
            .get(key)
            .and_then(|value| value.as_f64())
            .filter(|n| n.is_finite() && *n > 0.0)
    };
    let width = number("cardSize").map_or(DEFAULT_CARD_WIDTH, |w| {
        (w as f32).clamp(MIN_CARD_WIDTH, MAX_CARD_WIDTH)
    });
    let default_ratio = DEFAULT_CARD_WIDTH / DEFAULT_IMAGE_HEIGHT;
    let ratio = number("imageAspectRatio").map_or(default_ratio, |r| {
        (r as f32).clamp(MIN_IMAGE_RATIO, MAX_IMAGE_RATIO)
    });
    (width, width / ratio)
}

/// ช่วงที่ยอมรับของ `cardSize` (จุด)
const MIN_CARD_WIDTH: f32 = 100.0;
const MAX_CARD_WIDTH: f32 = 800.0;
/// ช่วงที่ยอมรับของ `imageAspectRatio` (กว้าง/สูง) รูปสูงได้ไม่เกิน 2.5 เท่าของความกว้างการ์ด
const MIN_IMAGE_RATIO: f32 = 0.4;
const MAX_IMAGE_RATIO: f32 = 4.0;

/// `imageFit` ของ view: `cover` = เต็มกรอบ (ตัดขอบ) ค่าอื่นหรือไม่มี = `contain` พอดีในกรอบ (ค่าเริ่มต้นตาม mock)
pub(crate) fn image_cover(view: &base_view::View) -> bool {
    view.extra.get("imageFit").and_then(|value| value.as_str()) == Some("cover")
}
/// ความหนาเส้นขอบการ์ด (`border_1`) ต่อด้าน
const CARD_BORDER: f32 = 1.0;
/// ความกว้างพื้นที่การ์ดก่อนวัดได้จริง (frame แรก) วัดได้แล้ววาดใหม่ตามจริง
pub const DEFAULT_CARDS_WIDTH: f32 = 860.0;

/// จำนวนการ์ดต่อแถวในพื้นที่กว้าง `width` (เว้นขอบซ้ายขวาและช่องระหว่างการ์ด) อย่างน้อย 1 ใบ
pub(crate) fn cards_per_row(width: f32, card_w: f32) -> usize {
    let space = crate::metrics::SPACE_SM;
    let fit = (width - space) / (card_w + space);
    // ค่าติดลบแปลงเป็น usize ได้ 0 แล้วยกเป็น 1
    (fit.floor() as usize).max(1)
}

/// ความกว้างการ์ดที่ขยายเต็มแถว: `per_row` ใบกับช่องว่างระหว่างและขอบซ้ายขวาแต่ละด้าน `SPACE_SM` เท่ากับ `width`
///
/// `cardSize` เป็นความกว้างขั้นต่ำ การ์ดจึงขยายให้เต็มแถวเหมือน Obsidian
pub(crate) fn card_fill_width(width: f32, per_row: usize) -> f32 {
    let space = crate::metrics::SPACE_SM;
    let n = per_row.max(1) as f32;
    (width - (n + 1.0) * space) / n
}

/// ความสูงของการ์ดทุกใบในวิว: บรรทัดชื่อ + `details` บรรทัดรายละเอียด
/// และพื้นที่รูป (รูปกับบรรทัดชื่อโน้ตที่รูปมา) เมื่อวิวมีรูปหน้าการ์ด
///
/// การ์ดสูงเท่ากันทุกใบ รายการที่วาดเฉพาะแถวที่เห็นจึงรู้ความสูงของทุกแถวล่วงหน้า
pub(crate) fn card_height(details: usize, with_cover: bool, image_h: f32) -> f32 {
    use crate::metrics::{SPACE_SM, SPACE_XS};
    let cover = if with_cover {
        image_h + SPACE_XS + CARD_LINE_H + SPACE_XS
    } else {
        0.0
    };
    2.0 * (SPACE_SM + CARD_BORDER)
        + cover
        + (1 + details) as f32 * CARD_LINE_H
        + details as f32 * SPACE_XS
}

/// cards วาดเป็นรายการของแถวการ์ดด้วย uniform_list: สร้าง element (และถอดรหัสรูป)
/// เฉพาะแถวที่เห็น vault ที่มีการ์ดเป็นพันใบจึงไม่ถอดรหัสรูปทุกใบพร้อมกัน
///
/// จำนวนการ์ดต่อแถวมาจากความกว้างที่วัดได้ตอนวาดครั้งก่อน (เก็บใน model)
fn render_cards(model: Rc<ViewModel>, _cx: &App) -> AnyElement {
    let width = model.cards_width.get();
    let per_row = cards_per_row(width, model.card_width);
    let count = model.table.rows.len();
    let with_cover = model.cards_with_cover;
    // ปัดความกว้างเป็นขั้นละ 8 จุด: ความสูงรูปมีค่าไม่กี่ค่า ไม่แคชรูปทุกขนาดตอนปรับหน้าต่าง
    let fill = card_fill_width(width, per_row);
    let card_w = if fill >= 8.0 {
        (fill / 8.0).floor() * 8.0
    } else {
        fill.max(1.0)
    };
    // รูปเป็นสัดส่วนเดิมของ view (ความกว้างการ์ด : ความสูงรูป) เมื่อการ์ดขยายขึ้น
    let image_h = card_w * model.image_height / model.card_width;
    let height = card_height(
        model.table.columns.len().saturating_sub(1),
        with_cover,
        image_h,
    );
    let list_model = model.clone();
    let list = uniform_list(
        "cards-body",
        count.div_ceil(per_row),
        move |range, window, cx| {
            range
                .map(|line| {
                    let start = line * per_row;
                    let end = (start + per_row).min(count);
                    div()
                        .flex()
                        .gap(px(crate::metrics::SPACE_SM))
                        .px(px(crate::metrics::SPACE_SM))
                        .pt(px(crate::metrics::SPACE_SM))
                        .children((start..end).map(|index| {
                            render_card(
                                &list_model,
                                index,
                                height,
                                card_w,
                                image_h,
                                with_cover,
                                window,
                                cx,
                            )
                        }))
                })
                .collect::<Vec<_>>()
        },
    )
    .size_full();
    let measured = model;
    let measure = canvas(
        move |bounds, window, cx| {
            let width = bounds.size.width.as_f32();
            if (width - measured.cards_width.get()).abs() >= 1.0 {
                measured.cards_width.set(width);
                // วัดได้ระหว่างวาด: ขอวาดใหม่หลังจบรอบนี้ด้วยจำนวนการ์ดต่อแถวที่ถูก
                window.defer(cx, |window, _| window.refresh());
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();
    div()
        .id("cards")
        .relative()
        .size_full()
        .child(measure)
        .child(list)
        .into_any_element()
}

/// การ์ดของแถว `index` สูง `height` (เท่ากันทุกใบ)
fn render_card(
    model: &ViewModel,
    index: usize,
    height: f32,
    card_w: f32,
    image_h: f32,
    with_cover: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let colors = Palette::from(&*cx);
    let (surface, border, fg, muted) = (colors.surface, colors.border, colors.text, colors.muted);
    let row = &model.table.rows[index];
    let cover = with_cover.then(|| {
        let cover = model.card_covers.get(index).and_then(Option::as_ref);
        render_cover(
            cover,
            &model.linked_label,
            muted,
            image_h,
            card_w,
            model.image_cover,
            window,
            cx,
        )
    });
    let details = model.table.columns.iter().skip(1).map(|column| {
        let line = div()
            .h(px(CARD_LINE_H))
            .flex()
            .items_center()
            .gap(px(crate::metrics::SPACE_XS))
            .min_w_0()
            .truncate()
            .text_size(px(crate::metrics::FONT_CONTENT));
        match row.cells.get(column).filter(|value| !value.is_empty()) {
            Some(value) => line
                .child(
                    div()
                        .text_color(muted)
                        .child(SharedString::from(label_of(model, column).to_owned())),
                )
                .child(cell_content(column, value, model.assets.as_ref())),
            // ค่าว่างยังกินบรรทัด: การ์ดทุกใบสูงเท่ากัน
            None => line,
        }
    });
    card_frame(surface, border, fg)
        .id(SharedString::from(format!("card-{index}")))
        .w(px(card_w))
        .h(px(height))
        .flex_none()
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap(px(crate::metrics::SPACE_XS))
        .children(cover)
        .child(
            div()
                .h(px(CARD_LINE_H))
                .text_size(px(crate::metrics::FONT_UI))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .truncate()
                .child(SharedString::from(layout::row_title(
                    model.table.columns.first().map(String::as_str),
                    &row.path,
                    &row.cells,
                ))),
        )
        .children(details)
        .into_any_element()
}

/// พื้นที่รูปหน้าการ์ด (สูงเท่ากันทุกใบ): รูป (รูปจากโน้ตที่ลิงก์มามีชื่อโน้ตกำกับ แสดงแบบอ่านอย่างเดียว)
/// รูปที่ใช้ไม่ได้หรือถอดรหัสไม่ได้พร้อมเหตุผล ไม่ซ่อน หรือพื้นที่ว่างเมื่อการ์ดนี้ไม่มีรูป
fn render_cover(
    cover: Option<&CardCover>,
    linked_label: &str,
    muted: Hsla,
    card_w: f32,
    image_h: f32,
    fit_cover: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let warning = |text: String| {
        div()
            .text_color(muted)
            .text_size(px(crate::metrics::FONT_CONTENT))
            .child(SharedString::from(text))
            .into_any_element()
    };
    let (picture, from) = match cover {
        None => (None, None),
        Some(CardCover::Broken { source, error }) => {
            (Some(warning(format!("⚠ {source}: {error}"))), None)
        }
        Some(CardCover::Image(card)) => {
            // ย่อรูปก่อนให้ GPUI เก็บ: cache ถือแค่รูปเล็ก ไม่ถือรูปเต็มขนาดของทุกการ์ด
            let picture = match crate::preview::card_image(
                &card.image,
                (card_w, image_h),
                fit_cover,
                window,
                cx,
            ) {
                Some(Ok(image)) => Some(
                    img(image)
                        .w_full()
                        .h(px(image_h))
                        .object_fit(if fit_cover {
                            gpui::ObjectFit::Cover
                        } else {
                            gpui::ObjectFit::Contain
                        })
                        .rounded(px(crate::metrics::RADIUS_SM))
                        .into_any_element(),
                ),
                // ไฟล์มีแต่ถอดรหัสไม่ได้ = แสดง path พร้อมเหตุผล ไม่ใช่ช่องว่าง
                Some(Err(error)) => {
                    let reason = match error {
                        gpui::ImageCacheError::Asset(reason) => reason.to_string(),
                        other => other.to_string(),
                    };
                    Some(warning(format!(
                        "⚠ {}: {reason}",
                        card.image.path().display()
                    )))
                }
                // กำลังถอดรหัส: หน้าต่างวาดใหม่เองเมื่อเสร็จ
                None => None,
            };
            let from = match &card.origin {
                CardImageOrigin::Linked { note } => Some(format!("{linked_label} {note}")),
                CardImageOrigin::Cover | CardImageOrigin::Content => None,
            };
            (picture, from)
        }
    };
    div()
        .h(px(image_h + crate::metrics::SPACE_XS + CARD_LINE_H))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(crate::metrics::SPACE_XS))
        .child(
            div()
                .h(px(image_h))
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .children(picture),
        )
        .child(
            div()
                .h(px(CARD_LINE_H))
                .text_color(muted)
                .text_size(px(crate::metrics::FONT_CONTENT))
                .truncate()
                .children(from.map(SharedString::from)),
        )
        .into_any_element()
}

/// list วาดด้วย uniform_list เหมือนตาราง: สร้าง element เฉพาะบรรทัดที่เห็น
fn render_list(model: Rc<ViewModel>, _cx: &App) -> AnyElement {
    let count = model.table.rows.len();
    let list_model = model.clone();
    uniform_list("list-body", count, move |range, _window, cx| {
        let colors = Palette::from(cx);
        let (fg, muted, accent, border) = (colors.text, colors.muted, colors.accent, colors.border);
        range
            .map(|index| {
                let row = &list_model.table.rows[index];
                let rest: Vec<String> = list_model
                    .table
                    .columns
                    .iter()
                    .skip(1)
                    .filter_map(|column| {
                        let value = row.cells.get(column).filter(|v| !v.is_empty())?;
                        Some(base_view::display_text(column, value))
                    })
                    .collect();
                div()
                    .id(SharedString::from(format!("list-{index}")))
                    .w_full()
                    .h(px(ROW_H))
                    .flex()
                    .items_center()
                    .gap(px(crate::metrics::SPACE_SM))
                    .px(px(crate::metrics::SPACE_SM))
                    .border_b_1()
                    .border_color(border)
                    .text_size(px(crate::metrics::FONT_CONTENT))
                    .child(div().size(px(6.)).rounded_full().bg(accent))
                    .child(
                        div()
                            .text_color(fg)
                            .child(SharedString::from(layout::row_title(
                                list_model.table.columns.first().map(String::as_str),
                                &row.path,
                                &row.cells,
                            ))),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(muted)
                            .child(SharedString::from(rest.join(" · "))),
                    )
            })
            .collect::<Vec<_>>()
    })
    .size_full()
    .into_any_element()
}

fn render_kanban(model: Rc<ViewModel>, cx: &App) -> AnyElement {
    let colors = Palette::from(cx);
    let (surface, muted) = (colors.surface, colors.muted);
    let columns = (0..model.groups.len()).map(|column_index| {
        let group = &model.groups[column_index];
        let header = div()
            .text_size(px(crate::metrics::FONT_UI))
            .text_color(muted)
            .child(SharedString::from(layout::group_title(
                &group.key,
                group.rows.len(),
            )));
        let list_model = model.clone();
        // การ์ดในคอลัมน์สูงเท่ากัน: สร้าง element เฉพาะการ์ดที่เห็น
        let cards = uniform_list(
            SharedString::from(format!("kanban-cards-{column_index}")),
            group.rows.len(),
            move |range, _window, cx| {
                let rows = &list_model.groups[column_index].rows;
                range
                    .map(|index| kanban_card(&list_model.table, &rows[index], cx))
                    .collect::<Vec<_>>()
            },
        )
        .flex_1();
        div()
            .id(SharedString::from(format!("kanban-{column_index}")))
            .w(px(240.))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(crate::metrics::SPACE_XS))
            .p(px(crate::metrics::SPACE_SM))
            .rounded(px(crate::metrics::RADIUS_MD))
            .bg(surface)
            .child(header)
            .child(cards)
    });
    let board = div()
        .id("kanban")
        .flex_1()
        .min_h_0()
        .overflow_x_scroll()
        .flex()
        .flex_row()
        .gap(px(crate::metrics::SPACE_SM))
        .children(columns);
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(board)
        .children(hidden_note(model.kanban_hidden, &model.hidden_label, muted))
        .into_any_element()
}

/// การ์ดหนึ่งใบใน kanban (ช่องล่างเว้นระยะห่างจากใบถัดไป)
fn kanban_card(table: &Table, row: &Row, cx: &App) -> AnyElement {
    let colors = Palette::from(cx);
    // การ์ดทุกใบต้องสูงเท่ากัน (uniform_list): มีคอลัมน์อื่นก็กันบรรทัดไว้แม้ค่าว่าง
    let values = (table.columns.len() > 1).then(|| {
        let values: Vec<String> = table
            .columns
            .iter()
            .skip(1)
            .filter_map(|column| {
                let value = row.cells.get(column).filter(|value| !value.is_empty())?;
                Some(base_view::display_text(column, value))
            })
            .collect();
        let text = match values.is_empty() {
            true => " ".to_owned(),
            false => values.join(" · "),
        };
        div()
            .truncate()
            .text_size(px(crate::metrics::FONT_UI))
            .text_color(colors.muted)
            .child(SharedString::from(text))
    });
    div()
        .pb(px(crate::metrics::SPACE_XS))
        .child(
            card_frame(colors.background, colors.border, colors.text)
                .text_size(px(crate::metrics::FONT_CONTENT))
                .child(div().truncate().child(SharedString::from(layout::row_title(
                    table.columns.first().map(String::as_str),
                    &row.path,
                    &row.cells,
                ))))
                .children(values),
        )
        .into_any_element()
}

/// ข้อความ "+N โน้ตที่ไม่ได้แสดง" เมื่อมีโน้ตที่วิวตัดออก (`count` > 0)
fn hidden_note(count: usize, label: &str, color: Hsla) -> Option<Div> {
    (count > 0).then(|| {
        div()
            .text_size(px(crate::metrics::FONT_UI))
            .text_color(color)
            .child(SharedString::from(format!("+{count} {label}")))
    })
}

/// กราฟลิงก์: เส้นวาดด้วย canvas, จุดและชื่อวางตามตำแหน่งสัดส่วนในกรอบ
fn render_map(model: &ViewModel, cx: &App) -> AnyElement {
    let colors = Palette::from(cx);
    let (line, dot, fg, muted) = (colors.border, colors.accent, colors.text, colors.muted);
    let graph = &model.graph;
    let positions: Vec<(f32, f32)> = graph.nodes.iter().map(|node| (node.x, node.y)).collect();
    let edges = graph.edges.clone();
    let lines = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            for &(from, to) in &edges {
                let at = |i: usize| {
                    let (x, y) = positions[i];
                    point(
                        bounds.origin.x + bounds.size.width * x,
                        bounds.origin.y + bounds.size.height * y,
                    )
                };
                let mut path = PathBuilder::stroke(px(1.5));
                path.move_to(at(from));
                path.line_to(at(to));
                if let Ok(path) = path.build() {
                    window.paint_path(path, line);
                }
            }
        },
    )
    .absolute()
    .size_full();
    let nodes = graph.nodes.iter().map(|node| {
        div()
            .absolute()
            .left(relative(node.x))
            .top(relative(node.y))
            // เลื่อนครึ่งจุด ให้ศูนย์กลางจุดตรงกับปลายเส้น
            .ml(px(-5.))
            .mt(px(-5.))
            .flex()
            .items_center()
            .gap(px(crate::metrics::SPACE_XS))
            .child(div().size(px(10.)).rounded_full().bg(dot))
            .child(
                div()
                    .text_size(px(crate::metrics::FONT_CONTENT))
                    .text_color(fg)
                    .child(SharedString::from(node.label.clone())),
            )
    });
    let hidden = hidden_note(graph.hidden, &model.hidden_label, muted)
        .map(|note| note.absolute().bottom(px(0.)).left(px(0.)));
    div()
        .relative()
        .size_full()
        .child(lines)
        .children(nodes)
        .children(hidden)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    #[test]
    fn card_box_clamps_view_values() {
        let base = base_view::BaseFile::parse(
            "views:\n  - type: cards\n    name: C\n    cardSize: 1e9\n    imageAspectRatio: 0.0000001\n",
        )
        .unwrap();
        let (width, height) = super::card_box(&base.views[0]);
        assert_eq!(width, super::MAX_CARD_WIDTH);
        assert!(height.is_finite() && height <= super::MAX_CARD_WIDTH * 2.5 + 1.0);
    }

    use super::{
        card_height, cards_per_row, CARD_LINE_H, DEFAULT_CARD_WIDTH, DEFAULT_IMAGE_HEIGHT,
    };
    use crate::metrics::{SPACE_SM, SPACE_XS};

    // การ์ดกว้าง 200 เว้นช่อง 8 และขอบซ้ายขวา 8: พื้นที่ 860 วางได้ 4 ใบต่อแถว (4*200+3*8+2*8 = 840)
    // พื้นที่แคบกว่าการ์ดใบเดียวยังวางได้ 1 ใบ (ไม่ใช่ 0 แถวที่ทำให้ไม่เห็นการ์ดเลย)
    #[test]
    fn cards_fill_the_width_and_never_drop_to_zero() {
        assert_eq!(cards_per_row(860.0, DEFAULT_CARD_WIDTH), 4);
        assert_eq!(
            cards_per_row(
                4.0 * DEFAULT_CARD_WIDTH + 3.0 * SPACE_SM + 2.0 * SPACE_SM,
                DEFAULT_CARD_WIDTH
            ),
            4
        );
        assert_eq!(
            cards_per_row(
                4.0 * DEFAULT_CARD_WIDTH + 3.0 * SPACE_SM + 2.0 * SPACE_SM - 1.0,
                DEFAULT_CARD_WIDTH
            ),
            3
        );
        assert_eq!(cards_per_row(50.0, DEFAULT_CARD_WIDTH), 1);
        assert_eq!(cards_per_row(0.0, DEFAULT_CARD_WIDTH), 1);
    }

    // การ์ดทุกใบในวิวสูงเท่ากัน (รายการเลื่อนแบบวาดเฉพาะแถวที่เห็นต้องรู้ความสูงล่วงหน้า):
    // รายละเอียดเพิ่มหนึ่งบรรทัดสูงขึ้นเท่ากันทุกครั้ง และพื้นที่รูปมีเฉพาะเมื่อวิวมีรูปหน้าการ์ด
    #[test]
    fn card_height_depends_on_lines_and_cover_only() {
        let line = card_height(1, false, DEFAULT_IMAGE_HEIGHT)
            - card_height(0, false, DEFAULT_IMAGE_HEIGHT);
        assert!(line > 0.0);
        assert_eq!(
            card_height(3, false, DEFAULT_IMAGE_HEIGHT)
                - card_height(2, false, DEFAULT_IMAGE_HEIGHT),
            line
        );
        assert!(
            card_height(2, true, DEFAULT_IMAGE_HEIGHT)
                > card_height(2, false, DEFAULT_IMAGE_HEIGHT) + 100.0
        );
        assert!(card_height(0, false, DEFAULT_IMAGE_HEIGHT) >= 2.0 * SPACE_SM + SPACE_XS);
    }

    // การ์ดมีเส้นขอบ 1 จุดทุกด้าน: ความสูงการ์ดนับขอบบนล่างด้วย บรรทัดสุดท้ายจึงไม่ถูกตัด
    #[test]
    fn card_height_includes_the_border() {
        assert_eq!(
            card_height(0, false, DEFAULT_IMAGE_HEIGHT),
            2.0 * SPACE_SM + CARD_LINE_H + 2.0
        );
    }
}
