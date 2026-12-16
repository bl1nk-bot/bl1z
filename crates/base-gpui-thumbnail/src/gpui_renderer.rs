use crate::{RenderColumn, RenderPlan, RenderRow};
use anyhow::Result;
use base_view::{display_property_value, DisplayContext, DisplayValue};
use gpui::{
    div, prelude::*, px, rgb, size, App, AppContext, Context, HeadlessAppContext, Render, Window,
};
use gpui_platform::current_headless_renderer;
use gpui_wgpu::CosmicTextSystem;
use image::RgbaImage;
use std::sync::Arc;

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
    cx.capture_screenshot(window.into())
}

struct ThumbnailView {
    plan: RenderPlan,
}

impl Render for ThumbnailView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .flex()
            .gap_2()
            .text_sm()
            .text_color(rgb(0xffffff))
            .child(self.plan.view_name.clone());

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
            .bg(rgb(0x20242b))
            .child(header)
            .children(rows)
    }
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
        let cell = div()
            .flex_1()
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
