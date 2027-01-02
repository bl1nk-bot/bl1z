//! ชิ้นส่วนหน้าตาที่ใช้ร่วมกัน: ปุ่มไอคอน ไอคอนของไฟล์ และตัวเลือกไอคอน
//!
//! ไอคอนของหน้าจอ (ผู้ใช้เปลี่ยนไม่ได้) เป็น outline เสมอ
//! ไอคอนที่ผู้ใช้เลือกมาจากปลั๊กอินชุดไอคอน (`plugin::icons`)

use super::EditorView;
use crate::assets::PACK_PREFIX;
use crate::icons::{self, AppIcon, IconState};
use crate::metrics;
use crate::palette::Palette;
use crate::settings::IconStyleSetting;
use bl1z_core::state;
use gpui::component::input::Input;
use gpui::component::tooltip::Tooltip;
use gpui::prelude::*;
use gpui::{
    div, img, px, svg, uniform_list, AnyElement, Context, Div, Hsla, SharedString, Stateful, Svg,
    Window,
};
use std::path::Path;
use std::rc::Rc;

/// ขนาดปุ่มแตะได้สบาย
const BUTTON: f32 = 32.0;
const GLYPH: f32 = 18.0;
const COLUMNS: usize = 10;
const CELL: f32 = 56.0;
const GRID_HEIGHT: f32 = 392.0;

/// ไอคอนของหน้าจอ: outline ไม่ขึ้นกับสถานะหรือ settings
pub fn chrome(icon: AppIcon) -> Svg {
    icons::in_app(icon, IconState::Idle, IconStyleSetting::Outline)
}

impl EditorView {
    /// ปุ่มไอคอนล้วน ข้อความอยู่ใน tooltip
    pub(super) fn icon_button(
        &self,
        id: impl Into<SharedString>,
        icon: AppIcon,
        label: String,
        active: bool,
        colors: &Palette,
    ) -> Stateful<Div> {
        let (hover, selected, accent) = (colors.surface, colors.selection, colors.accent);
        div()
            .id(id.into())
            .cursor_pointer()
            .tab_index(0)
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(move |b| b.border_color(accent))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .size(px(BUTTON))
            .rounded(px(metrics::RADIUS_MD))
            .when(active, |b| b.bg(selected))
            .hover(move |b| b.bg(hover))
            .child(chrome(icon).size(px(GLYPH)).text_color(if active {
                colors.accent
            } else {
                colors.muted
            }))
            .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
    }

    /// ภาพของไอคอนจากปลั๊กอิน: ชุดสีวาดตามสีของภาพ ชุดสีเดียวย้อมด้วย `tint`
    fn pack_icon(&self, id: &str, size: f32, tint: Hsla) -> AnyElement {
        let path = format!("{PACK_PREFIX}{id}");
        let color = id
            .split_once(':')
            .is_some_and(|(pack, _)| self.color_packs.contains(pack));
        if color {
            img(path).size(px(size)).into_any_element()
        } else {
            svg()
                .path(path)
                .size(px(size))
                .text_color(tint)
                .into_any_element()
        }
    }

    /// ไอคอนของรายการใน vault: ที่ผู้ใช้เลือกจากชุดไอคอน ไม่งั้นตามชนิดไฟล์
    pub(super) fn path_icon(&self, path: &Path, is_dir: bool, size: f32, tint: Hsla) -> AnyElement {
        if let Some(id) = self.custom_icons.get(path.to_string_lossy().as_ref()) {
            // ชุดถูกถอดออกแล้ว = กลับไปใช้ไอคอนเดิม
            if plugin::icons::load(id).is_some() {
                return self.pack_icon(id, size, tint);
            }
        }
        chrome(if is_dir {
            AppIcon::Folder
        } else {
            match path.extension().and_then(|e| e.to_str()) {
                Some("base") => AppIcon::TableFile,
                Some("csv" | "tsv") => AppIcon::CsvFile,
                _ => AppIcon::Document,
            }
        })
        .size(px(size))
        .text_color(tint)
        .into_any_element()
    }

    pub(super) fn open_icon_picker(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_panels(cx);
        self.settings_page = None;
        self.icon_target = Some(path);
        // อ่านใหม่ทุกครั้ง ชุดที่เพิ่งติดตั้งจะได้เห็นทันที
        self.all_icons = Rc::new(plugin::icons::ids());
        self.icon_search.update(cx, |state, cx| {
            state.set_value("", window, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    fn choose_icon(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        let (Some(root), Some(path)) = (self.settings.workspace.root.clone(), &self.icon_target)
        else {
            return;
        };
        match state::set_icon(Path::new(&root), path, id) {
            Ok(()) => self.icon_target = None,
            Err(error) => self.report_failure("notice.settings_save_failed", &[], &error),
        }
        self.refresh_files(cx);
        cx.notify();
    }

    fn icon_cell(
        &self,
        id: &str,
        current: Option<&str>,
        colors: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let chosen = current == Some(id);
        let hover = colors.selection;
        let label = id.split_once(':').map_or(id, |(_, n)| n).replace('_', " ");
        let picked = id.to_owned();
        div()
            .id(SharedString::from(format!("pick-{id}")))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .size(px(CELL))
            .rounded(px(metrics::RADIUS_LG))
            .when(chosen, |b| b.bg(hover))
            .hover(move |b| b.bg(hover))
            .child(self.pack_icon(id, 32.0, if chosen { colors.accent } else { colors.text }))
            .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
            .on_click(cx.listener(move |this, _ev, _window, cx| {
                this.choose_icon(Some(&picked), cx);
            }))
    }

    pub(super) fn icon_picker(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let target = self.icon_target.clone()?;
        let colors = Palette::from(cx);
        let query = self
            .icon_search
            .read(cx)
            .value()
            .trim()
            .to_lowercase()
            .replace(' ', "_");
        let found: Rc<Vec<String>> = Rc::new(
            self.all_icons
                .iter()
                .filter(|id| id.contains(&query))
                .cloned()
                .collect(),
        );
        // ชุดเต็มมีหลายพันตัว วาดเฉพาะแถวที่มองเห็น
        let grid = uniform_list(
            "icon-grid",
            found.len().div_ceil(COLUMNS),
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                let colors = Palette::from(cx);
                let current = this
                    .icon_target
                    .as_ref()
                    .and_then(|t| this.custom_icons.get(t))
                    .cloned();
                range
                    .map(|line| {
                        let cells: Vec<_> = found
                            .iter()
                            .skip(line * COLUMNS)
                            .take(COLUMNS)
                            .map(|id| this.icon_cell(id, current.as_deref(), &colors, cx))
                            .collect();
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .justify_center()
                            .children(cells)
                    })
                    .collect()
            }),
        )
        .h(px(GRID_HEIGHT));
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics::SPACE_SM))
            .child(
                div()
                    .text_size(px(metrics::FONT_UI))
                    .text_color(colors.muted)
                    .child(SharedString::from(target)),
            )
            .child(
                div()
                    .flex_1()
                    .px(px(metrics::SPACE_SM))
                    .py(px(metrics::SPACE_XS))
                    .rounded_full()
                    .bg(colors.surface)
                    .child(Input::new(&self.icon_search).appearance(false)),
            )
            .child(
                self.icon_button(
                    "icon-remove",
                    AppIcon::History,
                    self.i18n.t("ui.icon_default").to_owned(),
                    false,
                    &colors,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| this.choose_icon(None, cx))),
            )
            .child(
                self.icon_button(
                    "icon-close",
                    AppIcon::Close,
                    self.i18n.t("ui.close").to_owned(),
                    false,
                    &colors,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.icon_target = None;
                    cx.notify();
                })),
            );
        Some(
            div()
                .mx(px(metrics::SPACE_MD))
                .mb(px(metrics::SPACE_SM))
                .p(px(metrics::SPACE_MD))
                .bg(colors.popover)
                .text_color(colors.popover_text)
                .border_1()
                .border_color(colors.border)
                .rounded(px(metrics::RADIUS_LG))
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(metrics::SPACE_SM))
                .child(header)
                .child(grid)
                .into_any_element(),
        )
    }
}
