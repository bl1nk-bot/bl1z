//! แถบไฟล์ของ vault แบบต้นไม้: ลูกศรกางโฟลเดอร์ เส้นไกด์บอกชั้น แถบปุ่มด้านบน ชื่อ vault ด้านล่าง

use super::ui::chrome;
use super::EditorView;
use crate::icons::AppIcon;
use crate::metrics;
use crate::palette::Palette;
use gpui::component::tooltip::Tooltip;
use gpui::prelude::*;
use gpui::{
    div, px, uniform_list, AnyElement, Context, MouseButton, PathPromptOptions, SharedString,
    Window,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const INDENT: f32 = 16.0;
const ROW: f32 = 30.0;
const GLYPH: f32 = 18.0;
const CHEVRON: f32 = 12.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// path จากราก vault
    path: PathBuf,
    depth: usize,
    is_dir: bool,
}

/// ชนิดที่แอปเปิดได้ (ไฟล์อื่นอยู่ในโฟลเดอร์ต่อไปแต่ไม่แสดง)
pub(super) fn is_table(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "base" | "csv" | "tsv"))
}

fn is_supported(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "md") || is_table(path)
}

/// รายการที่มองเห็น: อ่านเฉพาะโฟลเดอร์ที่กางอยู่ โฟลเดอร์ก่อนไฟล์ ข้ามชื่อขึ้นต้น `.` และลิงก์สัญลักษณ์
fn list(root: &Path, expanded: &BTreeSet<PathBuf>) -> Vec<Entry> {
    fn walk(
        root: &Path,
        dir: &Path,
        depth: usize,
        expanded: &BTreeSet<PathBuf>,
        out: &mut Vec<Entry>,
    ) {
        let Ok(read) = std::fs::read_dir(root.join(dir)) else {
            return;
        };
        let mut found: Vec<(bool, String, PathBuf)> = read
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let kind = entry.file_type().ok()?;
                let path = dir.join(entry.file_name());
                let shown = !name.starts_with('.')
                    && (kind.is_dir() || (kind.is_file() && is_supported(&path)));
                shown.then(|| (!kind.is_dir(), name.to_lowercase(), path))
            })
            .collect();
        found.sort();
        for (is_file, _, path) in found {
            out.push(Entry {
                path: path.clone(),
                depth,
                is_dir: !is_file,
            });
            if !is_file && expanded.contains(&path) {
                walk(root, &path, depth + 1, expanded, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, Path::new(""), 0, expanded, &mut out);
    out
}

impl EditorView {
    /// ไฟล์ที่กำลังแสดง: ตารางเมื่อเปิดหน้าตาราง ไม่งั้นโน้ตที่แก้อยู่
    pub(super) fn shown_file(&self) -> Option<&Path> {
        let table = self.settings.workspace.table.as_deref();
        if self.dashboard.is_some() {
            None
        } else if self.table_open {
            table.map(Path::new)
        } else {
            self.current_path.as_deref().map(Path::new)
        }
    }

    /// อ่านรายการไฟล์ใหม่ (ตอนเปิด vault กางโฟลเดอร์ และรอบตรวจไฟล์)
    pub(super) fn refresh_files(&mut self, cx: &mut Context<Self>) {
        let files = self
            .settings
            .workspace
            .root
            .as_deref()
            .map_or_else(Vec::new, |root| list(Path::new(root), &self.expanded));
        let chosen = self
            .settings
            .workspace
            .root
            .as_deref()
            .map(|root| bl1z_core::state::icons(Path::new(root)));
        let chosen = match chosen {
            Some(Ok(chosen)) => chosen,
            Some(Err(error)) => {
                bl1z_core::log::write(&error);
                Default::default()
            }
            None => Default::default(),
        };
        let color_packs = plugin::icons::packs()
            .into_iter()
            .filter(|pack| pack.color)
            .map(|pack| pack.id)
            .collect();
        if color_packs != self.color_packs {
            self.color_packs = color_packs;
            cx.notify();
        }
        if chosen != self.custom_icons {
            self.custom_icons = chosen;
            cx.notify();
        }
        if files != self.files {
            self.files = files;
            cx.notify();
        }
    }

    fn open_entry(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.files.get(index).cloned() else {
            return;
        };
        if entry.is_dir {
            if !self.expanded.remove(&entry.path) {
                self.expanded.insert(entry.path);
            }
            self.refresh_files(cx);
        } else if is_table(&entry.path) {
            self.open_table(&entry.path, window, cx);
        } else {
            self.open_document(&entry.path, window, cx);
        }
        cx.notify();
    }

    /// เปิดไฟล์ตาราง (จากต้นไม้หรือแดชบอร์ด)
    pub(super) fn open_table(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.workspace.table = Some(path.to_string_lossy().into_owned());
        if let Err(error) = self.settings.save() {
            self.report_failure("notice.settings_save_failed", &[], &error);
        }
        self.settings_page = None;
        self.dashboard = None;
        self.view_index = 0;
        if self.table_open {
            self.load_view(cx);
        } else {
            self.toggle_table(window, cx);
        }
    }

    /// สร้างโน้ต `Untitled` ที่รากของ vault แล้วเปิด
    fn new_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.settings.workspace.root.clone() else {
            self.choose_folder(window, cx);
            return;
        };
        let mut path = PathBuf::from("Untitled.md");
        let mut n = 1;
        while Path::new(&root).join(&path).exists() {
            path = PathBuf::from(format!("Untitled {n}.md"));
            n += 1;
        }
        let created = bl1z_core::DocumentStore::new(root).write_text(&path, "", false);
        if let Err(error) = created {
            let file = path.display().to_string();
            self.report_failure("notice.save_failed", &[("file", &file)], &error);
        } else {
            self.refresh_files(cx);
            self.open_document(&path, window, cx);
        }
        cx.notify();
    }

    /// เลือกโฟลเดอร์ด้วยหน้าต่างของระบบแล้วเปิดเป็น vault
    pub(super) fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = chosen.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let opened = match result {
                    Ok(Ok(Some(paths))) => match paths.into_iter().next() {
                        Some(path) => path
                            .canonicalize()
                            .map_err(|e| e.to_string())
                            .and_then(|path| this.switch_vault(&path, window, cx)),
                        None => Ok(()),
                    },
                    // ผู้ใช้กดยกเลิก
                    Ok(Ok(None)) | Err(_) => Ok(()),
                    Ok(Err(error)) => Err(error.to_string()),
                };
                if let Err(error) = opened {
                    this.report_failure("notice.folder_failed", &[], &error);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn tree_row(&self, index: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let entry = self.files.get(index)?;
        let colors = Palette::from(cx);
        let active = self.shown_file() == Some(entry.path.as_path());
        let name = if entry.is_dir {
            entry.path.file_name()
        } else {
            entry.path.file_stem()
        };
        let chevron = entry.is_dir.then(|| {
            let icon = if self.expanded.contains(&entry.path) {
                AppIcon::ChevronDown
            } else {
                AppIcon::ChevronRight
            };
            chrome(icon).size(px(CHEVRON)).text_color(colors.muted)
        });
        let tint = if active { colors.accent } else { colors.muted };
        let icon = self.path_icon(&entry.path, entry.is_dir, GLYPH, tint);
        // หนึ่งช่องต่อชั้น เส้นซ้ายของช่องคือเส้นไกด์ของโฟลเดอร์แม่
        let guides = (0..entry.depth).map(|_| {
            div()
                .flex_shrink_0()
                .ml(px(CHEVRON / 2.))
                .w(px(INDENT - CHEVRON / 2.))
                .h_full()
                .border_l_1()
                .border_color(colors.border)
        });
        let (picked, picked_dir) = (entry.path.clone(), entry.is_dir);
        let accent = colors.accent;
        Some(
            div()
                .id(SharedString::from(format!("file-{index}")))
                .cursor_pointer()
                .tab_index(0)
                .border_1()
                .border_color(gpui::transparent_black())
                .focus_visible(move |row| row.border_color(accent))
                .w_full()
                .h(px(ROW))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(metrics::SPACE_XS))
                .px(px(metrics::SPACE_XS))
                .rounded(px(metrics::RADIUS_MD))
                .text_size(px(metrics::FONT_UI))
                .text_color(colors.sidebar_text)
                .when(active, |row| row.bg(colors.selection))
                .hover(|row| row.bg(colors.surface))
                .children(guides)
                .child(div().flex_shrink_0().w(px(CHEVRON)).children(chevron))
                .child(div().flex_shrink_0().child(icon))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(SharedString::from(
                            name.unwrap_or_default().to_string_lossy().into_owned(),
                        )),
                )
                .on_click(cx.listener(move |this, _ev, window, cx| {
                    this.open_entry(index, window, cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &gpui::MouseDownEvent, _window, cx| {
                        this.file_menu = Some(super::file_menu::FileMenu {
                            path: picked.clone(),
                            is_dir: picked_dir,
                            at: ev.position,
                            renaming: false,
                        });
                        cx.notify();
                    }),
                )
                .into_any_element(),
        )
    }

    pub(super) fn file_tree(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = Palette::from(cx);
        let toolbar = div()
            .flex()
            .flex_row()
            .justify_center()
            .gap(px(metrics::SPACE_SM))
            .child(
                self.icon_button(
                    "new-note",
                    AppIcon::NewDocument,
                    self.i18n.t("ui.new_note").to_owned(),
                    false,
                    &colors,
                )
                .on_click(cx.listener(|this, _ev, window, cx| this.new_note(window, cx))),
            )
            .child(
                self.icon_button(
                    "collapse-all",
                    AppIcon::CollapseAll,
                    self.i18n.t("ui.collapse").to_owned(),
                    false,
                    &colors,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.expanded.clear();
                    this.refresh_files(cx);
                })),
            );

        let rows = uniform_list(
            "file-tree",
            self.files.len(),
            cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                range.filter_map(|index| this.tree_row(index, cx)).collect()
            }),
        )
        .flex_1();

        let vault_name = self.settings.workspace.root.as_deref().map_or_else(
            || self.i18n.t("files.open_folder").to_owned(),
            |root| {
                Path::new(root)
                    .file_name()
                    .map_or_else(|| root.to_owned(), |n| n.to_string_lossy().into_owned())
            },
        );
        let tip = self.i18n.t("files.open_folder").to_owned();
        let footer = div()
            .id("open-folder")
            .cursor_pointer()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics::SPACE_SM))
            .p(px(metrics::SPACE_SM))
            .rounded(px(metrics::RADIUS_MD))
            .bg(colors.surface)
            .text_size(px(metrics::FONT_UI))
            .text_color(colors.sidebar_text)
            .child(
                chrome(AppIcon::OpenFolder)
                    .size(px(GLYPH))
                    .text_color(colors.muted),
            )
            .child(SharedString::from(vault_name))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(|this, _ev, window, cx| this.choose_folder(window, cx)));

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(metrics::SPACE_XS))
            .pt(px(metrics::SPACE_SM))
            .child(toolbar)
            .child(rows)
            .child(footer)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::list;
    use std::collections::BTreeSet;

    // โฟลเดอร์ก่อนไฟล์ แสดงเฉพาะชนิดที่เปิดได้ และอ่านลึกลงไปเมื่อกางเท่านั้น
    #[test]
    fn lists_supported_files_and_expanded_folders_only() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::create_dir_all(root.join(".bl1z")).unwrap();
        for file in ["b.md", "A.base", "photo.png", "sub/c.md"] {
            std::fs::write(root.join(file), "").unwrap();
        }
        let names = |expanded: &BTreeSet<_>| -> Vec<String> {
            list(root, expanded)
                .into_iter()
                .map(|e| format!("{}{}", "  ".repeat(e.depth), e.path.display()))
                .collect()
        };
        assert_eq!(names(&BTreeSet::new()), ["sub", "A.base", "b.md"]);
        assert_eq!(
            names(&BTreeSet::from(["sub".into()])),
            ["sub", "  sub/c.md", "A.base", "b.md"]
        );
    }
}
