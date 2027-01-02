//! แดชบอร์ด: ภาพรวมของ vault โครงตามตัวอย่างที่เจ้าของบันทึกไว้
//! (การ์ดตัวเลขใบแรกถมสีเน้น, กราฟแท่ง, รายการด้านล่าง) สีมาจากธีมทั้งหมด

use super::ui::chrome;
use super::EditorView;
use crate::icons::AppIcon;
use crate::metrics;
use crate::palette::Palette;
use bl1z_core::overview::{self, Overview};
use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, Div, SharedString, Stateful, Window};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const CHART: f32 = 96.0;
const NUMBER: f32 = 32.0;
const TITLE: f32 = 24.0;

/// None = ปิดอยู่; ข้างในว่าง = กำลังคำนวณ
pub type Dashboard = Option<Option<Rc<Result<Overview, String>>>>;

fn card(colors: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(metrics::SPACE_SM))
        .p(px(metrics::SPACE_LG))
        .rounded(px(metrics::RADIUS_LG))
        .bg(colors.surface)
        .min_w_0()
}

fn heading(text: String) -> Div {
    div()
        .text_size(px(metrics::FONT_UI))
        .child(SharedString::from(text))
}

fn small(colors: &Palette, text: String) -> Div {
    div()
        .text_size(px(metrics::FONT_UI))
        .text_color(colors.muted)
        .child(SharedString::from(text))
}

fn titled(icon: AppIcon, text: String, color: gpui::Hsla) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(metrics::SPACE_SM))
        .child(chrome(icon).size(px(16.)).text_color(color))
        .child(heading(text))
}

fn row() -> Div {
    div().flex().flex_row().gap(px(metrics::SPACE_MD))
}

fn name_of(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

impl EditorView {
    pub(super) fn toggle_dashboard(&mut self, cx: &mut Context<Self>) {
        if self.dashboard.is_some() {
            self.dashboard = None;
        } else {
            self.table_open = false;
            self.table_loads.cancel();
            self.dashboard = Some(None);
            self.load_dashboard(cx);
        }
        cx.notify();
    }

    /// อ่าน vault บน thread เบื้องหลัง หน้าจอไม่ค้าง
    fn load_dashboard(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.settings.workspace.root.clone() else {
            return;
        };
        // งานที่ยังไม่ได้บันทึกต้องถูกนับด้วย
        if self.dirty {
            self.flush(cx);
        }
        let task = cx
            .background_executor()
            .spawn(async move { overview::collect(Path::new(&root)) });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.dashboard.is_some() {
                    if let Err(error) = &found {
                        bl1z_core::log::write(error);
                    }
                    this.dashboard = Some(Some(Rc::new(found)));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn jump_to(
        &mut self,
        path: &Path,
        line: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_document(path, window, cx);
        if let Some(line) = line {
            self.goto_line(line.saturating_sub(1) as u32, window, cx);
        }
    }

    /// รายการในการ์ด: แถวกดได้ หรือข้อความว่าง
    fn list_card(
        &self,
        colors: &Palette,
        icon: AppIcon,
        title: &str,
        rows: Vec<Stateful<Div>>,
    ) -> Div {
        let empty = rows.is_empty();
        card(colors)
            .flex_1()
            .gap(px(2.))
            .child(
                titled(icon, self.i18n.t(title).to_owned(), colors.muted).pb(px(metrics::SPACE_XS)),
            )
            .children(rows)
            .children(empty.then(|| small(colors, self.i18n.t("dashboard.nothing").to_owned())))
    }

    fn entry(
        colors: &Palette,
        id: String,
        icon: AnyElement,
        label: String,
        detail: String,
    ) -> Stateful<Div> {
        let hover = colors.selection;
        div()
            .id(SharedString::from(id))
            .cursor_pointer()
            .flex()
            .flex_row()
            .justify_between()
            .gap(px(metrics::SPACE_SM))
            .px(px(metrics::SPACE_SM))
            .py(px(metrics::SPACE_XS))
            .rounded(px(metrics::RADIUS_SM))
            .hover(move |r| r.bg(hover))
            .text_size(px(metrics::FONT_UI))
            .items_center()
            .child(div().flex_shrink_0().child(icon))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(SharedString::from(label)),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(colors.muted)
                    .child(SharedString::from(detail)),
            )
    }

    fn stats(&self, colors: &Palette, data: &Overview) -> Div {
        let t = |key: &str| self.i18n.t(key).to_owned();
        let count = |key: &str, n: usize| self.i18n.format(key, &[("count", &n.to_string())]);
        let stat = |icon: AppIcon, title: String, value: usize, note: String, filled: bool| {
            card(colors)
                .flex_1()
                // ใบแรกถมสีเน้นให้สายตาเริ่มที่นี่
                .when(filled, |c| {
                    c.bg(colors.accent)
                        .border_color(colors.accent)
                        .text_color(colors.on_accent)
                })
                .child(titled(
                    icon,
                    title,
                    if filled {
                        colors.on_accent
                    } else {
                        colors.muted
                    },
                ))
                .child(
                    div()
                        .text_size(px(NUMBER))
                        .line_height(px(NUMBER + 4.))
                        .child(value.to_string()),
                )
                .child(
                    div()
                        .text_size(px(metrics::FONT_UI))
                        .when(!filled, |d| d.text_color(colors.muted))
                        .min_h(px(16.))
                        .child(SharedString::from(note)),
                )
        };
        row()
            .child(stat(
                AppIcon::Document,
                t("dashboard.notes"),
                data.notes,
                count("dashboard.edited_week", data.edited_this_week()),
                true,
            ))
            .child(stat(
                AppIcon::CheckboxChecked,
                t("dashboard.open_tasks"),
                data.open_tasks,
                count("dashboard.done_count", data.done_tasks),
                false,
            ))
            .child(stat(
                AppIcon::TableFile,
                t("dashboard.tables"),
                data.tables.len(),
                t("dashboard.tables_note"),
                false,
            ))
            .child(stat(
                AppIcon::LinkProperty,
                t("dashboard.broken_links"),
                data.unresolved,
                if data.unreadable == 0 {
                    String::new()
                } else {
                    count("dashboard.unreadable", data.unreadable)
                },
                false,
            ))
    }

    fn charts(&self, colors: &Palette, data: &Overview) -> Div {
        let most = data
            .activity
            .iter()
            .map(|(_, n)| *n)
            .max()
            .unwrap_or(0)
            .max(1);
        let last = data.activity.len().saturating_sub(1);
        let bars = data.activity.iter().enumerate().map(|(index, (day, n))| {
            let height = CHART * *n as f32 / most as f32;
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_end()
                .gap(px(metrics::SPACE_XS))
                .child(
                    div()
                        .w_full()
                        .max_w(px(28.))
                        .h(px(height.max(4.)))
                        .rounded(px(6.))
                        .bg(if index == last {
                            colors.accent
                        } else if *n == 0 {
                            colors.border
                        } else {
                            colors.muted
                        }),
                )
                .child(small(colors, day.get(8..).unwrap_or_default().to_owned()))
        });
        let total = data.open_tasks + data.done_tasks;
        let percent = (data.done_tasks * 100).checked_div(total).unwrap_or(0);
        let t = |key: &str| self.i18n.t(key).to_owned();
        row()
            .child(
                card(colors)
                    .flex_grow(1.0)
                    .flex_basis(px(360.))
                    .child(heading(t("dashboard.activity")))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(metrics::SPACE_XS))
                            .h(px(CHART + 24.))
                            .children(bars),
                    ),
            )
            .child(
                card(colors)
                    .flex_basis(px(180.))
                    .child(heading(t("dashboard.progress")))
                    .child(
                        div()
                            .text_size(px(NUMBER))
                            .line_height(px(NUMBER + 4.))
                            .child(format!("{percent}%")),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(10.))
                            .rounded(px(5.))
                            .bg(colors.border)
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(percent as f32 / 100.))
                                    .rounded(px(5.))
                                    .bg(colors.accent),
                            ),
                    )
                    .child(small(
                        colors,
                        self.i18n.format(
                            "dashboard.progress_note",
                            &[
                                ("done", &data.done_tasks.to_string()),
                                ("total", &total.to_string()),
                            ],
                        ),
                    )),
            )
    }

    fn lists(&self, colors: &Palette, data: &Overview, cx: &mut Context<Self>) -> [Div; 2] {
        let folder = |path: &Path| {
            path.parent()
                .map_or_else(String::new, |p| p.to_string_lossy().into_owned())
        };
        let recent = data
            .recent
            .iter()
            .enumerate()
            .map(|(i, path)| {
                let open: PathBuf = path.clone();
                Self::entry(
                    colors,
                    format!("recent-{i}"),
                    self.path_icon(path, false, 18., colors.muted),
                    name_of(path),
                    folder(path),
                )
                .on_click(cx.listener(move |this, _ev, window, cx| {
                    this.jump_to(&open, None, window, cx);
                }))
            })
            .collect();
        let tasks = data
            .tasks
            .iter()
            .enumerate()
            .map(|(i, task)| {
                let (open, line) = (task.path.clone(), task.line);
                Self::entry(
                    colors,
                    format!("task-{i}"),
                    chrome(AppIcon::CheckboxUnchecked)
                        .size(px(16.))
                        .text_color(colors.muted)
                        .into_any_element(),
                    task.text.clone(),
                    name_of(&task.path),
                )
                .on_click(cx.listener(move |this, _ev, window, cx| {
                    this.jump_to(&open, Some(line), window, cx);
                }))
            })
            .collect();
        let tables = data
            .tables
            .iter()
            .enumerate()
            .map(|(i, path)| {
                let open = path.clone();
                let kind = path
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_uppercase();
                Self::entry(
                    colors,
                    format!("table-{i}"),
                    self.path_icon(path, false, 18., colors.muted),
                    name_of(path),
                    kind,
                )
                .on_click(cx.listener(move |this, _ev, window, cx| {
                    this.open_table(&open, window, cx);
                }))
            })
            .collect();
        let tags = data
            .tags
            .iter()
            .enumerate()
            .map(|(i, (tag, n))| {
                let query = format!("#{tag}");
                Self::entry(
                    colors,
                    format!("tag-{i}"),
                    chrome(AppIcon::MultiSelectProperty)
                        .size(px(16.))
                        .text_color(colors.muted)
                        .into_any_element(),
                    query.clone(),
                    n.to_string(),
                )
                .on_click(cx.listener(move |this, _ev, window, cx| {
                    this.search_open = true;
                    let query = query.clone();
                    this.search_input
                        .update(cx, |state, cx| state.set_value(query, window, cx));
                    this.run_search(cx);
                }))
            })
            .collect();
        [
            row()
                .child(self.list_card(colors, AppIcon::History, "dashboard.recent", recent))
                .child(self.list_card(colors, AppIcon::CheckboxChecked, "dashboard.tasks", tasks)),
            row()
                .child(self.list_card(colors, AppIcon::TableFile, "dashboard.tables", tables))
                .child(self.list_card(
                    colors,
                    AppIcon::MultiSelectProperty,
                    "dashboard.tags",
                    tags,
                )),
        ]
    }

    pub(super) fn dashboard_page(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let loaded = self.dashboard.as_ref()?;
        let colors = Palette::from(cx);
        let message = |key: &str| small(&colors, self.i18n.t(key).to_owned()).into_any_element();
        let Some(root) = self.settings.workspace.root.as_deref() else {
            return Some(message("dashboard.no_vault"));
        };
        let data = match loaded.as_deref() {
            None => return Some(message("view.loading")),
            Some(Err(_)) => return Some(message("table.vault_failed")),
            Some(Ok(data)) => data,
        };
        let [recent, tables] = self.lists(&colors, data, cx);
        Some(
            div()
                .id("dashboard")
                .size_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(metrics::SPACE_MD))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(TITLE))
                                .child(SharedString::from(self.i18n.t("nav.dashboard").to_owned())),
                        )
                        .child(small(&colors, name_of(Path::new(root)))),
                )
                .child(self.stats(&colors, data).flex_none())
                .child(self.charts(&colors, data).flex_none())
                .child(recent.flex_none())
                .child(tables.flex_none())
                .into_any_element(),
        )
    }
}
