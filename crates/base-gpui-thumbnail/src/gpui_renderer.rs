use crate::{RenderColumn, RenderPlan, RenderRow};
use anyhow::Result;
use base_view::{display_property_value, DisplayContext, DisplayValue};
use gpui::{div, prelude::*, px, rgb, size, App, AppContext, HeadlessAppContext, Render, Window};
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

/// Fixed pixel dimensions for a thumbnail or cover image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbnailSize {
    pub width: u32,
    pub height: u32,
}

impl ThumbnailSize {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

/// Render a resolved Base plan through the repository-owned GPUI platform source.
///
/// This is an offscreen image path: it does not create a user-facing window or
/// replace an iframe. If the host has no usable graphics adapter, the platform
/// error is returned to the caller instead of silently returning a fake image.
pub fn render_thumbnail(plan: &RenderPlan, dimensions: ThumbnailSize) -> Result<RgbaImage> {
    let text_system = Arc::new(CosmicTextSystem::new("sans-serif"));
    let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        current_headless_renderer()
    });
    let view_plan = plan.clone();
    let window = cx.open_window(
        size(px(dimensions.width as f32), px(dimensions.height as f32)),
        move |_window, app: &mut App| app.new(|_| ThumbnailView { plan: view_plan }),
    )?;
    cx.run_until_parked();
    // `Window::render_to_image` แปลง frame ที่วาดล่าสุด จึงต้องวาด frame ก่อน capture
    let image = cx.update_window(window.into(), |_, window, cx| {
        window.draw(cx).clear(cx);
        window.render_to_image()
    })??;
    cx.run_until_parked();
    // headless platform วาดตาม scale factor คงที่ (2x บน CI) จึงย่อกลับเป็นขนาดที่ขอ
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

struct ThumbnailView {
    plan: RenderPlan,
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
            .map(|row| render_row(row, &self.plan.columns));
        div()
            .flex()
            .flex_col()
            .gap_2()
            .size_full()
            .p_3()
            .bg(rgb(BACKGROUND))
            .child(title)
            .child(column_header)
            .children(rows)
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

fn render_row(row: &RenderRow, columns: &[RenderColumn]) -> impl IntoElement {
    let cells = columns.iter().map(|column| {
        let value = row.cells.get(&column.key).cloned().unwrap_or_default();
        let display = display_property_value(&column.key, &value, DisplayContext::preview());
        let (text, underlined) = match display {
            DisplayValue::Text(text) | DisplayValue::Source(text) => (text, false),
            DisplayValue::UnderlinedUrl { label, .. } => (label, true),
            DisplayValue::UnderlinedUrls { urls } => (urls.join(" · "), true),
            DisplayValue::Image { source } => (source, false),
        };
        // `truncate()` ตั้งแค่ overflow/nowrap/ellipsis; flex child ยังคง min width
        // ตามเนื้อหา จนกว่าจะรีเซ็ตเป็นศูนย์
        let cell = div()
            .flex_1()
            .min_w(px(0.0))
            .truncate()
            .text_xs()
            .text_color(rgb(0xd7dce5))
            .child(text);
        if underlined {
            cell.underline()
        } else {
            cell
        }
    });

    div()
        .flex()
        .w_full()
        .gap_2()
        .border_b_1()
        .border_color(rgb(0x3a414d))
        .children(cells)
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
