use crate::{
    KanbanColumn, MAX_THUMBNAIL_SIDE, PlanLayout, RenderColumn, RenderPlan, RenderRow,
    ThumbnailPalette, ThumbnailSize,
};
use anyhow::Result;
use base_view::asset::{AssetError, AssetIndex, VaultImage};
use base_view::card::{CardCover, CardImageOrigin, card_cover};
use base_view::layout::MapGraph;
use base_view::{DisplayContext, DisplayValue, display_property_value};
use gpui::{
    AnyElement, App, AppContext, Bounds, Div, HeadlessAppContext, ImageSource, PathBuilder, Pixels,
    Render, RenderImage, Window, canvas, div, img, point, prelude::*, px, relative, rgb, size,
};
use gpui_platform::current_headless_renderer;
use gpui_wgpu::CosmicTextSystem;
use image::RgbaImage;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// ความสูงของรูปหน้าการ์ด (จุดของ layout ก่อนคูณ scale)
const CARD_IMAGE_H: f32 = 48.0;

/// ข้อความ error เมื่อ host ไม่มี headless renderer (ใช้แยกกรณี skip)
///
/// # Examples
///
/// ```
/// assert!(base_gpui_thumbnail::NO_RENDERER.contains("HeadlessRenderer"));
/// ```
pub const NO_RENDERER: &str = "no HeadlessRenderer configured";

/// ข้อความ error ของ wgpu เมื่อ host ไม่มี GPU adapter ที่ทำ headless render ได้
///
/// # Examples
///
/// ```
/// assert!(base_gpui_thumbnail::NO_ADAPTER.contains("adapter"));
/// ```
pub const NO_ADAPTER: &str = "No usable headless GPU adapter found";

/// true เมื่อ host ไม่มี headless renderer หรือ GPU adapter (กรณีที่ข้ามได้)
///
/// # Arguments
///
/// * `error` - error จาก [`render_thumbnail`]; ตรวจ substring ทั้ง error chain
///
/// # Returns
///
/// `true` ถ้า chain มี [`NO_RENDERER`] หรือ [`NO_ADAPTER`], ไม่ใช่กรณีอื่น
///
/// # Examples
///
/// ```
/// use base_gpui_thumbnail::{is_renderer_unavailable, NO_ADAPTER};
///
/// assert!(is_renderer_unavailable(&anyhow::anyhow!("{}", NO_ADAPTER)));
/// assert!(!is_renderer_unavailable(&anyhow::anyhow!("surface not configured")));
/// ```
pub fn is_renderer_unavailable(error: &anyhow::Error) -> bool {
    let message = format!("{error:#}");
    message.contains(NO_RENDERER) || message.contains(NO_ADAPTER)
}

/// Render a resolved Base plan through the repository-owned GPUI platform source.
///
/// This is an offscreen image path: it does not create a user-facing window or
/// replace an iframe. If the host has no usable graphics adapter, the platform
/// error is returned to the caller instead of silently returning a fake image.
pub fn render_thumbnail(plan: &RenderPlan, dimensions: ThumbnailSize) -> Result<RgbaImage> {
    let (image, _hidden) = capture_frame(plan, dimensions)?;
    // frame ที่วาด 2 เท่า (ดู render_scale) ย่อกลับเป็นขนาดที่ขอ
    if (image.width(), image.height()) == (dimensions.width, dimensions.height) {
        return Ok(image);
    }
    Ok(image::imageops::resize(
        &image,
        dimensions.width,
        dimensions.height,
        image::imageops::FilterType::Lanczos3,
    ))
}

/// scale ที่ใช้วาด: 2 เท่าให้ตัวอักษรคมเมื่อ frame 2 เท่ายังไม่เกิน [`MAX_THUMBNAIL_SIDE`]
/// ไม่อย่างนั้นวาด 1 เท่า เพื่อให้ frame จริงไม่เกินเพดานเดียวกับขนาดที่ขอ
fn render_scale(dimensions: ThumbnailSize) -> f32 {
    if dimensions.width.max(dimensions.height) * 2 <= MAX_THUMBNAIL_SIDE {
        2.0
    } else {
        1.0
    }
}

/// จำนวนรอบวาดสูงสุดตอนหาจำนวนแถวที่ถูกตัด (บรรทัด "+N more" ที่เพิ่มมากินที่จนตัดเพิ่มได้หนึ่งรอบ)
const MAX_DRAW_PASSES: usize = 3;

/// วาด plan จนจำนวนแถวที่ถูกตัดนิ่ง แล้วคืนภาพ frame สุดท้ายตามขนาด pixel จริงที่ renderer วาด
/// (ก่อนย่อ) กับจำนวนแถวที่ไม่อยู่ในภาพตามที่ "+N more" บอก (ไม่ได้ส่งมาวาด รวมที่ถูกตัดที่ขอบ)
fn capture_frame(plan: &RenderPlan, dimensions: ThumbnailSize) -> Result<(RgbaImage, usize)> {
    // ขนาดผิดต้องคืน error ที่อ่านได้ก่อนสร้าง context/หน้าต่างของ GPUI
    dimensions.validate()?;
    let text_system = Arc::new(CosmicTextSystem::new("sans-serif"));
    let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        current_headless_renderer()
    });
    let scale = render_scale(dimensions);
    let view_plan = plan.clone();
    let window = cx.open_window(
        size(px(dimensions.width as f32), px(dimensions.height as f32)),
        move |_window, app: &mut App| {
            let images = CardImages::new(view_plan.asset_root.clone(), dimensions, scale);
            let covers = match &view_plan.layout {
                PlanLayout::Cards { image } => view_plan
                    .rows
                    .iter()
                    .map(|row| card_cover(&images.assets, &row.cells, image.as_deref()))
                    .collect(),
                _ => Vec::new(),
            };
            app.new(|_| ThumbnailView {
                images,
                covers,
                plan: view_plan,
                drawn: Rc::default(),
                cut_off: 0,
            })
        },
    )?;
    cx.simulate_window_scale_factor_change(window.into(), scale);
    cx.run_until_parked();
    // `Window::render_to_image` แปลง frame ที่วาดล่าสุด จึงต้องวาด frame ก่อน capture
    // วาดซ้ำเมื่อจำนวนแถวที่ถูกตัดเปลี่ยน ให้ "+N more" ในภาพตรงกับที่วาดจริง
    let frame = cx.update_window(window.into(), |root, window, cx| {
        let view = root
            .downcast::<ThumbnailView>()
            .map_err(|_| anyhow::anyhow!("thumbnail window has another root view"))?;
        // รอบสุดท้ายไม่ตั้งค่าใหม่ ภาพที่จับจึงวาดด้วยจำนวนเดียวกับที่คืนเสมอ
        for pass in 1..=MAX_DRAW_PASSES {
            window.draw(cx).clear(cx);
            let cut_off = view.read(cx).drawn.borrow().cut_off();
            if cut_off == view.read(cx).cut_off || pass == MAX_DRAW_PASSES {
                break;
            }
            view.update(cx, |view, cx| {
                view.cut_off = cut_off;
                cx.notify();
            });
        }
        let hidden = view.read(cx).hidden();
        anyhow::Ok((window.render_to_image()?, hidden))
    })??;
    cx.run_until_parked();
    Ok(frame)
}

/// กรอบที่วาดจริงจากการวาดครั้งล่าสุด: พื้นที่เนื้อหา (ที่ตัดส่วนล้น) และแต่ละแถว
#[derive(Default)]
struct DrawnBounds {
    content: Option<Bounds<Pixels>>,
    rows: Vec<Bounds<Pixels>>,
}

impl DrawnBounds {
    /// จำนวนแถวที่ไม่อยู่ในพื้นที่เนื้อหาทั้งแถว (ถูกตัดที่ขอบ)
    fn cut_off(&self) -> usize {
        let Some(content) = self.content else {
            return 0;
        };
        // เผื่อเศษจุดจากการปัดตำแหน่ง
        let slack = px(0.5);
        self.rows
            .iter()
            .filter(|row| {
                row.bottom() > content.bottom() + slack || row.right() > content.right() + slack
            })
            .count()
    }
}

/// จดกรอบของลูกทุกตัวของ `container` (แถวข้อมูลเท่านั้น) ลง `drawn` ตอนวาด
fn record_rows(container: Div, drawn: &Rc<RefCell<DrawnBounds>>) -> Div {
    let drawn = drawn.clone();
    container.on_children_prepainted(move |bounds, _, _| drawn.borrow_mut().rows.extend(bounds))
}

/// รูปที่ถอดแล้วของหนึ่ง (รูปใน vault, ความสูงเป็น pixel จริง) หรือเหตุที่ใช้ไม่ได้
type DecodedImages = HashMap<(VaultImage, u32), Result<Arc<RenderImage>, AssetError>>;

/// รูปหน้าการ์ดของภาพย่อ ถอดด้วยตัวถอดของ vault ที่แอปใช้ ครั้งเดียวต่อ (รูป, ความสูง)
///
/// ตารางไม่วาดรูป รูปแสดงที่การ์ดเท่านั้น (ที่มาของรูปดู [`base_view::card`])
/// ได้เฟรมเดียว (GIF เคลื่อนไหวไม่ถือทุกเฟรม) ย่อเหลือความสูงที่แสดงคูณ scale และไม่กว้างเกินภาพย่อ
/// ไม่ใช้ `img(path)` ที่ถือรูปเต็มขนาดทุกเฟรมและอ่านไฟล์เองนอกการกัน vault
struct CardImages {
    /// หารูปครั้งเดียวต่อ href และสร้างสารบัญชื่อไฟล์ครั้งเดียวต่อภาพย่อ
    assets: AssetIndex,
    scale: f32,
    max_width: u32,
    /// การวาดอ่าน view แบบยืม (`&self`) จึงเก็บผลถอดผ่าน RefCell (view อยู่ thread เดียว)
    decoded: RefCell<DecodedImages>,
}

impl CardImages {
    fn new(asset_root: PathBuf, dimensions: ThumbnailSize, scale: f32) -> Self {
        Self {
            assets: AssetIndex::new(asset_root),
            scale,
            max_width: (dimensions.width as f32 * scale).ceil() as u32,
            decoded: RefCell::new(HashMap::new()),
        }
    }

    /// รูป `image` สูง `image_h` จุด (ถอดครั้งแรกที่ขอ ครั้งต่อไปคืนรูปเดิม)
    fn decode(&self, image: &VaultImage, image_h: f32) -> Result<Arc<RenderImage>, AssetError> {
        let max_height = (image_h * self.scale).ceil().max(1.0) as u32;
        self.decoded
            .borrow_mut()
            .entry((image.clone(), max_height))
            .or_insert_with(|| {
                let mut pixels = crate::decode_preview(image, self.max_width, max_height)?;
                // RenderImage ของ GPUI วาด pixel แบบ BGRA
                base_view::asset::swap_red_blue(&mut pixels);
                Ok(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
            })
            .clone()
    }
}

struct ThumbnailView {
    plan: RenderPlan,
    images: CardImages,
    /// รูปหน้าการ์ดของแต่ละแถว (วิว cards) หาครั้งเดียวตอนสร้างภาพ ไม่ใช่ทุกครั้งที่วาด
    covers: Vec<Option<CardCover>>,
    /// กรอบที่วาดจริงของการวาดครั้งล่าสุด (การวาดจดผ่าน listener จึงแชร์ผ่าน Rc)
    drawn: Rc<RefCell<DrawnBounds>>,
    /// แถวที่ถูกตัดที่ขอบภาพ วัดจากการวาดรอบก่อน
    cut_off: usize,
}

impl ThumbnailView {
    /// แถวที่ไม่อยู่ในภาพ: ที่ plan ไม่ได้ส่งมาวาดเพราะ cap รวมกับที่ถูกตัดที่ขอบภาพ
    fn hidden(&self) -> usize {
        let capped = match &self.plan.layout {
            PlanLayout::Map { graph } => graph.hidden,
            PlanLayout::Kanban { hidden, .. } => *hidden,
            _ => self.plan.total_rows.saturating_sub(self.plan.rows.len()),
        };
        capped + self.cut_off
    }
}

impl Render for ThumbnailView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        *self.drawn.borrow_mut() = DrawnBounds::default();
        let drawn = &self.drawn;
        let plan = &self.plan;
        let colors = plan.palette;
        let title = div()
            .flex()
            .gap_2()
            .text_sm()
            .text_color(rgb(colors.title))
            .child(plan.view_name.clone());

        let body: AnyElement = match &plan.layout {
            PlanLayout::Table => {
                let rows = plan
                    .rows
                    .iter()
                    .map(|row| render_row(colors, row, &plan.columns));
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(render_column_header(colors, &plan.columns))
                    .child(record_rows(div().flex().flex_col().gap_2(), drawn).children(rows))
                    .into_any_element()
            }
            PlanLayout::Cards { .. } => record_rows(div().flex().flex_wrap().gap_2(), drawn)
                .children(plan.rows.iter().zip(&self.covers).map(|(row, cover)| {
                    render_card(colors, row, &plan.columns, cover.as_ref(), &self.images)
                }))
                .into_any_element(),
            PlanLayout::List => record_rows(div().flex().flex_col().gap_1(), drawn)
                .children(
                    plan.rows
                        .iter()
                        .map(|row| render_list_item(colors, row, &plan.columns)),
                )
                .into_any_element(),
            PlanLayout::Kanban { columns, .. } => div()
                .flex()
                .gap_2()
                .children(
                    columns
                        .iter()
                        .map(|column| render_kanban_column(colors, column, &plan.columns, drawn)),
                )
                .into_any_element(),
            PlanLayout::Map { graph } => render_map(colors, graph),
        };

        // แถวที่ไม่อยู่ในภาพ (cap หรือถูกตัดที่ขอบ) ต้องบอกจำนวน ไม่ให้ภาพดูเหมือนข้อมูลมีแค่นั้น
        let hidden = self.hidden();
        let more = (hidden > 0).then(|| {
            div()
                .text_xs()
                .text_color(rgb(colors.muted))
                .child(format!("+{hidden} more"))
        });
        let content = drawn.clone();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .size_full()
            .p_3()
            .bg(rgb(colors.background))
            // ลูกตัวที่สองคือพื้นที่เนื้อหาที่ตัดส่วนล้น
            .on_children_prepainted(move |bounds, _, _| {
                content.borrow_mut().content = bounds.get(1).copied();
            })
            .child(title)
            // เนื้อหากินที่ที่เหลือและถูกตัดเมื่อล้น เพื่อให้ "+N more" ยังอยู่ในภาพเสมอ
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_hidden()
                    .child(body),
            )
            .children(more)
    }
}

fn render_card(
    colors: ThumbnailPalette,
    row: &RenderRow,
    columns: &[RenderColumn],
    cover: Option<&CardCover>,
    images: &CardImages,
) -> impl IntoElement {
    let cover = cover.map(|cover| render_cover(colors, cover, images));
    let details = columns.iter().skip(1).filter_map(|column| {
        let value = row
            .cells
            .get(&column.key)
            .filter(|value| !value.is_empty())?;
        Some(
            div()
                .flex()
                .gap_1()
                .min_w(px(0.0))
                .truncate()
                .text_xs()
                .child(
                    div()
                        .text_color(rgb(colors.muted))
                        .child(column.label.clone()),
                )
                .child(render_value(&column.key, value)),
        )
    });
    div()
        .flex()
        .flex_col()
        .gap_1()
        .w(px(132.0))
        .p_2()
        .rounded_md()
        .bg(rgb(colors.surface))
        .border_1()
        .border_color(rgb(colors.line))
        .text_color(rgb(colors.text))
        .children(cover)
        .child(
            div()
                .text_xs()
                .truncate()
                .child(base_view::layout::row_title(
                    columns.first().map(|column| column.key.as_str()),
                    &row.path,
                    &row.cells,
                )),
        )
        .children(details)
}

fn render_list_item(
    colors: ThumbnailPalette,
    row: &RenderRow,
    columns: &[RenderColumn],
) -> impl IntoElement {
    let rest: Vec<String> = columns
        .iter()
        .skip(1)
        .filter_map(|column| {
            row.cells
                .get(&column.key)
                .filter(|v| !v.is_empty())
                .map(|value| base_view::display_text(&column.key, value))
        })
        .collect();
    div()
        .flex()
        .gap_2()
        .min_w(px(0.0))
        .truncate()
        .text_xs()
        .child(div().text_color(rgb(colors.accent)).child("•"))
        .child(
            div()
                .text_color(rgb(colors.text))
                .child(base_view::layout::row_title(
                    columns.first().map(|column| column.key.as_str()),
                    &row.path,
                    &row.cells,
                )),
        )
        .child(div().text_color(rgb(colors.muted)).child(rest.join(" · ")))
}

fn render_kanban_column(
    colors: ThumbnailPalette,
    column: &KanbanColumn,
    columns: &[RenderColumn],
    drawn: &Rc<RefCell<DrawnBounds>>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .flex_1()
        .min_w(px(0.0))
        .p_2()
        .rounded_md()
        .bg(rgb(colors.surface))
        .child(
            div()
                .text_xs()
                .text_color(rgb(colors.muted))
                .child(base_view::layout::group_title(&column.key, column.total)),
        )
        .child(
            record_rows(div().flex().flex_col().gap_1(), drawn).children(column.rows.iter().map(
                |row| {
                    div()
                        .p_1()
                        .rounded_sm()
                        .border_1()
                        .border_color(rgb(colors.line))
                        .text_xs()
                        .truncate()
                        .text_color(rgb(colors.text))
                        .child(base_view::layout::row_title(
                            columns.first().map(|column| column.key.as_str()),
                            &row.path,
                            &row.cells,
                        ))
                },
            )),
        )
}

/// ปลายทั้งสองของแต่ละเส้น; เส้นที่ชี้ไปโหนดที่ไม่มีถูกข้าม (plan มาจากภายนอกได้)
pub(crate) fn edge_segments(
    positions: &[(f32, f32)],
    edges: &[(usize, usize)],
) -> Vec<((f32, f32), (f32, f32))> {
    edges
        .iter()
        .filter_map(|&(from, to)| Some((*positions.get(from)?, *positions.get(to)?)))
        .collect()
}

/// กราฟลิงก์: เส้นวาดด้วย canvas, จุดและชื่อวางตามตำแหน่งสัดส่วนในกรอบ
fn render_map(colors: ThumbnailPalette, graph: &MapGraph) -> AnyElement {
    let positions: Vec<(f32, f32)> = graph.nodes.iter().map(|node| (node.x, node.y)).collect();
    let segments = edge_segments(&positions, &graph.edges);
    let lines = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            for &(from, to) in &segments {
                let at = |(x, y): (f32, f32)| {
                    point(
                        bounds.origin.x + bounds.size.width * x,
                        bounds.origin.y + bounds.size.height * y,
                    )
                };
                let mut path = PathBuilder::stroke(px(1.5));
                path.move_to(at(from));
                path.line_to(at(to));
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(colors.line));
                }
            }
        },
    )
    .absolute()
    .size_full();
    // จุดกับชื่อวางแยกกัน: จุดกว้าง 8 เลื่อนครึ่งจุดให้ศูนย์กลางตรงปลายเส้นพอดี
    // ส่วนชื่ออยู่ขวาของจุด ความสูงบรรทัดของชื่อจึงไม่ดันจุดออกจากเส้น
    let nodes = graph.nodes.iter().flat_map(|node| {
        let dot = div()
            .absolute()
            .left(relative(node.x))
            .top(relative(node.y))
            .ml(px(-4.0))
            .mt(px(-4.0))
            .size(px(8.0))
            .rounded_full()
            .bg(rgb(colors.accent));
        let label = div()
            .absolute()
            .left(relative(node.x))
            .top(relative(node.y))
            .ml(px(8.0))
            .mt(px(-8.0))
            .h(px(16.0))
            .flex()
            .items_center()
            .text_xs()
            .text_color(rgb(colors.text))
            .child(node.label.clone());
        [dot, label]
    });
    div()
        .relative()
        .flex_1()
        .w_full()
        .min_h(px(60.0))
        .child(lines)
        .children(nodes)
        .into_any_element()
}

fn render_column_header(colors: ThumbnailPalette, columns: &[RenderColumn]) -> impl IntoElement {
    let cells = columns.iter().map(|column| {
        div()
            .flex_1()
            .min_w(px(0.0))
            .truncate()
            .text_xs()
            .text_color(rgb(colors.muted))
            .child(column.label.clone())
    });
    div()
        .flex()
        .w_full()
        .gap_2()
        .border_b_1()
        .border_color(rgb(colors.line))
        .children(cells)
}

fn render_row(
    colors: ThumbnailPalette,
    row: &RenderRow,
    columns: &[RenderColumn],
) -> impl IntoElement {
    let cells = columns.iter().map(|column| {
        let value = row.cells.get(&column.key).cloned().unwrap_or_default();
        // `truncate()` ตั้งแค่ overflow/nowrap/ellipsis; flex child ยังคง min width
        // ตามเนื้อหา จนกว่าจะรีเซ็ตเป็นศูนย์
        div()
            .flex_1()
            .min_w(px(0.0))
            .truncate()
            .text_xs()
            .text_color(rgb(colors.text))
            .child(render_value(&column.key, &value))
    });

    div()
        .flex()
        .w_full()
        .gap_2()
        .border_b_1()
        .border_color(rgb(colors.line))
        .children(cells)
}

/// ค่าหนึ่งช่องเป็นข้อความตามนโยบายแสดงผลของ base-view: ลิงก์ขีดเส้นใต้
/// รูปแสดงชื่อไฟล์ (ตารางและรายละเอียดการ์ดไม่วาดรูป รูปอยู่ที่หน้าการ์ด)
fn render_value(key: &str, value: &str) -> AnyElement {
    match display_property_value(key, value, DisplayContext::preview()) {
        DisplayValue::Text(text) | DisplayValue::Source(text) => text.into_any_element(),
        DisplayValue::Image { source } => source.into_any_element(),
        DisplayValue::UnderlinedUrl { label, .. } => {
            div().underline().child(label).into_any_element()
        }
        DisplayValue::UnderlinedUrls { urls } => {
            div().underline().child(urls.join(" · ")).into_any_element()
        }
    }
}

/// หน้าการ์ด: รูป (รูปจากโน้ตที่ลิงก์มามีชื่อโน้ตกำกับ) หรือรูปที่ใช้ไม่ได้พร้อมเหตุผล
fn render_cover(colors: ThumbnailPalette, cover: &CardCover, images: &CardImages) -> AnyElement {
    let (image, origin) = match cover {
        CardCover::Image(card) => (&card.image, &card.origin),
        CardCover::Broken { source, error } => {
            return warning(colors, format!("{source}: {error}"));
        }
    };
    let picture = match images.decode(image, CARD_IMAGE_H) {
        Ok(decoded) => img(ImageSource::Render(decoded))
            .h(px(CARD_IMAGE_H))
            .into_any_element(),
        // ถอดรหัสไม่ได้ = บอก path และเหตุผลพร้อมสีเตือน ไม่ใช่ช่องว่างเงียบ ๆ
        Err(error) => warning(colors, format!("{}: {error}", image.path().display())),
    };
    let from = match origin {
        CardImageOrigin::Linked { note } => Some(
            div()
                .text_xs()
                .truncate()
                .text_color(rgb(colors.muted))
                .child(format!("from {note}")),
        ),
        CardImageOrigin::Cover | CardImageOrigin::Content => None,
    };
    div()
        .flex()
        .flex_col()
        .child(picture)
        .children(from)
        .into_any_element()
}

/// ข้อความเตือนในช่อง (รูปใช้ไม่ได้)
fn warning(colors: ThumbnailPalette, text: String) -> AnyElement {
    div()
        .text_color(rgb(colors.warning))
        .child(text)
        .into_any_element()
}

/// จำนวน pixel ที่ต่างจากสีพื้นหลังของ `palette` (ใช้ตรวจว่าภาพย่อวาดอะไรจริง)
///
/// # Arguments
///
/// * `image` - ภาพย่อที่ render แล้ว
/// * `palette` - สีที่ใช้ render ภาพนั้น
///
/// # Returns
///
/// จำนวน pixel ที่ไม่ใช่สีพื้นหลัง
///
/// # Examples
///
/// ```
/// use base_gpui_thumbnail::{painted_pixels, ThumbnailPalette};
/// let palette = ThumbnailPalette::default();
/// let bg = palette.background.to_be_bytes();
/// let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([bg[1], bg[2], bg[3], 0xff]));
/// assert_eq!(painted_pixels(&image, &palette), 0);
/// ```
pub fn painted_pixels(image: &RgbaImage, palette: &ThumbnailPalette) -> usize {
    let [_, red, green, blue] = palette.background.to_be_bytes();
    let background = [red, green, blue, 0xff];
    image.pixels().filter(|pixel| pixel.0 != background).count()
}

/// แถว y เฉลี่ยของ pixel สีจุดโหนด และแถว y เฉลี่ยของเส้น (pixel ที่ไม่ใช่พื้นหลัง
/// ในช่วงกลางภาพแนวนอน ใต้หัวเรื่อง ซึ่งมีแต่เส้นระหว่างสองโหนด)
#[cfg(test)]
pub(crate) fn dot_and_line_rows(image: &RgbaImage, palette: &ThumbnailPalette) -> (f32, f32) {
    let rgb_of = |color: u32| {
        let [_, red, green, blue] = color.to_be_bytes();
        [red, green, blue]
    };
    let (accent, background) = (rgb_of(palette.accent), rgb_of(palette.background));
    let mean = |rows: &[f32]| rows.iter().sum::<f32>() / rows.len().max(1) as f32;
    let (left, right) = (image.width() * 2 / 5, image.width() * 3 / 5);
    let mut dot_rows = Vec::new();
    let mut line_rows = Vec::new();
    for (x, y, pixel) in image.enumerate_pixels() {
        let rgb = [pixel.0[0], pixel.0[1], pixel.0[2]];
        if rgb == accent {
            dot_rows.push(y as f32);
        } else if rgb != background && (left..right).contains(&x) && y > 40 {
            line_rows.push(y as f32);
        }
    }
    (mean(&dot_rows), mean(&line_rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> RenderPlan {
        RenderPlan {
            view_name: "Frame".into(),
            columns: Vec::new(),
            rows: Vec::new(),
            cell_errors: Vec::new(),
            total_rows: 0,
            asset_root: std::path::PathBuf::new(),
            layout: PlanLayout::Table,
            palette: ThumbnailPalette::default(),
        }
    }

    // รูปหน้าการ์ดถูกถอดครั้งเดียวต่อ (รูปใน vault พร้อมรุ่นของไฟล์, ความสูง): PNG 400x200 ในกรอบสูง
    // CARD_IMAGE_H จุดที่ scale 2 ได้รูปสูง CARD_IMAGE_H*2 ตามสัดส่วน, GIF เคลื่อนไหว
    // 2 เฟรมเหลือเฟรมเดียว (ไม่ถือทุกเฟรมเต็มขนาดไว้เหมือน img(path)) และขอซ้ำได้รูปเดิม
    #[test]
    fn card_images_are_decoded_once_as_one_small_frame() {
        let vault = tempfile::tempdir().unwrap();
        image::RgbaImage::new(400, 200)
            .save(vault.path().join("cover.png"))
            .unwrap();
        let frame = image::Frame::new(image::RgbaImage::new(400, 200));
        let mut gif = Vec::new();
        image::codecs::gif::GifEncoder::new(&mut gif)
            .encode_frames([frame.clone(), frame])
            .unwrap();
        std::fs::write(vault.path().join("moving.gif"), gif).unwrap();
        let images = CardImages::new(
            vault.path().to_path_buf(),
            ThumbnailSize::new(320, 180),
            2.0,
        );
        let height = (CARD_IMAGE_H * 2.0) as i32;
        for file in ["cover.png", "moving.gif"] {
            let found = images.assets.resolve_image(file).unwrap();
            let image = images.decode(&found, CARD_IMAGE_H).unwrap();
            assert!(
                Arc::ptr_eq(&image, &images.decode(&found, CARD_IMAGE_H).unwrap()),
                "{file}"
            );
            assert_eq!(image.frame_count(), 1, "{file}");
            assert_eq!(image.size(0).height.0, height, "{file}");
            assert_eq!(image.size(0).width.0, height * 2, "{file}");
        }
    }

    // 20 แถว (ไม่เกิน cap จึงไม่มีแถวที่ plan ตัดทิ้ง) ในภาพย่อ 320x180 วาดได้ไม่ครบ ถูกตัดที่ขอบล่าง:
    // "+N more" ต้องนับแถวที่ถูกตัดด้วย (มากกว่า 0 แต่ไม่ถึง 20 เพราะแถวบนสุดยังเห็น)
    // ทั้งตาราง การ์ด รายการ และ kanban ส่วน 2 แถวที่วาดได้ครบไม่มีแถวซ่อน
    #[test]
    fn hidden_count_includes_rows_cut_off_by_the_frame() {
        let rows = |count: usize| -> Vec<RenderRow> {
            (0..count)
                .map(|index| RenderRow {
                    path: format!("{index}.md"),
                    cells: [("name".to_owned(), format!("row {index}"))].into(),
                })
                .collect()
        };
        let plan_of = |layout: PlanLayout, count: usize| RenderPlan {
            columns: vec![RenderColumn {
                key: "name".into(),
                label: "Name".into(),
            }],
            rows: rows(count),
            total_rows: count,
            layout,
            ..plan()
        };
        let kanban = |count: usize| PlanLayout::Kanban {
            columns: vec![KanbanColumn {
                key: "todo".into(),
                rows: rows(count),
                total: count,
            }],
            hidden: 0,
        };
        for (name, layout, count) in [
            ("table", PlanLayout::Table, 20),
            ("cards", PlanLayout::Cards { image: None }, 20),
            ("list", PlanLayout::List, 20),
            ("kanban", kanban(20), 20),
        ] {
            let hidden = match capture_frame(&plan_of(layout, count), ThumbnailSize::new(320, 180))
            {
                Ok((_, hidden)) => hidden,
                Err(error) if crate::is_renderer_unavailable(&error) => {
                    eprintln!("skipping: headless renderer unavailable: {error:#}");
                    return;
                }
                Err(error) => panic!("capture failed: {error:#}"),
            };
            assert!((1..count).contains(&hidden), "{name}: {hidden}");
        }
        for (name, layout) in [("list", PlanLayout::List), ("kanban", kanban(2))] {
            let (_, hidden) =
                capture_frame(&plan_of(layout, 2), ThumbnailSize::new(320, 180)).unwrap();
            assert_eq!(hidden, 0, "{name}");
        }
    }

    // ภาพย่อกว้าง 3000 จุด: frame ที่ renderer วาดจริงต้องไม่กว้างเกิน MAX_THUMBNAIL_SIDE
    // (ไม่ใช่วาด 2 เท่าเป็น 6000 แล้วค่อยย่อ ซึ่งคำขอ 4096x4096 จะกลายเป็น 8192x8192)
    #[test]
    fn rendered_frame_never_exceeds_the_side_limit() {
        let frame = match capture_frame(&plan(), ThumbnailSize::new(3000, 10)) {
            Ok((frame, _)) => frame,
            Err(error) if crate::is_renderer_unavailable(&error) => {
                eprintln!("skipping: headless renderer unavailable: {error:#}");
                return;
            }
            Err(error) => panic!("capture failed: {error:#}"),
        };
        assert!(
            frame.width() <= MAX_THUMBNAIL_SIDE && frame.height() <= MAX_THUMBNAIL_SIDE,
            "{}x{}",
            frame.width(),
            frame.height()
        );
    }
}
