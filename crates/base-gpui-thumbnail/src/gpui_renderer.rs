use crate::{RenderColumn, RenderPlan, RenderRow, ThumbnailSize, MAX_THUMBNAIL_SIDE};
use anyhow::Result;
use base_view::asset::AssetIndex;
use base_view::{display_property_value, DisplayContext, DisplayValue};
use gpui::{
    div, img, prelude::*, px, rgb, size, AnyElement, App, AppContext, HeadlessAppContext, Render,
    Window,
};
use gpui_platform::current_headless_renderer;
use gpui_wgpu::CosmicTextSystem;
use image::RgbaImage;
use std::sync::Arc;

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

/// สีพื้นหลังของภาพ; probe และ test ใช้ตรวจว่าภาพว่างหรือไม่
pub const BACKGROUND: u32 = 0x20242b;

/// Render a resolved Base plan through the repository-owned GPUI platform source.
///
/// This is an offscreen image path: it does not create a user-facing window or
/// replace an iframe. If the host has no usable graphics adapter, the platform
/// error is returned to the caller instead of silently returning a fake image.
pub fn render_thumbnail(plan: &RenderPlan, dimensions: ThumbnailSize) -> Result<RgbaImage> {
    let image = capture_frame(plan, dimensions)?;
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

/// วาด plan หนึ่ง frame แล้วคืนภาพตามขนาด pixel จริงที่ renderer วาด (ก่อนย่อ)
fn capture_frame(plan: &RenderPlan, dimensions: ThumbnailSize) -> Result<RgbaImage> {
    // ขนาดผิดต้องคืน error ที่อ่านได้ก่อนสร้าง context/หน้าต่างของ GPUI
    dimensions.validate()?;
    let text_system = Arc::new(CosmicTextSystem::new("sans-serif"));
    let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        current_headless_renderer()
    });
    let view_plan = plan.clone();
    let window = cx.open_window(
        size(px(dimensions.width as f32), px(dimensions.height as f32)),
        move |_window, app: &mut App| {
            app.new(|_| ThumbnailView {
                assets: AssetIndex::new(view_plan.asset_root.clone()),
                plan: view_plan,
            })
        },
    )?;
    cx.simulate_window_scale_factor_change(window.into(), render_scale(dimensions));
    cx.run_until_parked();
    // `Window::render_to_image` แปลง frame ที่วาดล่าสุด จึงต้องวาด frame ก่อน capture
    let image = cx.update_window(window.into(), |_, window, cx| {
        window.draw(cx).clear(cx);
        window.render_to_image()
    })??;
    cx.run_until_parked();
    Ok(image)
}

struct ThumbnailView {
    plan: RenderPlan,
    /// หารูปครั้งเดียวต่อ href และสร้างสารบัญชื่อไฟล์ครั้งเดียวต่อภาพย่อ
    assets: AssetIndex,
}

impl Render for ThumbnailView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let title = div()
            .flex()
            .gap_2()
            .text_sm()
            .text_color(rgb(0xffffff))
            .child(self.plan.view_name.clone());

        let column_header = render_column_header(&self.plan.columns);
        let rows = self
            .plan
            .rows
            .iter()
            .map(|row| render_row(row, &self.plan.columns, &self.assets));
        // แถวที่ไม่ได้วาดเพราะ cap ต้องบอกจำนวน ไม่ให้ภาพดูเหมือนข้อมูลมีแค่นั้น
        let hidden = self.plan.total_rows.saturating_sub(self.plan.rows.len());
        let more = (hidden > 0).then(|| {
            div()
                .text_xs()
                .text_color(rgb(0x8b93a1))
                .child(format!("+{hidden} more"))
        });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .size_full()
            .p_3()
            .bg(rgb(BACKGROUND))
            .child(title)
            .child(column_header)
            // แถวกินที่ที่เหลือและถูกตัดเมื่อล้น เพื่อให้ "+N more" ยังอยู่ในภาพเสมอ
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_hidden()
                    .children(rows),
            )
            .children(more)
    }
}

fn render_column_header(columns: &[RenderColumn]) -> impl IntoElement {
    let cells = columns.iter().map(|column| {
        div()
            .flex_1()
            .min_w(px(0.0))
            .truncate()
            .text_xs()
            .text_color(rgb(0x8b93a1))
            .child(column.label.clone())
    });
    div()
        .flex()
        .w_full()
        .gap_2()
        .border_b_1()
        .border_color(rgb(0x3a414d))
        .children(cells)
}

fn render_row(row: &RenderRow, columns: &[RenderColumn], assets: &AssetIndex) -> impl IntoElement {
    let cells = columns.iter().map(|column| {
        let value = row.cells.get(&column.key).cloned().unwrap_or_default();
        let display = display_property_value(&column.key, &value, DisplayContext::preview());
        // `truncate()` ตั้งแค่ overflow/nowrap/ellipsis; flex child ยังคง min width
        // ตามเนื้อหา จนกว่าจะรีเซ็ตเป็นศูนย์
        let cell = div()
            .flex_1()
            .min_w(px(0.0))
            .truncate()
            .text_xs()
            .text_color(rgb(0xd7dce5));
        let content: AnyElement = match display {
            DisplayValue::Image { source } => match assets.resolve_image(&source) {
                Ok(path) => {
                    // ไฟล์มีแต่ถอดรหัสไม่ได้ = บอก path พร้อมสีเตือน ไม่ใช่ช่องว่าง
                    let fallback = format!("unreadable: {source}");
                    img(path)
                        .h(px(24.0))
                        .with_fallback(move || warning(fallback.clone()))
                        .into_any_element()
                }
                // ใช้รูปไม่ได้ = บอก path และเหตุผลพร้อมสีเตือน ไม่ใช่ช่องว่างเงียบ ๆ
                Err(error) => warning(format!("{source}: {error}")),
            },
            DisplayValue::Text(text) | DisplayValue::Source(text) => text.into_any_element(),
            DisplayValue::UnderlinedUrl { label, .. } => {
                div().underline().child(label).into_any_element()
            }
            DisplayValue::UnderlinedUrls { urls } => {
                div().underline().child(urls.join(" · ")).into_any_element()
            }
        };
        cell.child(content)
    });

    div()
        .flex()
        .w_full()
        .gap_2()
        .border_b_1()
        .border_color(rgb(0x3a414d))
        .children(cells)
}

/// ข้อความเตือนในช่อง (รูปใช้ไม่ได้)
fn warning(text: String) -> AnyElement {
    div()
        .text_color(rgb(0xe5a050))
        .child(text)
        .into_any_element()
}

/// จำนวน pixel ที่ต่างจากสีพื้นหลัง
#[cfg(test)]
pub(crate) fn non_background_pixels(image: &RgbaImage) -> usize {
    let background = [
        (BACKGROUND >> 16) as u8,
        ((BACKGROUND >> 8) & 0xff) as u8,
        (BACKGROUND & 0xff) as u8,
        0xff,
    ];
    image.pixels().filter(|pixel| pixel.0 != background).count()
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
        }
    }

    // ภาพย่อกว้าง 3000 จุด: frame ที่ renderer วาดจริงต้องไม่กว้างเกิน MAX_THUMBNAIL_SIDE
    // (ไม่ใช่วาด 2 เท่าเป็น 6000 แล้วค่อยย่อ ซึ่งคำขอ 4096x4096 จะกลายเป็น 8192x8192)
    #[test]
    fn rendered_frame_never_exceeds_the_side_limit() {
        let frame = match capture_frame(&plan(), ThumbnailSize::new(3000, 10)) {
            Ok(frame) => frame,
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
