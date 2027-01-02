//! เมนูคลิกขวาของต้นไม้ไฟล์: เปลี่ยนชื่อ เลือกไอคอน ย้ายลงถังขยะ

use super::EditorView;
use crate::metrics;
use crate::palette::Palette;
use bl1z_core::DocumentStore;
use gpui::component::input::Input;
use gpui::prelude::*;
use gpui::{anchored, deferred, div, px, AnyElement, Context, Pixels, Point, SharedString, Window};
use std::path::{Path, PathBuf};

const WIDTH: f32 = 220.0;

pub struct FileMenu {
    pub path: PathBuf,
    pub is_dir: bool,
    pub at: Point<Pixels>,
    pub renaming: bool,
}

impl EditorView {
    /// บันทึกงานค้างก่อนแตะไฟล์ที่เปิดอยู่ คืน `false` เมื่อบันทึกไม่ได้
    fn settle(&mut self, path: &Path, cx: &mut Context<Self>) -> bool {
        self.persist_markers();
        if self.current_path.as_deref() == Some(path.to_string_lossy().as_ref()) && self.dirty {
            self.flush(cx);
            return !self.dirty;
        }
        true
    }

    fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = &mut self.file_menu else {
            return;
        };
        menu.renaming = true;
        let stem = menu.path.file_stem().unwrap_or_default();
        let stem = stem.to_string_lossy().into_owned();
        self.rename_input.update(cx, |state, cx| {
            state.set_value(stem, window, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    pub(super) fn apply_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.file_menu.take() else {
            return;
        };
        cx.notify();
        let name = self.rename_input.read(cx).value().trim().to_owned();
        let Some(root) = self.settings.workspace.root.clone() else {
            return;
        };
        let from = menu.path;
        let old = from.to_string_lossy().into_owned();
        if name.is_empty() || name.contains(['/', '\\']) {
            self.report_failure("notice.rename_failed", &[("file", &old)], &"invalid name");
            return;
        }
        let file = match from.extension() {
            Some(ext) => format!("{name}.{}", ext.to_string_lossy()),
            None => name,
        };
        let to = from.with_file_name(file);
        if to == from || !self.settle(&from, cx) {
            return;
        }
        if let Err(error) = DocumentStore::new(root).rename(&from, &to) {
            self.report_failure("notice.rename_failed", &[("file", &old)], &error);
            return;
        }
        let new = to.to_string_lossy().into_owned();
        // ดาวและบุ๊กมาร์กย้ายตามชื่อใหม่
        if let Some(markers) = self.marker_file.store().get(&old).cloned() {
            let moved = self
                .marker_file
                .save_markers(&new, markers)
                .and_then(|_| self.marker_file.save_markers(&old, Default::default()));
            if let Err(error) = moved {
                self.report_failure("notice.markers_save_failed", &[], &error);
            }
        }
        for tab in &mut self.tabs {
            if *tab == from {
                tab.clone_from(&to);
            }
        }
        if self.current_path.as_deref() == Some(old.as_str()) {
            self.current_path = None;
            self.dirty = false;
            self.open_document(&to, window, cx);
        }
        self.refresh_starred();
        self.refresh_files(cx);
    }

    fn trash_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.file_menu.take() else {
            return;
        };
        cx.notify();
        let Some(root) = self.settings.workspace.root.clone() else {
            return;
        };
        let path = menu.path;
        let name = path.to_string_lossy().into_owned();
        if !self.settle(&path, cx) {
            return;
        }
        if let Err(error) = DocumentStore::new(root).trash(&path) {
            self.report_failure("notice.delete_failed", &[("file", &name)], &error);
            return;
        }
        self.tabs.retain(|tab| *tab != path);
        if self.current_path.as_deref() == Some(name.as_str()) {
            self.current_path = None;
            self.current_frontmatter = Default::default();
            self.markers = Default::default();
            self.editor
                .update(cx, |state, cx| state.set_value("", window, cx));
            self.dirty = false;
        }
        self.pending_info
            .push(self.i18n.format("notice.trashed", &[("file", &name)]));
        self.refresh_starred();
        self.refresh_files(cx);
    }

    pub(super) fn file_menu_popup(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.file_menu.as_ref()?;
        let colors = Palette::from(cx);
        let (hover, accent) = (colors.selection, colors.accent);
        let item = |id: &'static str, key: &str| {
            div()
                .id(id)
                .cursor_pointer()
                .tab_index(0)
                .px(px(metrics::SPACE_SM))
                .py(px(metrics::SPACE_XS))
                .rounded(px(metrics::RADIUS_SM))
                .border_1()
                .border_color(colors.popover)
                .focus_visible(move |s| s.border_color(accent))
                .hover(move |s| s.bg(hover))
                .child(SharedString::from(self.i18n.t(key).to_owned()))
        };
        let mut card = div()
            .id("file-menu")
            .occlude()
            .w(px(WIDTH))
            .p(px(metrics::SPACE_XS))
            .rounded(px(metrics::RADIUS_MD))
            .border_1()
            .border_color(colors.border)
            .bg(colors.popover)
            .text_color(colors.popover_text)
            .text_size(px(metrics::FONT_UI))
            .shadow_lg()
            .flex()
            .flex_col()
            .on_mouse_down_out(cx.listener(|this, _ev, _window, cx| {
                this.file_menu = None;
                cx.notify();
            }));
        if menu.renaming {
            card = card.child(Input::new(&self.rename_input)).child(
                item("rename-apply", "menu_file.rename")
                    .on_click(cx.listener(|this, _ev, window, cx| this.apply_rename(window, cx))),
            );
        } else {
            let target = menu.path.to_string_lossy().into_owned();
            // โฟลเดอร์ยังเปลี่ยนชื่อและลบจากแอปไม่ได้
            if !menu.is_dir {
                card = card.child(
                    item("menu-rename", "menu_file.rename").on_click(cx.listener(
                        |this, _ev, window, cx| {
                            this.start_rename(window, cx);
                        },
                    )),
                );
            }
            card = card.child(item("menu-icon", "ui.choose_icon").on_click(cx.listener(
                move |this, _ev, window, cx| {
                    this.open_icon_picker(target.clone(), window, cx);
                },
            )));
            if !menu.is_dir {
                card = card.child(
                    item("menu-delete", "menu_file.delete")
                        .text_color(colors.danger)
                        .on_click(cx.listener(|this, _ev, window, cx| {
                            this.trash_file(window, cx);
                        })),
                );
            }
        }
        Some(deferred(anchored().position(menu.at).snap_to_window().child(card)).into_any_element())
    }
}
