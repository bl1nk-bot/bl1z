//! หน้าการกู้คืนข้อมูล (`bl1z history:open`): เลือกเวอร์ชันเดิมของโน้ตที่เปิดอยู่ ดู และคืนค่า

use super::EditorView;
use crate::metrics;
use crate::palette::Palette;
use bl1z_core::{history, DocumentStore};
use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, SharedString, Window};
use std::path::{Path, PathBuf};

const PREVIEW_LINES: usize = 12;

pub struct Recovery {
    /// (ข้อความแสดงเวลา, สำเนา) ใหม่สุดก่อน
    versions: Vec<(String, PathBuf)>,
    selected: usize,
    preview: String,
}

fn preview_of(copy: &Path) -> String {
    match std::fs::read_to_string(copy) {
        Ok(text) => text
            .lines()
            .take(PREVIEW_LINES)
            .collect::<Vec<_>>()
            .join("\n"),
        Err(error) => error.to_string(),
    }
}

impl EditorView {
    pub(super) fn open_recovery(&mut self) -> Result<String, String> {
        let (Some(root), Some(path)) = (&self.settings.workspace.root, &self.current_path) else {
            return Err("no file is active in the app".into());
        };
        let versions: Vec<_> = history::versions(Path::new(root), Path::new(path))
            .into_iter()
            .map(|(stamp, copy)| {
                let when = i64::try_from(stamp)
                    .ok()
                    .and_then(|ms| jiff::Timestamp::from_millisecond(ms).ok())
                    .map_or_else(
                        || stamp.to_string(),
                        |t| {
                            t.to_zoned_datetime(jiff::tz::TimeZone::system())
                                .strftime("%Y-%m-%d %H:%M:%S")
                                .to_string()
                        },
                    );
                (when, copy)
            })
            .collect();
        let preview = versions
            .first()
            .map_or_else(String::new, |(_, copy)| preview_of(copy));
        self.recovery = Some(Recovery {
            versions,
            selected: 0,
            preview,
        });
        Ok(String::new())
    }

    fn select_version(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(recovery) = &mut self.recovery {
            if let Some((_, copy)) = recovery.versions.get(index) {
                recovery.preview = preview_of(copy);
                recovery.selected = index;
            }
        }
        cx.notify();
    }

    fn restore_version(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(copy) = self
            .recovery
            .as_ref()
            .and_then(|r| r.versions.get(r.selected))
            .map(|(_, copy)| copy.clone())
        else {
            return;
        };
        // งานค้างต้องถูกบันทึกก่อน (จะกลายเป็นเวอร์ชันหนึ่งในประวัติ ไม่หาย)
        if self.dirty {
            self.flush(cx);
        }
        if self.dirty {
            return;
        }
        let (Some(root), Some(path)) = (
            self.settings.workspace.root.clone(),
            self.current_path.clone(),
        ) else {
            return;
        };
        let restored = std::fs::read_to_string(copy)
            .map_err(|e| e.to_string())
            .and_then(|text| {
                DocumentStore::new(root)
                    .write_text(Path::new(&path), &text, true)
                    .map_err(|e| e.to_string())
            });
        match restored {
            Ok(()) => {
                self.recovery = None;
                self.open_document(Path::new(&path), window, cx);
            }
            Err(error) => self.report_failure("notice.save_failed", &[("file", &path)], &error),
        }
        cx.notify();
    }

    pub(super) fn recovery_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let recovery = self.recovery.as_ref()?;
        let colors = Palette::from(cx);
        let chip = |id: SharedString, label: String, active: bool| {
            div()
                .id(id)
                .cursor_pointer()
                .px(px(metrics::SPACE_SM))
                .py(px(metrics::SPACE_XS))
                .rounded(px(metrics::RADIUS_SM))
                .text_size(px(metrics::FONT_UI))
                .text_color(if active { colors.accent } else { colors.muted })
                .child(SharedString::from(label))
        };
        let text = |key: &str| self.i18n.t(key).to_owned();
        let versions = recovery
            .versions
            .iter()
            .enumerate()
            .map(|(index, (when, _))| {
                chip(
                    format!("version-{index}").into(),
                    when.clone(),
                    index == recovery.selected,
                )
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.select_version(index, cx);
                }))
            });
        let empty = recovery.versions.is_empty();
        Some(
            div()
                .mx(px(metrics::SPACE_MD))
                .mb(px(metrics::SPACE_SM))
                .p(px(metrics::SPACE_SM))
                .bg(colors.popover)
                .text_color(colors.popover_text)
                .border_1()
                .border_color(colors.border)
                .rounded(px(metrics::RADIUS_MD))
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(metrics::SPACE_XS))
                .child(
                    div()
                        .text_size(px(metrics::FONT_UI))
                        .child(SharedString::from(text(if empty {
                            "recovery.empty"
                        } else {
                            "recovery.title"
                        }))),
                )
                .child(div().flex().flex_row().flex_wrap().children(versions))
                .child(
                    div()
                        .text_size(px(metrics::FONT_UI))
                        .text_color(colors.muted)
                        .child(SharedString::from(recovery.preview.clone())),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(metrics::SPACE_SM))
                        .children((!empty).then(|| {
                            chip("restore".into(), text("recovery.restore"), true).on_click(
                                cx.listener(|this, _ev, window, cx| {
                                    this.restore_version(window, cx);
                                }),
                            )
                        }))
                        .child(
                            chip("recovery-close".into(), text("recovery.close"), false).on_click(
                                cx.listener(|this, _ev, _window, cx| {
                                    this.recovery = None;
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .into_any_element(),
        )
    }
}
