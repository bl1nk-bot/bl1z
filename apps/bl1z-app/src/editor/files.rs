//! แถบไฟล์ของ vault และปุ่มเปิดโฟลเดอร์

use super::EditorView;
use crate::icons;
use crate::metrics;
use crate::palette::Palette;
use gpui::prelude::*;
use gpui::{div, px, uniform_list, AnyElement, Context, PathPromptOptions, SharedString, Window};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const INDENT: f32 = 14.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// path จากราก vault
    path: PathBuf,
    depth: usize,
    is_dir: bool,
}

/// ชนิดที่แอปเปิดได้ (ไฟล์อื่นอยู่ในโฟลเดอร์ต่อไปแต่ไม่แสดง)
fn is_table(path: &Path) -> bool {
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
        if self.table_open {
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
            self.settings.workspace.table = Some(entry.path.to_string_lossy().into_owned());
            if let Err(error) = self.settings.save() {
                self.report_failure("notice.settings_save_failed", &[], &error);
            }
            self.view_index = 0;
            if self.table_open {
                self.load_view(cx);
            } else {
                self.toggle_table(window, cx);
            }
        } else {
            self.open_document(&entry.path, window, cx);
        }
        cx.notify();
    }

    /// เลือกโฟลเดอร์ด้วยหน้าต่างของระบบแล้วเปิดเป็น vault
    fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn file_tree(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = Palette::from(cx);
        let open_folder = div()
            .id("open-folder")
            .cursor_pointer()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics::SPACE_SM))
            .px(px(metrics::SPACE_SM))
            .py(px(metrics::SPACE_XS))
            .rounded(px(metrics::RADIUS_SM))
            .text_size(px(metrics::FONT_UI))
            .text_color(colors.sidebar_text)
            .child(
                icons::in_app(
                    icons::AppIcon::OpenFolder,
                    icons::IconState::Idle,
                    self.settings.icons.style,
                )
                .size(px(metrics::icon_px(metrics::FONT_UI)))
                .text_color(colors.sidebar_text),
            )
            .child(SharedString::from(
                self.i18n.t("files.open_folder").to_owned(),
            ))
            .on_click(cx.listener(|this, _ev, window, cx| this.choose_folder(window, cx)));

        let rows = uniform_list(
            "file-tree",
            self.files.len(),
            cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                let colors = Palette::from(cx);
                range
                    .filter_map(|index| {
                        let entry = this.files.get(index)?;
                        let active = this.shown_file() == Some(entry.path.as_path());
                        let name = if entry.path.extension().is_some_and(|e| e == "md") {
                            entry.path.file_stem()
                        } else {
                            entry.path.file_name()
                        };
                        let mark = match (entry.is_dir, this.expanded.contains(&entry.path)) {
                            (true, true) => "▾ ",
                            (true, false) => "▸ ",
                            (false, _) => "   ",
                        };
                        let label = format!("{mark}{}", name.unwrap_or_default().to_string_lossy());
                        Some(
                            div()
                                .id(SharedString::from(format!("file-{index}")))
                                .cursor_pointer()
                                .w_full()
                                .pl(px(metrics::SPACE_SM + INDENT * entry.depth as f32))
                                .py(px(metrics::SPACE_XS))
                                .rounded(px(metrics::RADIUS_SM))
                                .text_size(px(metrics::FONT_UI))
                                .text_color(colors.sidebar_text)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .when(active, |row| row.bg(colors.selection))
                                .child(SharedString::from(label))
                                .on_click(cx.listener(move |this, _ev, window, cx| {
                                    this.open_entry(index, window, cx);
                                })),
                        )
                    })
                    .collect()
            }),
        )
        .flex_1();

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(metrics::SPACE_XS))
            .pt(px(metrics::SPACE_MD))
            .child(open_folder)
            .child(rows)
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
