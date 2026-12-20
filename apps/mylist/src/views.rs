//! วิวของ `.base` ในแอป: table, cards, list, kanban, map
//!
//! ตรรกะของแต่ละวิว (กลุ่ม kanban, กราฟลิงก์ของ map) มาจาก `base_view::layout`
//! ที่นี่แค่วาด สีทั้งหมดมาจากธีม

use crate::table::{cell_content, TableLine, ROW_H};
use base_view::asset::AssetIndex;
use base_view::card::{CardCover, CardImageOrigin};
use base_view::dataset::Row;
use base_view::layout::{MapGraph, ViewKind};
use base_view::{RowGroup, Table};
use gpui::component::ActiveTheme;
use gpui::prelude::*;
use gpui::{
    canvas, div, img, point, px, relative, uniform_list, AnyElement, App, Hsla, PathBuilder,
    SharedString,
};
use std::collections::BTreeMap;
use std::rc::Rc;

/// ผลการเตรียมวิวหนึ่งตัว ใช้ร่วมกันทุกเฟรม (Rc) เพื่อให้ list วาดเฉพาะช่วงที่เห็น
pub struct ViewModel {
    pub kind: ViewKind,
    pub table: Table,
    /// ตัวหารูปของ vault ที่อ้างใน property (เก็บผลไว้ใช้ซ้ำทุกเฟรมของวิวนี้)
    pub assets: Option<AssetIndex>,
    pub labels: Vec<(String, String)>,
    /// กลุ่มตาม `groupBy` (table) หรือคอลัมน์ (kanban)
    pub groups: Vec<RowGroup>,
    pub summaries: BTreeMap<String, String>,
    pub lines: Vec<TableLine>,
    /// รูปหน้าการ์ดของแต่ละแถว (ตามลำดับแถว) หาไว้ตอนโหลด (ที่มาของรูปดู [`base_view::card`])
    pub card_covers: Vec<Option<base_view::card::CardCover>>,
    /// คำนำหน้าชื่อโน้ตใต้รูปที่มาจากโน้ตที่ลิงก์มา (แปลแล้ว)
    pub linked_label: String,
    pub graph: MapGraph,
    /// คำต่อท้ายจำนวนจุดที่ซ่อนบน map (แปลแล้ว)
    pub hidden_label: String,
}

/// จำนวนจุดสูงสุดของ map ในแอป เกินแล้วบอกจำนวนที่ซ่อน
pub const MAX_MAP_NODES: usize = 200;

/// วาดวิวตามชนิด
pub fn render(model: Rc<ViewModel>, cx: &App) -> AnyElement {
    match model.kind {
        ViewKind::Table => crate::table::render(model, cx),
        ViewKind::Cards => render_cards(&model, cx),
        ViewKind::List => render_list(model, cx),
        ViewKind::Kanban => render_kanban(&model, cx),
        ViewKind::Map => render_map(&model, cx),
    }
}

/// ชื่อของแถว: ค่าคอลัมน์แรก ถ้าว่างใช้ชื่อไฟล์
fn row_title(table: &Table, row: &Row) -> String {
    table
        .columns
        .first()
        .and_then(|column| {
            let value = row.cells.get(column).filter(|value| !value.is_empty())?;
            // ข้อความเดียวกับที่ตารางแสดง (ลิงก์ไม่มีวงเล็บ)
            Some(base_view::display_text(column, value))
        })
        .or_else(|| row.cells.get("file.basename").cloned())
        .unwrap_or_else(|| row.path.clone())
}

fn label_of<'a>(model: &'a ViewModel, column: &'a str) -> &'a str {
    model
        .labels
        .iter()
        .find(|(key, _)| key == column)
        .map(|(_, label)| label.as_str())
        .unwrap_or(column)
}

fn render_cards(model: &ViewModel, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (surface, border, fg, muted) = (
        theme.secondary,
        theme.border,
        theme.foreground,
        theme.muted_foreground,
    );
    let cards = model.table.rows.iter().enumerate().map(|(index, row)| {
        let cover = model
            .card_covers
            .get(index)
            .and_then(Option::as_ref)
            .map(|cover| render_cover(cover, &model.linked_label, muted));
        let details = model.table.columns.iter().skip(1).filter_map(|column| {
            let value = row.cells.get(column).filter(|value| !value.is_empty())?;
            Some(
                div()
                    .flex()
                    .gap(px(crate::metrics::SPACE_XS))
                    .min_w_0()
                    .truncate()
                    .text_size(px(crate::metrics::FONT_CONTENT))
                    .child(
                        div()
                            .text_color(muted)
                            .child(SharedString::from(label_of(model, column).to_owned())),
                    )
                    .child(cell_content(column, value.clone(), model.assets.as_ref())),
            )
        });
        div()
            .id(SharedString::from(format!("card-{index}")))
            .w(px(200.))
            .flex()
            .flex_col()
            .gap(px(crate::metrics::SPACE_XS))
            .p(px(crate::metrics::SPACE_SM))
            .rounded(px(crate::metrics::RADIUS_MD))
            .bg(surface)
            .border_1()
            .border_color(border)
            .text_color(fg)
            .children(cover)
            .child(
                div()
                    .text_size(px(crate::metrics::FONT_UI))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .truncate()
                    .child(SharedString::from(row_title(&model.table, row))),
            )
            .children(details)
    });
    div()
        .id("cards")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_row()
        .flex_wrap()
        .content_start()
        .gap(px(crate::metrics::SPACE_SM))
        .children(cards)
        .into_any_element()
}

/// ความสูงของรูปหน้าการ์ด
const CARD_IMAGE_H: f32 = 120.0;

/// หน้าการ์ด: รูป (รูปจากโน้ตที่ลิงก์มามีชื่อโน้ตกำกับ แสดงแบบอ่านอย่างเดียว)
/// หรือรูปที่ใช้ไม่ได้พร้อมเหตุผล ไม่ซ่อน
fn render_cover(cover: &CardCover, linked_label: &str, muted: Hsla) -> AnyElement {
    let (image, origin) = match cover {
        CardCover::Image(card) => (&card.image, &card.origin),
        CardCover::Broken { source, error } => {
            return div()
                .text_color(muted)
                .text_size(px(crate::metrics::FONT_CONTENT))
                .child(SharedString::from(format!("⚠ {source}: {error}")))
                .into_any_element();
        }
    };
    // ไฟล์มีแต่ถอดรหัสไม่ได้ = แสดง path พร้อมเตือน ไม่ใช่ช่องว่าง
    let fallback = SharedString::from(format!("⚠ {}", image.path().display()));
    let picture = div()
        .h(px(CARD_IMAGE_H))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .child(
            // ย่อรูปก่อนให้ GPUI เก็บ: cache ถือแค่รูปเล็ก ไม่ถือรูปเต็มขนาดของทุกการ์ด
            img(crate::preview::source(image.clone(), CARD_IMAGE_H))
                .h(px(CARD_IMAGE_H))
                .rounded(px(crate::metrics::RADIUS_SM))
                .with_fallback(move || fallback.clone().into_any_element()),
        );
    let from = match origin {
        CardImageOrigin::Linked { note } => Some(
            div()
                .text_color(muted)
                .text_size(px(crate::metrics::FONT_CONTENT))
                .truncate()
                .child(SharedString::from(format!("{linked_label} {note}"))),
        ),
        CardImageOrigin::Cover | CardImageOrigin::Content => None,
    };
    div()
        .flex()
        .flex_col()
        .gap(px(crate::metrics::SPACE_XS))
        .child(picture)
        .children(from)
        .into_any_element()
}

/// list วาดด้วย uniform_list เหมือนตาราง: สร้าง element เฉพาะบรรทัดที่เห็น
fn render_list(model: Rc<ViewModel>, _cx: &App) -> AnyElement {
    let count = model.table.rows.len();
    let list_model = model.clone();
    uniform_list("list-body", count, move |range, _window, cx| {
        let theme = cx.theme();
        let (fg, muted, accent, border) = (
            theme.foreground,
            theme.muted_foreground,
            theme.primary,
            theme.border,
        );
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
                            .child(SharedString::from(row_title(&list_model.table, row))),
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

fn render_kanban(model: &ViewModel, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (surface, card_bg, border, fg, muted) = (
        theme.secondary,
        theme.background,
        theme.border,
        theme.foreground,
        theme.muted_foreground,
    );
    let columns = model
        .groups
        .iter()
        .enumerate()
        .map(|(column_index, group)| {
            let title = if group.key.is_empty() {
                "—".to_owned()
            } else {
                group.key.clone()
            };
            let cards = group.rows.iter().map(|row| {
                div()
                    .p(px(crate::metrics::SPACE_SM))
                    .rounded(px(crate::metrics::RADIUS_SM))
                    .bg(card_bg)
                    .border_1()
                    .border_color(border)
                    .text_size(px(crate::metrics::FONT_CONTENT))
                    .text_color(fg)
                    .truncate()
                    .child(SharedString::from(row_title(&model.table, row)))
            });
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
                .overflow_y_scroll()
                .child(
                    div()
                        .text_size(px(crate::metrics::FONT_UI))
                        .text_color(muted)
                        .child(SharedString::from(format!(
                            "{title} ({})",
                            group.rows.len()
                        ))),
                )
                .children(cards)
        });
    div()
        .id("kanban")
        .size_full()
        .overflow_x_scroll()
        .flex()
        .flex_row()
        .gap(px(crate::metrics::SPACE_SM))
        .children(columns)
        .into_any_element()
}

/// กราฟลิงก์: เส้นวาดด้วย canvas, จุดและชื่อวางตามตำแหน่งสัดส่วนในกรอบ
fn render_map(model: &ViewModel, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (line, dot, fg, muted) = (
        theme.border,
        theme.primary,
        theme.foreground,
        theme.muted_foreground,
    );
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
    let hidden = (graph.hidden > 0).then(|| {
        div()
            .absolute()
            .bottom(px(0.))
            .left(px(0.))
            .text_size(px(crate::metrics::FONT_UI))
            .text_color(muted)
            .child(SharedString::from(format!(
                "+{} {}",
                graph.hidden, model.hidden_label
            )))
    });
    div()
        .relative()
        .size_full()
        .child(lines)
        .children(nodes)
        .children(hidden)
        .into_any_element()
}
