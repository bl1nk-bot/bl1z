//! หน้าตา editor ของแอป (GPUI): sidebar + แถบหัวเรื่อง + ช่องเขียน
//!
//! สีทั้งหมดอ่านจาก `Theme` (โหลดจากธีม JSON ตาม settings) — ไม่มี palette
//! hardcode. ช่องเขียนใช้ `gpui-component::input::InputState` จึงได้ cursor,
//! selection, undo/redo, scroll มาฟรี ปุ่มดาวคือ "ปักดาว/รายการโปรด"

use crate::{icons, theme};
use gpui::prelude::*;
use gpui::{
    div, px, Context, Entity, Hsla, InteractiveElement, Render, StatefulInteractiveElement, Window,
};
use gpui_component::input::{Input, InputState};
use gpui_component::ActiveTheme;

pub struct EditorView {
    editor: Entity<InputState>,
    starred: bool,
}

impl EditorView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            InputState::new(window, cx)
                .multi_line(true)
                .placeholder("Start typing…")
                .default_value("# Welcome to Mylist\n\nType here. Ctrl+Z to undo.")
        });
        Self {
            editor,
            starred: false,
        }
    }
}

impl Render for EditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // คัดลอกสีออกมาก่อน (Hsla เป็น Copy) เพื่อยืม cx แบบ mutable ต่อได้
        let (bg, fg, sidebar, sidebar_fg, muted_fg, accent) = {
            let t = cx.theme();
            (
                t.background,
                t.foreground,
                t.sidebar,
                t.sidebar_foreground,
                t.muted_foreground,
                t.primary,
            )
        };

        let starred = self.starred;
        let star = if starred {
            icons::AppIcon::Star.icon(icons::IconStyle::Filled)
        } else {
            icons::AppIcon::Star.icon(icons::IconStyle::Regular)
        };
        let star_color = if starred { accent } else { muted_fg };

        div()
            .size_full()
            .bg(bg)
            .text_color(fg)
            .flex()
            .flex_row()
            // ---------- sidebar ----------
            .child(
                div()
                    .w(px(240.))
                    .h_full()
                    .bg(sidebar)
                    .flex()
                    .flex_col()
                    .gap(px(theme::SPACE_XS))
                    .p(px(theme::SPACE_MD))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(theme::SPACE_SM))
                            .pb(px(theme::SPACE_MD))
                            .child(icons::app_mark().size(px(22.)).text_color(accent))
                            .child(div().text_size(px(16.)).child("Mylist")),
                    )
                    .child(nav_item(icons::AppIcon::Search, "Search", sidebar_fg))
                    .child(nav_item(icons::AppIcon::Agent, "Agent", sidebar_fg))
                    .child(nav_item(icons::AppIcon::Dashboard, "Dashboard", sidebar_fg))
                    .child(nav_item(icons::AppIcon::Star, "Starred", sidebar_fg)),
            )
            // ---------- main ----------
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    // แถบหัวเรื่อง + ปุ่มปักดาว
                    .child(
                        div()
                            .h(px(48.))
                            .px(px(theme::SPACE_MD))
                            .bg(bg)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(theme::SPACE_SM))
                                    .child(
                                        icons::in_app(icons::AppIcon::Document)
                                            .size(px(16.))
                                            .text_color(muted_fg),
                                    )
                                    .child(div().text_size(px(14.)).child("Untitled")),
                            )
                            .child(
                                div()
                                    .id("star-toggle")
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(theme::SPACE_XS))
                                    .px(px(theme::SPACE_SM))
                                    .py(px(theme::SPACE_XS))
                                    .rounded(px(theme::RADIUS_SM))
                                    .child(star.size(px(18.)).text_color(star_color))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(muted_fg)
                                            .child(if starred { "Starred" } else { "Star" }),
                                    )
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.starred = !this.starred;
                                        cx.notify();
                                    })),
                            ),
                    )
                    // พื้นที่เขียน
                    .child(
                        div()
                            .flex_1()
                            .p(px(theme::SPACE_MD))
                            .child(Input::new(&self.editor).h_full()),
                    ),
            )
    }
}

fn nav_item(icon: icons::AppIcon, label: &'static str, fg: Hsla) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(theme::SPACE_SM))
        .px(px(theme::SPACE_SM))
        .py(px(theme::SPACE_XS))
        .rounded(px(theme::RADIUS_SM))
        .child(icons::in_app(icon).size(px(16.)).text_color(fg))
        .child(div().text_size(px(13.)).text_color(fg).child(label))
}
