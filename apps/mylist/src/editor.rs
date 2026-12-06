//! หน้าตา editor ของแอป (GPUI): sidebar + แถบหัวเรื่อง + ช่องเขียน
//!
//! สร้างบน `gpui-component::input::InputState` (multi-line) จึงได้ cursor,
//! selection, undo/redo, scroll มาจาก widget โดยตรง ปุ่มดาวด้านขวาบนคือ
//! "ปักดาว/รายการโปรด" (ยังไม่บันทึก)

use crate::{icons, theme};
use gpui::prelude::*;
use gpui::{
    div, px, Context, Entity, InteractiveElement, Render, StatefulInteractiveElement, Window,
};
use gpui_component::input::{Input, InputState};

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
        let starred = self.starred;
        let star = if starred {
            icons::AppIcon::Star.icon(icons::IconStyle::Filled)
        } else {
            icons::AppIcon::Star.icon(icons::IconStyle::Regular)
        };
        let star_color = if starred {
            theme::ACCENT
        } else {
            theme::SUBTEXT1
        };

        div()
            .size_full()
            .bg(theme::CRUST)
            .text_color(theme::TEXT)
            .flex()
            .flex_row()
            // ---------- sidebar ----------
            .child(
                div()
                    .w(px(240.))
                    .h_full()
                    .bg(theme::MANTLE)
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
                            .child(icons::app_mark().size(px(22.)).text_color(theme::ACCENT))
                            .child(div().text_size(px(16.)).child("Mylist")),
                    )
                    .child(nav_item(icons::AppIcon::Search, "Search"))
                    .child(nav_item(icons::AppIcon::Agent, "Agent"))
                    .child(nav_item(icons::AppIcon::Dashboard, "Dashboard"))
                    .child(nav_item(icons::AppIcon::Star, "Starred")),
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
                            .bg(theme::BASE)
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
                                            .text_color(theme::SUBTEXT1),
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
                                            .text_color(theme::SUBTEXT1)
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

fn nav_item(icon: icons::AppIcon, label: &'static str) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(theme::SPACE_SM))
        .px(px(theme::SPACE_SM))
        .py(px(theme::SPACE_XS))
        .rounded(px(theme::RADIUS_SM))
        .child(
            icons::in_app(icon)
                .size(px(16.))
                .text_color(theme::SUBTEXT0),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(theme::SUBTEXT0)
                .child(label),
        )
}
