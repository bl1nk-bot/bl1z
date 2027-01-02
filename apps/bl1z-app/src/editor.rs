//! หน้าตา editor ของแอป (GPUI): sidebar + header + editor + autocomplete
//! + theme picker + document search (fuzzy/literal จาก bl1z-core)

use crate::actions::{
    AcceptCompletion, AcceptOrIndent, AcceptOrNewline, NextBookmark, OpenDaily, PrevBookmark,
    SaveDocument, SelectNext, SelectPrev, ToggleBookmark, ToggleBreakpoint, ToggleFind,
    TogglePreview, ToggleStar, ToggleTable,
};
use crate::palette::Palette;
use crate::settings::Settings;
use crate::views::ViewModel;
use crate::{autocomplete, icons, metrics, themes};

/// จำนวนแถวที่ popup แสดง — navigation ต้องวนไม่เกินนี้
const POPUP_ROWS: usize = 8;
use crate::formula_editor::FormulaEditor;
use base_view::asset::AssetIndex;
use base_view::card::card_cover;
use base_view::layout::{self, ViewKind};
use bl1z_core::complete::{
    CompletionEngine, Symbol, SymbolKind, cycle_index, token_prefix, word_candidates,
};
use bl1z_core::preview::BaseEmbed;
use bl1z_core::{DocumentStore, I18n, MarkerFile, MarkerKind, Markers, SourceSpec};
use gpui::component::WindowExt;
use gpui::component::input::{Editor, EditorState, Input, InputEvent, InputState, Position};
use gpui::component::notification::Notification;
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Entity, FocusHandle, Hsla, InteractiveElement, Render, SharedString,
    StatefulInteractiveElement, Subscription, Window, div, px,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[cfg(all(test, feature = "desktop-test"))]
mod close_tests;
mod dashboard;
mod file_menu;
mod files;
mod recovery;
mod remote;
mod screenshot;
mod settings_page;
mod settings_window;
mod ui;

/// แผงที่เปิดจากปุ่ม sidebar (เปิดได้ทีละแผง)
#[derive(Clone, Copy, PartialEq, Eq)]
enum SidePanel {
    None,
    Agent,
    Starred,
}

#[derive(Clone)]
struct SearchRow {
    path: PathBuf,
    filename: String,
    snippet: String,
}

pub struct EditorView {
    editor: Entity<EditorState>,
    engine: CompletionEngine,
    suggest: Vec<Symbol>,
    open: bool,
    selected: usize,
    side_panel: SidePanel,
    /// รายการในแผงดาว ตรวจไฟล์บนดิสก์ตอนเปิดแผงและตอนติด/ถอดดาว ไม่ใช่ทุกครั้งที่วาด
    starred: Vec<PathBuf>,
    /// หน้าตั้งค่าที่เปิดอยู่ (None = หน้าทำงานปกติ)
    settings_page: settings_page::Page,
    /// ช่องค้นของหน้าต่างตั้งค่า (สร้างใหม่ทุกครั้งที่เปิดหน้าต่าง)
    settings_search: Option<Entity<InputState>>,
    settings_sub: Option<gpui::Subscription>,
    settings_window: Option<gpui::AnyWindowHandle>,
    main_window: gpui::AnyWindowHandle,
    file_menu: Option<file_menu::FileMenu>,
    rename_input: Entity<InputState>,
    /// focus ของหน้าต่างเมื่อไม่มีช่องกรอก ให้ Esc ทำงาน
    root_focus: FocusHandle,
    /// ข้อความแจ้งผลสำเร็จ (คนละสีกับ error)
    pending_info: Vec<String>,
    _rename_sub: Subscription,
    search_open: bool,
    search_input: Entity<InputState>,
    find_open: bool,
    find_input: Entity<InputState>,
    find_replacement: Entity<InputState>,
    search_results: Vec<SearchRow>,
    /// รอบการค้นเบื้องหลัง
    search_loads: TableLoads,
    /// โน้ตที่ค้นไม่ได้เพราะส่วนหัวเสีย
    search_skipped: Vec<String>,
    /// เตือนแล้วว่าปิดจะเสียข้อความที่บันทึกไม่ได้ ปิดอีกครั้งคือยืนยัน
    close_warned: bool,
    table_open: bool,
    /// วิวที่เตรียมแล้ว (table, cards, list, kanban, map) ของไฟล์ใน workspace.table
    view: Option<Rc<ViewModel>>,
    /// ความกว้างพื้นที่การ์ดที่วัดได้ล่าสุด ส่งต่อให้การโหลดวิวครั้งถัดไป
    cards_width: f32,
    /// ชื่อวิวทั้งหมดใน `.base` สำหรับตัวสลับวิว (ว่าง = ไม่ใช่ `.base`)
    view_names: Vec<String>,
    view_index: usize,
    table_note: Option<String>,
    /// กล่องแก้สูตรที่เปิดอยู่
    formula_editor: Option<FormulaEditor>,
    /// รอบการโหลดวิวเบื้องหลัง (ทิ้งผลของรอบเก่า)
    table_loads: TableLoads,
    /// ข้อความแจ้งที่รอแสดงเป็น notification มุมจอ (ส่งออกตอน render ถัดไป)
    pending_notices: Vec<String>,
    /// โหมดอ่านอย่างเดียว: markdown ที่แปลงจากข้อความใน EditorState ปัจจุบัน
    preview_open: bool,
    /// ผลแปลง IR ของข้อความที่กำลังแสดง (cache ตามข้อความ — ไม่ parse ซ้ำทุกเฟรม)
    preview_doc: Option<(String, Result<Vec<bl1z_core::preview::Line>, String>)>,
    /// ตาราง base ที่ฝังในโน้ตที่กำลังดู (ยังไม่มีในนี้ = กำลังโหลด)
    embeds: HashMap<BaseEmbed, EmbedView>,
    /// frontmatter ของเอกสารที่เปิดอยู่ — เขียนกลับทั้งบล็อกตอน save
    current_frontmatter: std::collections::BTreeMap<String, bl1z_core::PropertyValue>,
    table_focus: FocusHandle,
    /// focus ของหน้า preview — สลับไปแล้วคีย์ลัดระดับ Editor ยังใช้ได้
    preview_focus: FocusHandle,
    markers: Markers,
    /// markers.json — ไฟล์เสียจะถูกล็อกไม่ให้บันทึกทับ
    marker_file: MarkerFile,
    current_path: Option<String>,
    dashboard: dashboard::Dashboard,
    /// ไอคอนที่ผู้ใช้เลือก และ path ที่กำลังเลือกไอคอนอยู่
    custom_icons: std::collections::BTreeMap<String, String>,
    icon_target: Option<String>,
    /// id ของชุดไอคอนที่เป็นภาพสี
    color_packs: std::collections::BTreeSet<String>,
    icon_search: Entity<InputState>,
    all_icons: Rc<Vec<String>>,
    _icon_sub: Subscription,
    /// รายการในแถบไฟล์ และโฟลเดอร์ที่กางอยู่
    files: Vec<files::Entry>,
    expanded: std::collections::BTreeSet<PathBuf>,
    /// หน้าการกู้คืนข้อมูลที่เปิดอยู่
    recovery: Option<recovery::Recovery>,
    /// โน้ตที่เปิดเป็นแท็บ
    tabs: Vec<PathBuf>,
    /// การเปิดครั้งถัดไปสร้างแท็บใหม่แทนการแทนแท็บปัจจุบัน
    new_tab: bool,
    /// มีการแก้ที่ยังไม่ถูกเขียนลงดิสก์
    dirty: bool,
    /// ลายนิ้วมือของไฟล์ตอนเปิด/หลังเขียนสำเร็จ — กันเขียนทับงานที่คนอื่นแก้
    saved_fingerprint: Option<bl1z_core::Fingerprint>,
    /// รอบของ autosave (ทิ้งรอบเก่าเมื่อมีการแก้ใหม่)
    autosave_tick: u64,
    settings: Settings,
    i18n: I18n,
    _sub: Subscription,
    _search_sub: Subscription,
    _find_sub: Subscription,
}

impl EditorView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, settings: Settings) -> Self {
        let i18n = I18n::with_builtin(settings.locale.clone());
        let text = |key: &str| SharedString::from(i18n.t(key).to_owned());
        let editor =
            cx.new(|cx| EditorState::new(window, cx).placeholder(text("editor.placeholder")));
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(text("search.placeholder")));
        let find_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(text("find.placeholder")));
        let find_replacement =
            cx.new(|cx| InputState::new(window, cx).placeholder(text("find.replace")));

        let rename_input = cx.new(|cx| InputState::new(window, cx));
        let rename_sub = cx.subscribe_in(
            &rename_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.apply_rename(window, cx);
                }
            },
        );
        let icon_search =
            cx.new(|cx| InputState::new(window, cx).placeholder(text("ui.search_icons")));
        let icon_sub = cx.subscribe(&icon_search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let engine = CompletionEngine::new(autocomplete::default_symbols());
        let marker_file = MarkerFile::open(marker_store_path());
        // ไฟล์ markers เสียตอนเปิด: ลง log เท่านั้น ผู้ใช้เห็นเมื่อการบันทึกครั้งถัดไปไม่สำเร็จ
        if let Some(error) = marker_file.load_error() {
            bl1z_core::log::write(error);
        }
        let sub = cx.subscribe(&editor, |this, _input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.dirty = true;
                this.close_warned = false;
                this.schedule_autosave(cx);
                this.refresh(cx);
            }
        });
        let search_sub = cx.subscribe(&search_input, |this, _input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.run_search(cx);
            }
        });
        let find_sub = cx.subscribe(&find_input, |this, _input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) && this.find_open {
                this.apply_find_query(cx);
            }
        });

        // ปิดหน้าต่างเขียน = บันทึกก่อน แล้วปิดหน้าต่างตั้งค่าตาม ไม่ให้ค้างโดดเดี่ยว
        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            let Some(this) = this.upgrade() else {
                return true;
            };
            let (close, settings) = this.update(cx, |this, cx| {
                (this.save_before_leaving(cx), this.settings_window)
            });
            if close && let Some(settings) = settings {
                let _ = settings.update(cx, |_, window, _| window.remove_window());
            }
            close
        });
        // ออกจากแอปทางอื่น (คีย์ของระบบ, รีสตาร์ต) ก็ต้องบันทึกก่อน
        cx.on_app_quit(|this, cx| {
            this.save_before_leaving(cx);
            async {}
        })
        .detach();

        Self {
            editor,
            engine,
            suggest: Vec::new(),
            open: false,
            selected: 0,
            side_panel: SidePanel::None,
            starred: Vec::new(),
            settings_page: settings_page::Page::Appearance,
            settings_search: None,
            settings_sub: None,
            settings_window: None,
            main_window: window.window_handle(),
            file_menu: None,
            rename_input,
            root_focus: cx.focus_handle(),
            pending_info: Vec::new(),
            _rename_sub: rename_sub,
            search_open: false,
            search_input,
            find_open: false,
            find_input,
            find_replacement,
            search_results: Vec::new(),
            search_loads: TableLoads::default(),
            search_skipped: Vec::new(),
            close_warned: false,
            table_open: false,
            view: None,
            cards_width: crate::views::DEFAULT_CARDS_WIDTH,
            view_names: Vec::new(),
            view_index: 0,
            table_note: None,
            formula_editor: None,
            table_loads: TableLoads::default(),
            pending_notices: Vec::new(),
            preview_open: false,
            preview_doc: None,
            embeds: HashMap::new(),
            current_frontmatter: Default::default(),
            table_focus: cx.focus_handle(),
            preview_focus: cx.focus_handle(),
            markers: Markers::default(),
            marker_file,
            current_path: None,
            dashboard: None,
            custom_icons: Default::default(),
            icon_target: None,
            color_packs: Default::default(),
            icon_search,
            all_icons: Default::default(),
            _icon_sub: icon_sub,
            files: Vec::new(),
            expanded: Default::default(),
            recovery: None,
            tabs: Vec::new(),
            new_tab: false,
            dirty: false,
            saved_fingerprint: None,
            autosave_tick: 0,
            i18n,
            settings,
            _sub: sub,
            _search_sub: search_sub,
            _find_sub: find_sub,
        }
    }

    /// คีย์เหล่านี้ผูกกับช่องกรอกทุกช่อง ทำงานเฉพาะเมื่อตัวแก้โน้ตถือ focus
    /// ไม่งั้น Enter ในช่องค้นหาหรือช่องเปลี่ยนชื่อจะไปขึ้นบรรทัดใหม่ในโน้ต
    fn editor_focused(&self, window: &Window, cx: &Context<Self>) -> bool {
        gpui::Focusable::focus_handle(self.editor.read(cx), cx).is_focused(window)
    }

    /// คำนวณ candidate จากข้อความ + cursor (byte offset → char index)
    fn refresh(&mut self, cx: &mut Context<Self>) {
        if !self.settings.editor.autocomplete {
            self.open = false;
            self.suggest.clear();
            cx.notify();
            return;
        }
        let (text, cursor) = {
            let input = self.editor.read(cx);
            (input.value().to_string(), input.cursor())
        };
        let char_cursor = text[..cursor.min(text.len())].chars().count();

        let items: Vec<Symbol> = {
            let candidates = self.engine.candidates(&text, char_cursor);
            let mut items: Vec<Symbol> = candidates.into_iter().cloned().collect();
            for word in word_candidates(&text, char_cursor, 20) {
                if !items.iter().any(|symbol| symbol.name == word.name) {
                    items.push(word);
                }
            }
            items
        };

        self.suggest = items;
        self.open = !self.suggest.is_empty();
        self.selected = self.selected.min(self.suggest.len().saturating_sub(1));
        cx.notify();
    }

    fn accept(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(symbol) = self.suggest.get(index).cloned() else {
            return;
        };

        let (text, cursor) = {
            let input = self.editor.read(cx);
            (input.value().to_string(), input.cursor())
        };
        let char_cursor = text[..cursor.min(text.len())].chars().count();
        let prefix_len = token_prefix(&text, char_cursor)
            .map(|prefix| prefix.chars().count())
            .unwrap_or(0);
        let start_char = char_cursor - prefix_len;
        let start_byte = text
            .char_indices()
            .nth(start_char)
            .map(|(i, _)| i)
            .unwrap_or(cursor);

        let (insert, cursor_back) = match symbol.kind {
            SymbolKind::Function => (format!("{}()", symbol.name), 1usize),
            SymbolKind::Variable | SymbolKind::Keyword | SymbolKind::Operator => {
                (symbol.name.clone(), 0)
            }
        };

        let mut new_text = String::with_capacity(text.len() + insert.len());
        new_text.push_str(&text[..start_byte]);
        new_text.push_str(&insert);
        new_text.push_str(&text[cursor..]);

        let new_cursor_byte = start_byte + insert.len().saturating_sub(cursor_back);
        let position = position_at(&new_text, new_cursor_byte);
        self.editor.update(cx, |state, cx| {
            state.set_value(new_text, window, cx);
            state.set_cursor_position(position, window, cx);
        });

        // คำนวณ candidate ใหม่ที่ cursor ใหม่ เพื่อให้ tab-tab ต่อเนื่องได้
        self.selected = 0;
        self.refresh(cx);
    }

    /// Tab เมื่อไม่มี popup: แทรก tab เข้า editor
    fn indent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |state, cx| state.insert("\t", window, cx));
    }

    /// Enter เมื่อไม่มี popup: ขึ้นบรรทัดใหม่
    fn newline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |state, cx| state.insert("\n", window, cx));
    }

    /// ↑↓ เมื่อไม่มี popup: เลื่อน cursor ขึ้น/ลงหนึ่งบรรทัด
    fn move_vertical(&mut self, delta: i64, window: &mut Window, cx: &mut Context<Self>) {
        let position = self.editor.read(cx).cursor_position();
        let line = (i64::from(position.line) + delta).max(0) as u32;
        self.editor.update(cx, |state, cx| {
            state.set_cursor_position(Position::new(line, position.character), window, cx);
        });
    }

    /// งานที่ผู้ใช้สั่งแล้วไม่สำเร็จ: รายละเอียดลง log และแจ้งผู้ใช้ด้วย notification เล็ก
    /// ที่มุมจอ (ปิดได้ หายเองได้ ไม่บังพื้นที่ทำงาน) ข้อความมาจากระบบแปล
    fn report_failure(&mut self, key: &str, args: &[(&str, &str)], detail: &dyn std::fmt::Display) {
        let message = logged(&self.i18n, key, args, detail);
        self.pending_notices.push(message);
    }

    /// บันทึก markers ของไฟล์ปัจจุบันลง store + ไฟล์ (ไฟล์เดิมเสีย = ไม่เขียนทับ และแจ้ง error)
    /// แล้วรับชุดหลังบันทึกกลับมาเป็นสำเนาของตัวแก้ไข
    fn persist_markers(&mut self) {
        let saved = match &self.current_path {
            // เก็บชุดที่คืนมา (อาจรวมของเดิมในไฟล์ที่ผู้ใช้เพิ่งแก้) แทนสำเนาเก่า
            Some(key) => self
                .marker_file
                .save_markers(key, self.markers.clone())
                .map(|markers| self.markers = markers),
            None => self.marker_file.save(),
        };
        if let Err(error) = saved {
            self.report_failure("notice.markers_save_failed", &[], &error);
        }
    }

    /// บันทึกเอกสารปัจจุบัน: ข้อความใน EditorState คือ source of truth
    ///
    /// ไม่ผ่าน doc IR โดยตั้งใจ — ข้อความต้นฉบับต้องกลับไปเหมือนเดิมทุก byte
    /// (frontmatter ส่งกลับทั้งบล็อก store จึงคง comment/ลำดับ key ของผู้ใช้)
    fn save_document(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.current_path.is_none() && self.dirty {
            self.flush(cx);
            return;
        }
        self.write_current(cx);
    }

    /// ตัวเขียนจริง — autosave เรียกได้โดยไม่ต้องมี Window
    fn write_current(&mut self, cx: &mut Context<Self>) {
        let Some(relative) = self.current_path.clone() else {
            let message = logged(&self.i18n, "notice.save_no_file", &[], &"no note is open");
            self.pending_notices.push(message);
            cx.notify();
            return;
        };
        let Some(root) = self.settings.workspace.root.clone() else {
            let message = logged(
                &self.i18n,
                "notice.save_failed",
                &[("file", &relative)],
                &"workspace.root is not set",
            );
            self.pending_notices.push(message);
            cx.notify();
            return;
        };
        let path = std::path::PathBuf::from(&relative);
        let Some(filename) = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
        else {
            let message = logged(
                &self.i18n,
                "notice.save_failed",
                &[("file", &relative)],
                &"path has no valid file name",
            );
            self.pending_notices.push(message);
            cx.notify();
            return;
        };
        let document = bl1z_core::Document {
            path,
            filename,
            body: self.editor.read(cx).value().to_string(),
            frontmatter: self.current_frontmatter.clone(),
            // store อ่าน links ตอนเปิดไฟล์เท่านั้น ไม่ได้ใช้ตอนเขียน
            links: Vec::new(),
        };
        let store = DocumentStore::new(root);
        match store.write_checked(&document, self.saved_fingerprint) {
            Ok(()) => {
                self.saved_fingerprint = store.fingerprint(&document.path);
                self.dirty = false;
            }
            Err(bl1z_core::DocumentStoreError::Conflict { .. }) => {
                self.report_failure(
                    "notice.save_conflict",
                    &[("file", &relative)],
                    &"file changed on disk",
                );
            }
            Err(error) => {
                self.report_failure("notice.save_failed", &[("file", &relative)], &error);
            }
        }
        cx.notify();
    }

    /// บันทึกงานค้างก่อนปิดหรือรีสตาร์ต
    ///
    /// `false` = ยังมีข้อความที่บันทึกไม่ได้ และยังไม่ได้เตือนผู้ใช้ (ครั้งถัดไปคืน `true`)
    fn save_before_leaving(&mut self, cx: &mut Context<Self>) -> bool {
        if self.dirty {
            self.flush(cx);
        }
        self.persist_markers();
        if !self.dirty || self.close_warned {
            return true;
        }
        self.close_warned = true;
        self.pending_info
            .push(self.i18n.t("notice.unsaved_close").to_owned());
        cx.notify();
        false
    }

    /// นัด autosave หลังหยุดพิมพ์ — รอบใหม่ทับรอบเก่า (แก้รัว ๆ ไม่เขียนถี่)
    fn schedule_autosave(&mut self, cx: &mut Context<Self>) {
        self.autosave_tick = self.autosave_tick.wrapping_add(1);
        let tick = self.autosave_tick;
        let delay = std::time::Duration::from_millis(AUTOSAVE_IDLE_MS);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |this, cx| {
                if this.autosave_tick == tick && this.dirty {
                    this.flush(cx);
                }
            });
        })
        .detach();
    }

    /// เขียนสิ่งที่แก้ลงดิสก์ (autosave และ Ctrl+S ใช้ทางเดียวกัน)
    fn flush(&mut self, cx: &mut Context<Self>) {
        if self.current_path.is_some() {
            self.write_current(cx);
        } else if self.dirty {
            self.adopt_untitled(cx);
        }
    }

    /// พิมพ์ตอนยังไม่มีโน้ตเปิด = สร้างโน้ต Untitled ให้ข้อความนั้น ไม่งั้นมันไม่ถูกบันทึกเลย
    fn adopt_untitled(&mut self, cx: &mut Context<Self>) {
        if self.editor.read(cx).value().is_empty() {
            self.dirty = false;
            return;
        }
        // ยังไม่มี vault: เก็บข้อความไว้ `switch_vault` จะพาไปด้วย
        let Some(root) = self.settings.workspace.root.clone() else {
            return;
        };
        let mut path = std::path::PathBuf::from("Untitled.md");
        let mut n = 1;
        while Path::new(&root).join(&path).exists() {
            path = std::path::PathBuf::from(format!("Untitled {n}.md"));
            n += 1;
        }
        let store = DocumentStore::new(root);
        if let Err(error) = store.write_text(&path, "", false) {
            let file = path.display().to_string();
            self.report_failure("notice.save_failed", &[("file", &file)], &error);
            cx.notify();
            return;
        }
        self.current_path = Some(path.to_string_lossy().into_owned());
        self.current_frontmatter = Default::default();
        self.saved_fingerprint = store.fingerprint(&path);
        self.show_tab(&path);
        self.write_current(cx);
        self.refresh_files(cx);
    }

    /// บรรทัดปัจจุบัน (0-based)
    fn current_line(&self, cx: &Context<Self>) -> u32 {
        self.editor.read(cx).cursor_position().line
    }

    /// ย้าย cursor ไปต้นบรรทัด `line`
    fn goto_line(&mut self, line: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.update(cx, |state, cx| {
            state.set_cursor_position(Position::new(line, 0), window, cx);
        });
    }

    fn pick_theme(&mut self, name: String, cx: &mut Context<Self>) {
        self.settings.theme = name;
        if let Err(error) = self.settings.save() {
            self.report_failure("notice.settings_save_failed", &[], &error);
        }
        let dark = self.settings.is_dark();
        themes::apply_named(cx, &self.settings.theme, dark);
        crate::fonts::apply(cx, &self.settings);
        cx.refresh_windows();
        cx.notify();
    }

    /// ตั้งฟอนต์เมนู (`ui`) หรือฟอนต์เนื้อหาโน้ต แล้วใช้ทันที
    fn pick_font(&mut self, ui: bool, family: String, cx: &mut Context<Self>) {
        match ui {
            true => self.settings.fonts.ui = family,
            false => self.settings.fonts.editor = family,
        }
        if let Err(error) = self.settings.save() {
            self.report_failure("notice.settings_save_failed", &[], &error);
        }
        crate::fonts::apply(cx, &self.settings);
        cx.refresh_windows();
        cx.notify();
    }

    /// โหลดวิวจาก settings: `.base` (วิวที่ `view_index`) หรือ `.csv`/`.tsv`
    ///
    /// อ่านไฟล์ตาราง อ่านโน้ตทั้ง vault คำนวณ และหารูป บน thread เบื้องหลังแล้ววางผลเมื่อเสร็จ
    /// ระหว่างนั้นแสดงว่ากำลังโหลด หน้าจอไม่ค้างแม้ vault ใหญ่; ผลของรอบที่ถูกแทนด้วยรอบใหม่ถูกทิ้ง
    /// เหตุที่โหลดไม่ได้อยู่ใน `table_note` — ไม่แสดงตารางว่างเงียบ ๆ
    fn load_view(&mut self, cx: &mut Context<Self>) {
        self.formula_editor = None;
        self.cards_width = carried_cards_width(self.view.take().as_deref(), self.cards_width);
        self.table_note = Some(self.i18n.t("view.loading").to_owned());
        let load = self.table_loads.start();
        let request = ViewRequest {
            root: self.settings.workspace.root.clone().map(PathBuf::from),
            relative: self.settings.workspace.table.clone(),
            view_index: self.view_index,
            i18n: self.i18n.clone(),
            cards_width: self.cards_width,
            embed: None,
        };
        let task = cx
            .background_executor()
            .spawn(async move { load_view_data(request) });
        cx.spawn(async move |this, cx| {
            let loaded = task.await;
            // หน้าต่างถูกปิดไปแล้ว = ไม่มีที่ให้วาง ทิ้งผลได้
            let _ = this.update(cx, |this, cx| {
                if this.table_loads.finish(load) {
                    this.apply_view(loaded);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// เปิดกล่องสูตร: `name` = สูตรเดิม, None = คอลัมน์ใหม่
    fn open_formula(&mut self, name: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.view.clone() else {
            return;
        };
        let expression = name
            .and_then(|name| model.formulas.get(name))
            .cloned()
            .unwrap_or_default();
        // อ่านจากไฟล์ ไม่ใช่หัวตาราง: วิวที่ไม่มี `order` ไม่มีหัวตารางให้ดู
        let label = name.map_or_else(String::new, |name| {
            let configured = model.formula_labels.get(name);
            configured.map_or(name, String::as_str).to_owned()
        });
        let mut input = |value: String, cx: &mut Context<Self>| {
            let state = cx.new(|cx| InputState::new(window, cx));
            state.update(cx, |state, cx| state.set_value(value, window, cx));
            // ใช้ event Change ไม่ใช่ observe: เคอร์เซอร์กะพริบก็ notify
            cx.subscribe(&state, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.check_formula(cx);
                }
            })
            .detach();
            state
        };
        let label = input(label, cx);
        let expression = input(expression, cx);
        self.formula_editor = Some(FormulaEditor {
            name: name.map(str::to_owned),
            label,
            expression,
            status: Ok(true),
        });
        self.check_formula(cx);
    }

    fn check_formula(&mut self, cx: &mut Context<Self>) {
        if let (Some(editor), Some(model)) = (&mut self.formula_editor, &self.view) {
            let limit = crate::formula_editor::PREVIEW_LIMIT;
            editor.status = editor.check(model, &self.i18n, limit, cx);
        }
        cx.notify();
    }

    /// เขียนสูตรลง `.base` แล้วโหลดวิวใหม่
    fn save_formula(&mut self, cx: &mut Context<Self>) {
        let (Some(editor), Some(model)) = (&self.formula_editor, &self.view) else {
            return;
        };
        let Some(path) = model.base_path.clone() else {
            return;
        };
        // ก่อนเขียนตรวจด้วยงบเต็มเท่าตอนโหลดตาราง ไม่ใช่งบสั้นของตอนพิมพ์
        let limit = base_view::formula::TABLE_EVAL_LIMIT;
        let problem = match editor.check(model, &self.i18n, limit, cx) {
            Ok(true) => None,
            Ok(false) => Some(self.i18n.t("formula.too_slow").to_owned()),
            Err(message) => Some(message),
        };
        if let Some(problem) = problem {
            if let Some(editor) = &mut self.formula_editor {
                editor.status = Err(problem);
            }
            cx.notify();
            return;
        }
        let (name, label) = editor.target(cx);
        let new = editor.name.is_none();
        let expression = editor.expression.read(cx).value().to_string();
        let shown = model.table.columns.clone();
        let index = self.view_index;
        let saved = std::fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|source| {
                base_view::edit::set_formula(
                    &source,
                    index,
                    &name,
                    &label,
                    &expression,
                    &shown,
                    new,
                )
            })
            .and_then(|new| {
                bl1z_core::atomic_file::replace(&path, new.as_bytes())
                    .map_err(|error| error.to_string())
            });
        match saved {
            Ok(()) => {
                self.formula_editor = None;
                self.load_view(cx);
            }
            Err(error) => self.report_failure("formula.save_failed", &[], &error),
        }
        cx.notify();
    }

    /// กล่องสูตรพร้อมปุ่ม (None = ไม่ได้เปิด)
    fn formula_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let editor = self.formula_editor.as_ref()?;
        let text = |key: &str| SharedString::from(self.i18n.t(key).to_owned());
        let status = editor
            .status
            .clone()
            .map(|checked| {
                text(if checked {
                    "formula.valid"
                } else {
                    "formula.unchecked"
                })
            })
            .map_err(SharedString::from);
        let save = text_button("formula-save", text("formula.save"))
            .on_click(cx.listener(|this, _, _, cx| this.save_formula(cx)))
            .into_any_element();
        let close = text_button("formula-close", text("formula.close"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.formula_editor = None;
                cx.notify();
            }))
            .into_any_element();
        Some(crate::formula_editor::panel(
            editor,
            status,
            [text("formula.name"), text("formula.expression")],
            [save, close],
            cx,
        ))
    }

    /// วางผลโหลดวิวลงสถานะที่หน้าจออ่าน
    fn apply_view(&mut self, loaded: LoadedView) {
        self.view_names = loaded.view_names;
        self.view_index = loaded.view_index;
        match loaded.view {
            Ok((model, note)) => {
                self.view = Some(Rc::new(model));
                self.table_note = note;
            }
            Err(note) => {
                self.view = None;
                self.table_note = Some(note);
            }
        }
    }

    /// เปิด/ปิดหน้าตาราง (Ctrl+T และปุ่ม Dashboard)
    /// สลับโหมดแก้/อ่าน — เปิด preview แล้วย้าย focus ไปที่นั่น
    /// (ไม่ย้าย = คีย์ลัดที่ผูกกับ context `Editor` เช่น Ctrl+S หยุดทำงานจนกว่าจะคลิก)
    fn toggle_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_open = !self.preview_open;
        if self.preview_open {
            // โน้ตอื่นอาจเปลี่ยนตั้งแต่ครั้งก่อน ตารางที่ฝังต้องอ่านใหม่
            self.preview_doc = None;
            let preview_focus = self.preview_focus.clone();
            window.defer(cx, move |window, cx| {
                preview_focus.focus(window, cx);
            });
        }
        cx.notify();
    }

    fn toggle_table(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dashboard = None;
        self.table_open = !self.table_open;
        if !self.table_open {
            self.table_loads.cancel();
        }
        if self.table_open {
            self.find_open = false;
            self.editor.update(cx, |state, cx| state.close_search(cx));
            self.open = false;
            self.suggest.clear();
            self.load_view(cx);
            let table_focus = self.table_focus.clone();
            window.defer(cx, move |window, cx| {
                table_focus.focus(window, cx);
            });
        }
        cx.notify();
    }

    /// เปิดโน้ตประจำวันนี้ สร้างให้เมื่อยังไม่มี
    fn open_daily(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.settings.workspace.root.clone() else {
            return;
        };
        let store = DocumentStore::new(root);
        let path = bl1z_core::notes::daily_path();
        if !store.has_file(&path)
            && let Err(error) = store.write_text(&path, "", false)
        {
            let file = path.display().to_string();
            self.report_failure("notice.open_failed", &[("file", &file)], &error);
            cx.notify();
            return;
        }
        self.open_document(&path, window, cx);
    }

    /// ติด/ถอดดาวไฟล์ที่เปิดอยู่ และบันทึกลง markers.json
    fn toggle_star(&mut self, cx: &mut Context<Self>) {
        if self.current_path.is_none() {
            let message = self.i18n.t("starred.needs_file").to_owned();
            self.pending_notices.push(message);
        } else {
            let starred = !self.markers.is_starred();
            self.markers.set_starred(starred);
            self.persist_markers();
            self.refresh_starred();
        }
        cx.notify();
    }

    /// ปิดแผงทุกอัน (เปิดได้ทีละแผง ไม่งั้นเนื้อหาถูกดันจนหลุดจอ) คืน `true` เมื่อมีอะไรถูกปิด
    fn close_panels(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.search_open
            || self.find_open
            || self.side_panel != SidePanel::None
            || self.icon_target.is_some()
            || self.recovery.is_some()
            || self.file_menu.is_some();
        if self.find_open {
            self.editor.update(cx, |state, cx| state.close_search(cx));
        }
        self.search_open = false;
        self.find_open = false;
        self.side_panel = SidePanel::None;
        self.icon_target = None;
        self.recovery = None;
        self.file_menu = None;
        cx.notify();
        open
    }

    fn toggle_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = !self.search_open;
        self.close_panels(cx);
        self.search_open = open;
        if open {
            self.search_input
                .update(cx, |state, cx| state.focus(window, cx));
        }
    }

    /// `Esc`: ปิดของที่เปิดทับอยู่ทีละชั้น คืน `false` เมื่อไม่มีอะไรให้ปิด
    fn escape(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.file_menu.take().is_some() {
            cx.notify();
            return true;
        }
        self.close_panels(cx)
    }

    fn toggle_panel(&mut self, panel: SidePanel, cx: &mut Context<Self>) {
        let open = self.side_panel != panel;
        self.close_panels(cx);
        self.side_panel = if open { SidePanel::None } else { panel };
        self.side_panel = if self.side_panel == panel {
            SidePanel::None
        } else {
            panel
        };
        self.refresh_starred();
        cx.notify();
    }

    /// ตรวจรายการในแผงดาวใหม่จาก markers และดิสก์ เมื่อแผงดาวเปิดอยู่
    fn refresh_starred(&mut self) {
        if self.side_panel == SidePanel::Starred {
            self.starred = starred_files(
                self.marker_file.store(),
                self.settings.workspace.root.as_deref().map(Path::new),
            );
        }
    }

    /// เปิด/ปิด find bar (Ctrl+F)
    fn toggle_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.table_open {
            return;
        }
        self.find_open = !self.find_open;
        if self.find_open {
            self.apply_find_query(cx);
            self.find_input
                .update(cx, |state, cx| state.focus(window, cx));
        } else {
            self.editor.update(cx, |state, cx| state.close_search(cx));
        }
        cx.notify();
    }

    /// ส่ง query ปัจจุบันเข้า search engine ของ Editor (highlight + นับ match)
    fn apply_find_query(&mut self, cx: &mut Context<Self>) {
        let query = self.find_input.read(cx).value().to_string();
        self.editor
            .update(cx, |state, cx| state.set_search_query(query, true, cx));
        cx.notify();
    }

    fn find_step(&mut self, back: bool, cx: &mut Context<Self>) {
        if self.table_open {
            return;
        }
        self.editor.update(cx, |state, cx| {
            if back {
                state.previous_search_match(cx);
            } else {
                state.next_search_match(cx);
            }
        });
        cx.notify();
    }

    fn replace_one(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.table_open {
            return;
        }
        let replacement = self.find_replacement.read(cx).value().to_string();
        self.editor.update(cx, |state, cx| {
            state.replace_current_search_match(&replacement, window, cx);
        });
        cx.notify();
    }

    fn replace_every(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.table_open {
            return;
        }
        let query = self.find_input.read(cx).value().to_string();
        let replacement = self.find_replacement.read(cx).value().to_string();
        if !replace_all_allowed(&query) {
            return;
        }
        self.editor.update(cx, |state, cx| {
            state.replace_all_search_matches(&replacement, window, cx)
        });
        cx.notify();
    }

    /// ค้นเอกสารใน vault (settings.workspace.root) ด้วย fuzzy + literal
    fn run_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search_input.read(cx).value().to_string();
        let root = self.settings.workspace.root.clone();
        let Some(root) = root.filter(|_| !query.trim().is_empty()) else {
            self.search_loads.cancel();
            self.search_results.clear();
            self.search_skipped.clear();
            cx.notify();
            return;
        };
        // อ่านทั้ง vault บน thread เบื้องหลัง พิมพ์ต่อได้ไม่กระตุก; ผลของรอบเก่าถูกทิ้ง
        let load = self.search_loads.start();
        let task = cx.background_executor().spawn(async move {
            let dataset = DocumentStore::new(root).list(&SourceSpec::Vault)?;
            let rows: Vec<SearchRow> = bl1z_core::search(&dataset, &query, 20)
                .into_iter()
                .map(|hit| SearchRow {
                    path: hit.document.path.clone(),
                    filename: hit.document.filename.clone(),
                    snippet: hit.snippet,
                })
                .collect();
            let skipped: Vec<String> = dataset
                .skipped
                .iter()
                .map(|path| path.display().to_string())
                .collect();
            Ok::<_, bl1z_core::DocumentStoreError>((rows, skipped))
        });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            // หน้าต่างถูกปิดไปแล้ว = ไม่มีที่ให้วาง ทิ้งผลได้
            let _ = this.update(cx, |this, cx| {
                if !this.search_loads.finish(load) {
                    return;
                }
                match found {
                    Ok((rows, skipped)) => {
                        this.search_results = rows;
                        this.search_skipped = skipped;
                    }
                    Err(error) => {
                        this.search_results.clear();
                        this.report_failure("notice.search_failed", &[], &error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn open_result(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.search_results.get(index).cloned() else {
            return;
        };
        self.open_document(&row.path, window, cx);
    }

    /// แท็บของไฟล์ที่กำลังจะเปิด: มีแล้ว = ใช้อันเดิม, ไม่งั้นแทนแท็บปัจจุบันหรือเพิ่มใหม่
    fn show_tab(&mut self, path: &Path) {
        if self.tabs.iter().any(|t| t == path) {
            return;
        }
        let current = self
            .current_path
            .as_deref()
            .and_then(|c| self.tabs.iter().position(|t| t == Path::new(c)));
        match current {
            Some(index) if !self.new_tab => self.tabs[index] = path.to_path_buf(),
            _ => self.tabs.push(path.to_path_buf()),
        }
    }

    /// ปิดแท็บ; ปิดแท็บที่กำลังดูอยู่ = ไปแท็บข้างเคียง (แท็บสุดท้ายปิดไม่ได้)
    fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() < 2 || index >= self.tabs.len() {
            return;
        }
        let closed = self.tabs[index].clone();
        if self.current_path.as_deref().map(Path::new) == Some(closed.as_path()) {
            let next = self.tabs[if index == 0 { 1 } else { index - 1 }].clone();
            self.open_document(&next, window, cx);
        }
        self.tabs.retain(|t| *t != closed);
        cx.notify();
    }

    fn tab_strip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.tabs.len() < 2 {
            return None;
        }
        let colors = Palette::from(cx);
        let tabs = self.tabs.iter().enumerate().map(|(index, path)| {
            let active = self.current_path.as_deref().map(Path::new) == Some(path.as_path());
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let open = path.clone();
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(metrics::SPACE_XS))
                .px(px(metrics::SPACE_SM))
                .py(px(metrics::SPACE_XS))
                .rounded(px(metrics::RADIUS_SM))
                .text_size(px(crate::metrics::FONT_UI))
                .text_color(if active { colors.accent } else { colors.muted })
                .child(
                    div()
                        .id(SharedString::from(format!("tab-{index}")))
                        .cursor_pointer()
                        .child(SharedString::from(name.into_owned()))
                        .on_click(cx.listener(move |this, _ev, window, cx| {
                            this.open_document(&open, window, cx);
                        })),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("tab-close-{index}")))
                        .cursor_pointer()
                        .child(
                            ui::chrome(icons::AppIcon::Close)
                                .size(px(12.))
                                .text_color(colors.muted),
                        )
                        .on_click(cx.listener(move |this, _ev, window, cx| {
                            this.close_tab(index, window, cx);
                        })),
                )
        });
        Some(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .flex_none()
                .px(px(metrics::SPACE_MD))
                .children(tabs)
                .into_any_element(),
        )
    }

    /// เปิด/ปิดการลงทะเบียนคำสั่ง `bl1z` ใน PATH
    fn toggle_cli(&mut self, cx: &mut Context<Self>) {
        let result = if crate::register::is_registered() {
            crate::register::unregister().map(|()| None)
        } else {
            crate::register::register().map(Some)
        };
        match result {
            Ok(Some(path)) => self.pending_info.push(
                self.i18n
                    .format("cli.registered", &[("path", &path.display().to_string())]),
            ),
            Ok(None) => self
                .pending_info
                .push(self.i18n.t("cli.removed").to_owned()),
            Err(error) => self.report_failure("cli.failed", &[], &error),
        }
        cx.notify();
    }

    /// เปิดเอกสารเข้า editor และโหลด markers ของมัน (อ่านไม่ได้ = แจ้ง error ไม่เปลี่ยนเอกสาร)
    fn open_document(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.settings.workspace.root.clone() else {
            return;
        };
        let store = DocumentStore::new(root);
        self.persist_markers();
        // สลับโน้ต = เขียนของเดิมก่อน ไม่งั้นงานที่แก้ค้างไว้ (ยังไม่ครบ autosave debounce) หาย
        if self.dirty {
            self.flush(cx);
        }
        // บันทึกไม่ได้ (เช่นไฟล์ถูกแก้จากข้างนอก) = อยู่โน้ตเดิม ข้อความที่พิมพ์ไว้ต้องไม่หาย
        if self.dirty {
            cx.notify();
            return;
        }
        let document = match store.read(path) {
            Ok(document) => document,
            Err(error) => {
                let file = path.display().to_string();
                self.report_failure("notice.open_failed", &[("file", &file)], &error);
                cx.notify();
                return;
            }
        };
        let body = document.body;
        self.current_frontmatter = document.frontmatter;
        self.editor.update(cx, |state, cx| {
            state.set_value(body, window, cx);
            state.set_cursor_position(Position::new(0, 0), window, cx);
        });
        let key = path.to_string_lossy().to_string();
        self.markers = self
            .marker_file
            .store()
            .get(&key)
            .cloned()
            .unwrap_or_default();
        self.dashboard = None;
        self.show_tab(path);
        self.recovery = None;
        if let Some(root) = self.settings.workspace.root.as_deref() {
            let recent = Path::new(root)
                .canonicalize()
                .map_err(|e| e.to_string())
                .and_then(|root| bl1z_core::state::add_recent(&root, &key));
            if let Err(error) = recent {
                bl1z_core::log::write(&error);
            }
        }
        self.current_path = Some(key);
        self.saved_fingerprint = store.fingerprint(path);
        self.dirty = false;
        self.autosave_tick = self.autosave_tick.wrapping_add(1);
        self.table_open = false;
        self.table_loads.cancel();
        self.view = None;
        self.table_note = None;
        self.search_open = false;
        self.side_panel = SidePanel::None;
        self.search_results.clear();
        cx.notify();
    }
}

/// แปลง byte offset → lsp Position (line/character)
fn position_at(text: &str, byte: usize) -> Position {
    let head = &text[..byte.min(text.len())];
    let line = head.matches('\n').count() as u32;
    let character = head.rsplit('\n').next().unwrap_or("").chars().count() as u32;
    Position::new(line, character)
}

impl Render for EditorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // notification อยู่ใน Root ของหน้าต่าง ต้องส่งหลัง render รอบนี้จบ
        if !self.pending_info.is_empty() {
            let notices = std::mem::take(&mut self.pending_info);
            window.defer(cx, move |window, cx| {
                for notice in notices {
                    window.push_notification(Notification::success(notice), cx);
                }
            });
        }
        if !self.pending_notices.is_empty() {
            let notices = std::mem::take(&mut self.pending_notices);
            window.defer(cx, move |window, cx| {
                for notice in notices {
                    window.push_notification(Notification::error(notice), cx);
                }
            });
        }
        let Palette {
            background: bg,
            text: fg,
            sidebar,
            muted: muted_fg,
            accent,
            popover,
            popover_text: popover_fg,
            border,
            selection,
            danger,
            base,
            ..
        } = Palette::from(cx);

        let starred = self.markers.is_starred();
        // ไอคอนตามนโยบาย: ติดดาว = สถานะ Active (auto → filled)
        let star = icons::AppIcon::Star.icon(
            if starred {
                icons::IconState::Active
            } else {
                icons::IconState::Idle
            },
            self.settings.icons.style,
        );
        let star_color = if starred { accent } else { muted_fg };

        // รายการ autocomplete
        let selected = self.selected;
        let rows: Vec<AnyElement> = self
            .suggest
            .iter()
            .take(POPUP_ROWS)
            .enumerate()
            .map(|(index, symbol)| {
                let signature = symbol.signature.clone().unwrap_or_default();
                div()
                    .id(SharedString::from(format!("ac-{index}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(metrics::SPACE_SM))
                    .py(px(metrics::SPACE_XS))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(if index == selected {
                        selection
                    } else {
                        popover
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(crate::metrics::FONT_UI))
                                    .text_color(accent)
                                    .child(symbol.kind.marker()),
                            )
                            .child(
                                div()
                                    .text_size(px(crate::metrics::FONT_UI))
                                    .child(symbol.name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(crate::metrics::FONT_UI))
                            .text_color(muted_fg)
                            .child(signature),
                    )
                    .on_click(cx.listener(move |this, _ev, window, cx| {
                        this.accept(index, window, cx);
                    }))
                    .into_any_element()
            })
            .collect();

        let popup = div()
            .absolute()
            .top(px(8.))
            .left(px(8.))
            .w(px(340.))
            .bg(popover)
            .text_color(popover_fg)
            .border_1()
            .border_color(border)
            .rounded(px(metrics::RADIUS_MD))
            .p(px(metrics::SPACE_XS))
            .flex()
            .flex_col()
            .gap(px(1.))
            .children(rows);

        // ผลค้นหา
        let mut mark_rows: Vec<AnyElement> = Vec::new();
        for line in self.markers.lines(MarkerKind::Bookmark) {
            mark_rows.push(mark_row("BM", line, accent, cx));
        }
        for line in self.markers.lines(MarkerKind::Breakpoint) {
            mark_rows.push(mark_row("BP", line, danger, cx));
        }

        let search_rows: Vec<AnyElement> = self
            .search_results
            .iter()
            .take(10)
            .enumerate()
            .map(|(index, row)| {
                let filename = row.filename.clone();
                let snippet = row.snippet.clone();
                div()
                    .id(SharedString::from(format!("sr-{index}")))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .px(px(metrics::SPACE_SM))
                    .py(px(metrics::SPACE_XS))
                    .rounded(px(metrics::RADIUS_SM))
                    .child(div().text_size(px(crate::metrics::FONT_UI)).child(filename))
                    .child(
                        div()
                            .text_size(px(crate::metrics::FONT_UI))
                            .text_color(muted_fg)
                            .child(snippet),
                    )
                    .on_click(cx.listener(move |this, _ev, window, cx| {
                        this.open_result(index, window, cx);
                    }))
                    .into_any_element()
            })
            .collect();

        let search_panel = div()
            .mx(px(metrics::SPACE_MD))
            .mb(px(metrics::SPACE_SM))
            .p(px(metrics::SPACE_SM))
            .bg(popover)
            .text_color(popover_fg)
            .border_1()
            .border_color(border)
            .rounded(px(metrics::RADIUS_MD))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(Input::new(&self.search_input))
            .children(search_rows)
            .when(
                self.search_results.is_empty()
                    && !self.search_loads.is_loading()
                    && !self.search_input.read(cx).value().trim().is_empty(),
                |panel| {
                    panel.child(
                        div()
                            .text_size(px(crate::metrics::FONT_UI))
                            .text_color(muted_fg)
                            .child(SharedString::from(
                                self.i18n.t("status.no_matches").to_owned(),
                            )),
                    )
                },
            )
            .children((!self.search_skipped.is_empty()).then(|| {
                div()
                    .text_size(px(crate::metrics::FONT_UI))
                    .text_color(muted_fg)
                    .child(SharedString::from(self.i18n.format(
                        "table.skipped",
                        &[("files", &self.search_skipped.join(", "))],
                    )))
            }));

        let body: AnyElement = if let Some(page) = self.dashboard_page(cx) {
            page
        } else if self.table_open {
            let editor_entity = cx.entity();
            let on_formula: crate::table::OnFormula = Rc::new(move |name, window, cx| {
                editor_entity.update(cx, |this, cx| this.open_formula(Some(name), window, cx));
            });
            let view_body = match &self.view {
                Some(model) => crate::views::render(model.clone(), on_formula, cx),
                // ระหว่างโหลดมีแค่ข้อความ "กำลังโหลด" ไม่บอกให้ไปแก้ settings ที่อาจถูกอยู่แล้ว
                None if self.table_loads.is_loading() => div().into_any_element(),
                None => div()
                    .text_color(muted_fg)
                    .text_size(px(crate::metrics::FONT_UI))
                    .child(SharedString::from(self.i18n.t("table.empty").to_owned()))
                    .into_any_element(),
            };
            // ตัวสลับวิว: หนึ่งปุ่มต่อหนึ่งวิวใน `.base` วิวที่เลือกใช้สี accent
            let tabs: Vec<AnyElement> = self
                .view_names
                .iter()
                .enumerate()
                .map(|(index, name)| {
                    let active = index == self.view_index;
                    div()
                        .id(SharedString::from(format!("view-tab-{index}")))
                        .px(px(metrics::SPACE_SM))
                        .py(px(metrics::SPACE_XS))
                        .rounded(px(metrics::RADIUS_SM))
                        .text_size(px(crate::metrics::FONT_UI))
                        .text_color(if active { accent } else { muted_fg })
                        .when(active, |tab| tab.bg(selection))
                        .child(SharedString::from(name.clone()))
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.view_index = index;
                            this.load_view(cx);
                            cx.notify();
                        }))
                        .into_any_element()
                })
                .collect();
            let mut table_area = div()
                .id("table-area")
                .key_context("Editor")
                .track_focus(&self.table_focus)
                .size_full()
                .flex()
                .flex_col()
                .gap(px(metrics::SPACE_SM));
            if tabs.len() > 1 {
                table_area = table_area.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_shrink_0()
                        .gap(px(metrics::SPACE_XS))
                        .children(tabs),
                );
            }
            if let Some(note) = &self.table_note {
                table_area = table_area.child(
                    div()
                        .text_color(muted_fg)
                        .text_size(px(crate::metrics::FONT_UI))
                        .child(note.clone()),
                );
            }
            let can_add = self
                .view
                .as_ref()
                .is_some_and(|m| m.kind == ViewKind::Table && m.base_path.is_some());
            if can_add {
                let label = SharedString::from(self.i18n.t("table.add_formula").to_owned());
                table_area = table_area.child(div().flex().flex_shrink_0().child(
                    text_button("add-formula", label).on_click(
                        cx.listener(|this, _, window, cx| this.open_formula(None, window, cx)),
                    ),
                ));
            }
            table_area = table_area.children(self.formula_panel(cx));
            table_area
                .child(div().flex_1().min_h_0().child(view_body))
                .into_any_element()
        } else if self.preview_open {
            // ต้นทางคือข้อความใน EditorState ปัจจุบัน (ไม่ใช่ไฟล์ที่ save แล้ว)
            // แปลงผ่าน IR ของ crate `doc` (ผู้ใช้จริง) เพื่อคุม callout/ตาราง/task เอง
            let source = self.editor.read(cx).value().to_string();
            let stale = self
                .preview_doc
                .as_ref()
                .map(|(cached, _)| cached != &source)
                .unwrap_or(true);
            if stale {
                let parsed = bl1z_core::preview::lines(&source);
                self.embeds.clear();
                if let Ok(lines) = &parsed {
                    self.load_embeds(embeds_in(lines), cx);
                }
                self.preview_doc = Some((source.clone(), parsed));
            }
            let blocks: Vec<AnyElement> = match self.preview_doc.as_ref() {
                Some((_, Ok(lines))) => {
                    let colors = PreviewColors {
                        text: fg,
                        muted: muted_fg,
                        accent,
                        border,
                        surface: popover,
                        base,
                    };
                    let this = &*self;
                    lines
                        .iter()
                        .map(|line| this.preview_block(line, cx, colors))
                        .collect()
                }
                Some((_, Err(error))) => vec![
                    div()
                        .text_size(px(crate::metrics::FONT_UI))
                        .text_color(accent)
                        .child(SharedString::from(format!("อ่าน markdown ไม่ได้: {error}")))
                        .into_any_element(),
                ],
                None => Vec::new(),
            };
            div()
                .id("preview-area")
                .key_context("Editor")
                .track_focus(&self.preview_focus)
                .h_full()
                .overflow_y_scroll()
                .p(px(metrics::SPACE_LG))
                .flex()
                .flex_col()
                .gap(px(metrics::SPACE_SM))
                .children(blocks)
                .into_any_element()
        } else {
            Editor::new(&self.editor)
                .h_full()
                .text_size(px(self.settings.editor.font_size))
                .into_any_element()
        };

        let colors = Palette::from(cx);
        let find_bar = div()
            .mx(px(metrics::SPACE_MD))
            .mb(px(metrics::SPACE_XS))
            .p(px(metrics::SPACE_SM))
            .bg(popover)
            .text_color(popover_fg)
            .border_1()
            .border_color(border)
            .rounded(px(metrics::RADIUS_MD))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics::SPACE_XS))
            .child(div().flex_1().child(Input::new(&self.find_input)))
            .child(div().flex_1().child(Input::new(&self.find_replacement)))
            .child(
                self.icon_button(
                    "find-prev",
                    icons::AppIcon::ArrowUp,
                    self.i18n.t("ui.prev").to_owned(),
                    false,
                    &colors,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| this.find_step(true, cx))),
            )
            .child(
                self.icon_button(
                    "find-next",
                    icons::AppIcon::ArrowDown,
                    self.i18n.t("ui.next").to_owned(),
                    false,
                    &colors,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| this.find_step(false, cx))),
            )
            .child(
                self.icon_button(
                    "find-replace",
                    icons::AppIcon::Replace,
                    self.i18n.t("ui.replace").to_owned(),
                    false,
                    &colors,
                )
                .on_click(cx.listener(|this, _ev, window, cx| this.replace_one(window, cx))),
            )
            .child(
                self.icon_button(
                    "find-replace-all",
                    icons::AppIcon::ReplaceAll,
                    self.i18n.t("ui.replace_all").to_owned(),
                    false,
                    &colors,
                )
                .on_click(cx.listener(|this, _ev, window, cx| this.replace_every(window, cx))),
            )
            .child(
                self.icon_button(
                    "find-close",
                    icons::AppIcon::Close,
                    self.i18n.t("ui.close").to_owned(),
                    false,
                    &colors,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.find_open = false;
                    this.editor.update(cx, |state, cx| state.close_search(cx));
                    cx.notify();
                })),
            );

        let mut editor_area = div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .relative()
            .p(px(metrics::SPACE_MD))
            .child(body);
        if self.open {
            editor_area = editor_area.child(popup);
        }

        let shown = self.shown_file().map(Path::to_path_buf);
        let title = shown.as_deref().and_then(Path::file_stem).map_or_else(
            || {
                let key = if self.dashboard.is_some() {
                    "nav.dashboard"
                } else {
                    "editor.untitled"
                };
                self.i18n.t(key).to_owned()
            },
            |name| name.to_string_lossy().into_owned(),
        );
        // ไอคอนหน้าชื่อโน้ต กดเพื่อเลือกไอคอน
        let title_icon = match &shown {
            Some(path) => {
                let target = path.to_string_lossy().into_owned();
                let tip = self.i18n.t("ui.choose_icon").to_owned();
                div()
                    .id("title-icon")
                    .cursor_pointer()
                    .p(px(metrics::SPACE_XS))
                    .rounded(px(metrics::RADIUS_MD))
                    .hover(|b| b.bg(colors.surface))
                    .child(self.path_icon(path, false, 20., accent))
                    .tooltip(move |window, cx| {
                        gpui::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                    })
                    .on_click(cx.listener(move |this, _ev, window, cx| {
                        this.open_icon_picker(target.clone(), window, cx);
                    }))
                    .into_any_element()
            }
            None => ui::chrome(if self.dashboard.is_some() {
                icons::AppIcon::Dashboard
            } else {
                icons::AppIcon::Document
            })
            .size(px(20.))
            .text_color(muted_fg)
            .into_any_element(),
        };
        // ปุ่มติดดาวและพรีวิวใช้กับโน้ตที่แสดงอยู่เท่านั้น
        let on_note = self.current_path.is_some() && !self.table_open && self.dashboard.is_none();
        let star_tip = self.i18n.t("starred.star").to_owned();
        let (mode_icon, mode_key) = if self.preview_open {
            (icons::AppIcon::Preview, "mode.preview")
        } else {
            (icons::AppIcon::Edit, "mode.edit")
        };

        let header = div()
            .h(px(52.))
            .px(px(metrics::SPACE_MD))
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
                    .gap(px(metrics::SPACE_XS))
                    .child(title_icon)
                    .child(div().text_size(px(15.)).child(SharedString::from(title))),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.))
                    .child(
                        self.icon_button(
                            "search-toggle",
                            icons::AppIcon::Search,
                            self.i18n.t("nav.search").to_owned(),
                            self.search_open,
                            &colors,
                        )
                        .on_click(
                            cx.listener(|this, _ev, window, cx| this.toggle_search(window, cx)),
                        ),
                    )
                    .child(
                        self.icon_button(
                            "settings-open",
                            icons::AppIcon::Settings,
                            self.i18n.t("settings.title").to_owned(),
                            false,
                            &colors,
                        )
                        .on_click(cx.listener(|this, _ev, _window, cx| this.open_settings(cx))),
                    )
                    .children(on_note.then(|| {
                        div()
                            .id("star-toggle")
                            .cursor_pointer()
                            .tab_index(0)
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(32.))
                            .rounded(px(metrics::RADIUS_MD))
                            .border_1()
                            .border_color(bg)
                            .focus_visible(move |b| b.border_color(accent))
                            .hover(|b| b.bg(colors.surface))
                            .child(star.size(px(18.)).text_color(star_color))
                            .tooltip(move |window, cx| {
                                gpui::component::tooltip::Tooltip::new(star_tip.clone())
                                    .build(window, cx)
                            })
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.toggle_star(cx);
                            }))
                    }))
                    .children(on_note.then(|| {
                        self.icon_button(
                            "preview-toggle",
                            mode_icon,
                            self.i18n.t(mode_key).to_owned(),
                            self.preview_open,
                            &colors,
                        )
                        .on_click(cx.listener(|this, _ev, window, cx| {
                            this.toggle_preview(window, cx);
                        }))
                    })),
            );

        let mut main_col = div().flex_1().min_w_0().h_full().flex().flex_col();
        main_col = main_col.child(header);
        if self.search_open {
            main_col = main_col.child(search_panel);
        }
        if self.side_panel != SidePanel::None {
            let panel_rows: Vec<AnyElement> = match self.side_panel {
                SidePanel::Agent => vec![
                    div()
                        .text_size(px(crate::metrics::FONT_UI))
                        .text_color(muted_fg)
                        .child(SharedString::from(self.i18n.t("agent.none").to_owned()))
                        .into_any_element(),
                ],
                SidePanel::Starred => {
                    let paths = self.starred.clone();
                    if paths.is_empty() {
                        vec![
                            div()
                                .text_size(px(crate::metrics::FONT_UI))
                                .text_color(muted_fg)
                                .child(SharedString::from(self.i18n.t("starred.empty").to_owned()))
                                .into_any_element(),
                        ]
                    } else {
                        paths
                            .into_iter()
                            .enumerate()
                            .map(|(index, path)| {
                                let name = path
                                    .file_name()
                                    .map(|name| name.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| path.to_string_lossy().into_owned());
                                div()
                                    .id(SharedString::from(format!("starred-{index}")))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(metrics::SPACE_SM))
                                    .px(px(metrics::SPACE_SM))
                                    .py(px(metrics::SPACE_XS))
                                    .rounded(px(metrics::RADIUS_SM))
                                    .child(
                                        icons::AppIcon::Star
                                            .icon(
                                                icons::IconState::Active,
                                                self.settings.icons.style,
                                            )
                                            .size(px(14.))
                                            .text_color(accent),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(crate::metrics::FONT_UI))
                                            .child(SharedString::from(name)),
                                    )
                                    .on_click(cx.listener(move |this, _ev, window, cx| {
                                        this.open_document(&path, window, cx);
                                    }))
                                    .into_any_element()
                            })
                            .collect()
                    }
                }
                SidePanel::None => Vec::new(),
            };
            main_col = main_col.child(
                div()
                    .id("side-panel")
                    .mx(px(metrics::SPACE_MD))
                    .mb(px(metrics::SPACE_SM))
                    .p(px(metrics::SPACE_SM))
                    .bg(popover)
                    .text_color(popover_fg)
                    .border_1()
                    .border_color(border)
                    .rounded(px(metrics::RADIUS_MD))
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(4.))
                    .max_h(px(metrics::SIDE_PANEL_MAX_HEIGHT))
                    .overflow_y_scroll()
                    .children(panel_rows),
            );
        }
        if self.find_open && !self.table_open {
            main_col = main_col.child(find_bar);
        }
        {
            if let Some(panel) = self.icon_picker(cx) {
                main_col = main_col.child(panel);
            }
            if let Some(panel) = self.recovery_panel(cx) {
                main_col = main_col.child(panel);
            }
            if let Some(tabs) = self.tab_strip(cx) {
                main_col = main_col.child(tabs);
            }
            main_col = main_col.child(editor_area);
        }

        div()
            .id("editor-root")
            .key_context("Editor")
            .track_focus(&self.root_focus)
            .capture_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && this.escape(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .children(self.file_menu_popup(cx))
            .size_full()
            .bg(bg)
            .text_color(fg)
            .flex()
            .flex_row()
            .on_action(cx.listener(|this, _: &ToggleTable, window, cx| {
                this.toggle_table(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleFind, window, cx| {
                this.toggle_find(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleStar, _window, cx| {
                this.toggle_star(cx);
            }))
            .on_action(cx.listener(|this, _: &OpenDaily, window, cx| {
                this.open_daily(window, cx);
            }))
            .on_action(cx.listener(|this, _: &TogglePreview, window, cx| {
                this.toggle_preview(window, cx);
            }))
            .on_action(cx.listener(|this, _: &SaveDocument, window, cx| {
                this.save_document(window, cx);
            }))
            .on_action(cx.listener(|this, _: &AcceptCompletion, window, cx| {
                if !this.editor_focused(window, cx) {
                    cx.propagate();
                    return;
                }
                if this.open {
                    let selected = this.selected;
                    this.accept(selected, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &AcceptOrIndent, window, cx| {
                if !this.editor_focused(window, cx) {
                    cx.propagate();
                    return;
                }
                if this.open {
                    let selected = this.selected;
                    this.accept(selected, window, cx);
                } else {
                    this.indent(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &AcceptOrNewline, window, cx| {
                if !this.editor_focused(window, cx) {
                    cx.propagate();
                    return;
                }
                if this.open {
                    let selected = this.selected;
                    this.accept(selected, window, cx);
                } else {
                    this.newline(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SelectNext, window, cx| {
                if !this.editor_focused(window, cx) {
                    cx.propagate();
                    return;
                }
                if this.open {
                    this.selected =
                        cycle_index(this.selected, this.suggest.len().min(POPUP_ROWS), 1);
                    cx.notify();
                } else {
                    this.move_vertical(1, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SelectPrev, window, cx| {
                if !this.editor_focused(window, cx) {
                    cx.propagate();
                    return;
                }
                if this.open {
                    this.selected =
                        cycle_index(this.selected, this.suggest.len().min(POPUP_ROWS), -1);
                    cx.notify();
                } else {
                    this.move_vertical(-1, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleBookmark, _window, cx| {
                let line = this.current_line(cx);
                this.markers.toggle(MarkerKind::Bookmark, line);
                this.persist_markers();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleBreakpoint, _window, cx| {
                let line = this.current_line(cx);
                this.markers.toggle(MarkerKind::Breakpoint, line);
                this.persist_markers();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NextBookmark, window, cx| {
                let line = this.current_line(cx);
                if let Some(next) = this.markers.next(MarkerKind::Bookmark, line) {
                    this.goto_line(next, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &PrevBookmark, window, cx| {
                let line = this.current_line(cx);
                if let Some(prev) = this.markers.prev(MarkerKind::Bookmark, line) {
                    this.goto_line(prev, window, cx);
                }
            }))
            .child(
                div()
                    .w(px(240.))
                    .flex_shrink_0()
                    .h_full()
                    .bg(sidebar)
                    .flex()
                    .flex_col()
                    .gap(px(metrics::SPACE_XS))
                    .p(px(metrics::SPACE_MD))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(metrics::SPACE_SM))
                            .pb(px(metrics::SPACE_MD))
                            .child(icons::app_mark().size(px(22.)).text_color(accent))
                            .child(
                                div()
                                    .text_size(px(crate::metrics::FONT_UI))
                                    .child(SharedString::from(self.i18n.t("app.name").to_owned())),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .p(px(metrics::SPACE_XS))
                            .rounded(px(metrics::RADIUS_LG))
                            .bg(colors.surface)
                            .child(
                                self.icon_button(
                                    "nav-search",
                                    icons::AppIcon::Search,
                                    self.i18n.t("nav.search").to_owned(),
                                    self.search_open,
                                    &colors,
                                )
                                .on_click(cx.listener(
                                    |this, _ev, window, cx| this.toggle_search(window, cx),
                                )),
                            )
                            .child(
                                self.icon_button(
                                    "nav-dashboard",
                                    icons::AppIcon::Dashboard,
                                    self.i18n.t("nav.dashboard").to_owned(),
                                    self.dashboard.is_some(),
                                    &colors,
                                )
                                .on_click(
                                    cx.listener(|this, _ev, _window, cx| this.toggle_dashboard(cx)),
                                ),
                            )
                            .child(
                                self.icon_button(
                                    "nav-starred",
                                    icons::AppIcon::Star,
                                    self.i18n.t("nav.starred").to_owned(),
                                    self.side_panel == SidePanel::Starred,
                                    &colors,
                                )
                                .on_click(cx.listener(
                                    |this, _ev, _window, cx| {
                                        this.toggle_panel(SidePanel::Starred, cx)
                                    },
                                )),
                            )
                            .child(
                                self.icon_button(
                                    "nav-agent",
                                    icons::AppIcon::Agent,
                                    self.i18n.t("nav.agent").to_owned(),
                                    self.side_panel == SidePanel::Agent,
                                    &colors,
                                )
                                .on_click(cx.listener(
                                    |this, _ev, _window, cx| {
                                        this.toggle_panel(SidePanel::Agent, cx)
                                    },
                                )),
                            ),
                    )
                    .child(self.file_tree(cx))
                    .when(!mark_rows.is_empty(), |sidebar| {
                        sidebar
                            .child(
                                div()
                                    .pt(px(metrics::SPACE_MD))
                                    .text_size(px(crate::metrics::FONT_UI))
                                    .text_color(muted_fg)
                                    .child(SharedString::from(self.i18n.t("nav.marks").to_owned())),
                            )
                            .children(mark_rows)
                    }),
            )
            .child(main_col)
    }
}

/// ปุ่มข้อความเล็กของหน้าตาราง
fn text_button(id: &'static str, label: SharedString) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px(px(crate::metrics::SPACE_SM))
        .py(px(crate::metrics::SPACE_XS))
        .rounded(px(crate::metrics::RADIUS_SM))
        .border_1()
        .cursor_pointer()
        .text_size(px(crate::metrics::FONT_UI))
        .child(label)
}

fn marker_store_path() -> PathBuf {
    Settings::config_dir().join("markers.json")
}

fn replace_all_allowed(query: &str) -> bool {
    !query.is_empty()
}

fn mark_row(
    label: &'static str,
    line: u32,
    color: Hsla,
    cx: &mut Context<EditorView>,
) -> AnyElement {
    div()
        .id(SharedString::from(format!("mark-{label}-{line}")))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.))
        .px(px(metrics::SPACE_SM))
        .py(px(metrics::SPACE_XS))
        .rounded(px(metrics::RADIUS_SM))
        .child(
            div()
                .text_size(px(crate::metrics::FONT_UI))
                .text_color(color)
                .child(label),
        )
        .child(
            div()
                .text_size(px(crate::metrics::FONT_UI))
                .child(format!("{}", line + 1)),
        )
        .on_click(cx.listener(move |this, _ev, window, cx| {
            this.goto_line(line, window, cx);
        }))
        .into_any_element()
}

/// จำนวนบรรทัดรายละเอียดสูงสุดที่ลง log ต่อปัญหาหนึ่งชนิดต่อการโหลด
const MAX_LOGGED_LINES: usize = 20;
/// ความยาวสูงสุดของแต่ละค่าใน log (ชื่อสูตร path คอลัมน์ ข้อความ) ค่าจากไฟล์ของผู้ใช้ยาวได้ไม่จำกัด
const MAX_LOGGED_CHARS: usize = 200;

/// บรรทัด log ของสูตรที่คำนวณไม่ได้: ไม่เกิน [`MAX_LOGGED_LINES`] บรรทัดที่ตัดค่าสั้น
/// และอีกบรรทัดบอกจำนวนที่ไม่ได้ลง (ตารางใหญ่ที่สูตรเสียทุกแถวไม่ท่วม log)
fn cell_error_lines(errors: &[base_view::formula::CellError]) -> Vec<String> {
    let cut = |text: &str| bl1z_core::log::excerpt(text, MAX_LOGGED_CHARS);
    bounded_lines(
        "table.cell_errors",
        errors.iter().map(|error| {
            format!(
                "formula.{} @ {}: {}",
                cut(&error.formula),
                cut(&error.path),
                cut(&error.message)
            )
        }),
        errors.len(),
    )
}

/// บรรทัด log ของ summary ที่คำนวณไม่ได้ (คอลัมน์, เหตุผล) จำกัดแบบเดียวกับ [`cell_error_lines`]
fn summary_error_lines(failed: &[(String, String)]) -> Vec<String> {
    let cut = |text: &str| bl1z_core::log::excerpt(text, MAX_LOGGED_CHARS);
    bounded_lines(
        "table.summary_failed",
        failed
            .iter()
            .map(|(column, error)| format!("{}: {}", cut(column), cut(error))),
        failed.len(),
    )
}

/// `lines` แรก ๆ ไม่เกิน [`MAX_LOGGED_LINES`] นำหน้าด้วย `key` ที่เหลือ (จาก `total`) บอกเป็นจำนวน
fn bounded_lines(key: &str, lines: impl Iterator<Item = String>, total: usize) -> Vec<String> {
    let mut out: Vec<String> = lines
        .take(MAX_LOGGED_LINES)
        .map(|line| format!("{key}: {line}"))
        .collect();
    if total > MAX_LOGGED_LINES {
        out.push(format!(
            "{key}: อีก {} รายการไม่ได้ลง log",
            total - MAX_LOGGED_LINES
        ));
    }
    out
}

/// สิ่งที่ต้องใช้โหลดวิวหนึ่งรอบ คัดลอกจากสถานะหน้าจอ จึงส่งไป thread เบื้องหลังได้
struct ViewRequest {
    root: Option<PathBuf>,
    relative: Option<String>,
    view_index: usize,
    /// ระบบแปลสำหรับข้อความที่ผู้ใช้เห็นในวิว
    i18n: I18n,
    /// ความกว้างพื้นที่การ์ดที่วัดได้จากวิวก่อน (frame แรกของวิวใหม่ใช้ค่านี้)
    cards_width: f32,
    /// โหลดเพื่อฝังในโน้ต (None = เปิดไฟล์ตารางตามปกติ)
    embed: Option<BaseEmbed>,
}

type EmbedView = Result<(Rc<ViewModel>, Option<String>), String>;

/// ตารางฝังทั้งหมดในโน้ต รวมที่อยู่ใน callout
fn embeds_in(lines: &[bl1z_core::preview::Line]) -> Vec<BaseEmbed> {
    use bl1z_core::preview::Line;
    lines
        .iter()
        .flat_map(|line| match line {
            Line::Base(embed) => vec![embed.clone()],
            Line::Callout { lines, .. } => embeds_in(lines),
            _ => Vec::new(),
        })
        .collect()
}

/// ผลโหลดวิวหนึ่งรอบ สร้างบน thread เบื้องหลังแล้วส่งกลับมาวางที่หน้าจอ
struct LoadedView {
    /// (วิว, ข้อความแจ้งที่ไม่ขัดการแสดง) หรือเหตุที่แสดงไม่ได้
    view: Result<(ViewModel, Option<String>), String>,
    view_names: Vec<String>,
    /// วิวที่เลือก (กลับเป็น 0 เมื่อเลขเดิมเกินจำนวนวิวของ .base)
    view_index: usize,
}

/// โน้ตที่ติดดาวซึ่งไฟล์ยังอยู่ใน workspace `root` เรียงตาม path
///
/// แสดงเฉพาะไฟล์ที่ตัวเปิดเอกสารเปิดได้ ([`DocumentStore::has_file`]): โน้ตที่ถูกลบ ย้ายนอกแอป
/// หรือชี้นอก workspace ไม่แสดง แต่ดาวใน markers ยังอยู่ ไฟล์กลับมาก็แสดงอีก
/// ยังไม่ตั้ง workspace = ไม่มีที่ให้เปิด จึงว่าง
fn starred_files(store: &bl1z_core::MarkerStore, root: Option<&Path>) -> Vec<PathBuf> {
    let Some(root) = root else {
        return Vec::new();
    };
    let documents = DocumentStore::new(root);
    store
        .starred_paths()
        .into_iter()
        .map(PathBuf::from)
        .filter(|path| documents.has_file(path))
        .collect()
}

/// ความกว้างพื้นที่การ์ดที่ส่งให้การโหลดวิวครั้งถัดไป: ค่าที่หน้าจอวัดได้ในวิว `view` ที่โหลดอยู่
/// หรือ `last` ที่จำไว้เมื่อยังไม่มีวิว
fn carried_cards_width(view: Option<&ViewModel>, last: f32) -> f32 {
    view.map_or(last, |view| view.cards_width.get())
}

/// โหลดวิวทั้งก้อนด้วยฟังก์ชันที่ไม่แตะสถานะหน้าจอ จึงรันบน thread เบื้องหลังได้
fn load_view_data(request: ViewRequest) -> LoadedView {
    load_view_shared(request, &mut None)
}

/// เหมือน [`load_view_data`] แต่โน้ตที่อ่านแล้วเก็บใน `vault` ให้การโหลดถัดไปใช้ต่อ
fn load_view_shared(
    request: ViewRequest,
    vault: &mut Option<base_view::query::VaultRows>,
) -> LoadedView {
    let mut view_names = Vec::new();
    let mut view_index = request.view_index;
    let view = prepare_view(&request, vault, &mut view_names, &mut view_index);
    LoadedView {
        view,
        view_names,
        view_index,
    }
}

/// อ่านไฟล์ตาราง แล้วเตรียมวิว คืน (วิว, ข้อความแจ้งที่ไม่ขัดการแสดง) หรือเหตุที่แสดงไม่ได้
/// ชื่อวิวของ `.base` เขียนลง `names` และเลขวิวที่ใช้จริงลง `index`
///
/// ข้อความที่ผู้ใช้เห็นมาจากระบบแปล; รายละเอียดเทคนิคลง log ผ่าน [`logged`]
fn prepare_view(
    request: &ViewRequest,
    vault: &mut Option<base_view::query::VaultRows>,
    names: &mut Vec<String>,
    index: &mut usize,
) -> Result<(ViewModel, Option<String>), String> {
    let i18n = &request.i18n;
    let fail = |key: &str, detail: &dyn std::fmt::Display| logged(i18n, key, &[], detail);
    let (Some(root), Some(relative)) = (request.root.clone(), request.relative.clone()) else {
        return Err(i18n.t("table.not_configured").to_owned());
    };
    let relative_path = PathBuf::from(&relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|component| component == std::path::Component::ParentDir)
    {
        return Err(i18n.t("table.outside_root").to_owned());
    }
    let root = std::fs::canonicalize(&root).map_err(|error| {
        fail(
            "table.root_missing",
            &format_args!("{}: {error}", root.display()),
        )
    })?;
    let inline = match &request.embed {
        Some(BaseEmbed::Inline(source)) => Some(source.clone()),
        _ => None,
    };
    let path = match std::fs::canonicalize(root.join(&relative_path)) {
        // base ที่เขียนในโน้ตไม่มีไฟล์ของตัวเอง
        _ if inline.is_some() => root.join(&relative_path),
        Ok(path) if path.starts_with(&root) => path,
        Ok(_) => return Err(i18n.t("table.outside_root").to_owned()),
        Err(error) => {
            return Err(fail(
                "table.file_missing",
                &format_args!("{}: {error}", relative_path.display()),
            ));
        }
    };
    let is_base = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("base"));

    if !is_base {
        let table = base_view::dataset::load_single(&path)
            .map_err(|error| fail("table.read_failed", &error))?;
        return Ok((view_model(request, ViewKind::Table, table, root), None));
    }

    let source = match inline {
        Some(source) => source,
        None => std::fs::read_to_string(&path).map_err(|error| {
            fail(
                "table.read_failed",
                &format_args!("{}: {error}", path.display()),
            )
        })?,
    };
    let base = base_view::BaseFile::parse(&source).map_err(|error| {
        fail(
            "table.base_invalid",
            &format_args!("{}: {error}", path.display()),
        )
    })?;
    *names = base.views.iter().map(|view| view.name.clone()).collect();
    if let Some(BaseEmbed::File {
        view: Some(name), ..
    }) = &request.embed
    {
        *index = names.iter().position(|view| view == name).unwrap_or(0);
    }
    if *index >= base.views.len() {
        *index = 0;
    }
    let view = base
        .views
        .get(*index)
        .ok_or_else(|| i18n.t("table.no_views").to_owned())?;
    let kind = ViewKind::parse(&view.kind).map_err(|error| {
        logged(
            i18n,
            "table.view_unsupported",
            &[("kind", &view.kind)],
            &error,
        )
    })?;

    let mut notes = Vec::new();
    // สูตรและ summary ของรอบนี้ใช้งบเวลาก้อนเดียวกัน
    let budget = base_view::formula::TableBudget::new(base_view::formula::TABLE_EVAL_LIMIT);
    let rows = match vault {
        Some(rows) => rows,
        None => vault.insert(
            base_view::query::read_vault(&root)
                .map_err(|error| fail("table.vault_failed", &error))?,
        ),
    };
    let (table, report) =
        base_view::query::run_on(rows, &base, view, &budget).map_err(|error| {
            use base_view::query::QueryError;
            let key = match error {
                QueryError::Vault(_) => "table.vault_failed",
                QueryError::Dataset(_) => "table.dataset_failed",
                QueryError::Formula(_) => "table.formula_failed",
                // filter ใช้ไม่ได้ = ไม่แสดงข้อมูล (การแสดงทั้งชุดทำให้ผู้ใช้เข้าใจผิด)
                QueryError::Filter(_) => "table.filter_failed",
            };
            fail(key, &error)
        })?;
    if !report.cell_errors.is_empty() {
        for line in cell_error_lines(&report.cell_errors) {
            bl1z_core::log::write(&line);
        }
        let count = report.cell_errors.len().to_string();
        notes.push(i18n.format("table.cell_errors", &[("count", &count)]));
    }
    if !report.skipped.is_empty() {
        notes.push(i18n.format("table.skipped", &[("files", &report.skipped.join(", "))]));
    }
    let typed = report.values;

    let labels = base.columns(view);
    let mut model = view_model(request, kind, table, root);
    model.labels = labels;
    model.formulas = base.formulas.clone();
    model.formula_labels = base
        .formulas
        .keys()
        .filter_map(|name| {
            let label = base.display_name(view, &format!("formula.{name}"))?;
            Some((name.clone(), label.to_owned()))
        })
        .collect();
    model.base_path = request.embed.is_none().then(|| path.clone());
    match kind {
        ViewKind::Table => {
            // groupOrder ซ่อนบางกลุ่มได้: ตัดตารางเหลือแถวที่เห็นก่อน summary จะนับ
            if let Some(group_by) = &view.group_by {
                model.groups =
                    base_view::group_table(&mut model.table, group_by, view.group_order.as_deref());
            }
            // summary ที่เสียแจ้งรวมครั้งเดียว (รายละเอียดราย column ลง log) คอลัมน์อื่นยังแสดง
            let mut failed = Vec::new();
            for (column, summary) in base_view::summary::compute(
                &model.table,
                &view.summaries,
                &base.summaries,
                &typed,
                &budget,
            ) {
                match summary {
                    Ok(text) => {
                        model.summaries.insert(column, text);
                    }
                    Err(error) => failed.push((column, error.to_string())),
                }
            }
            for line in summary_error_lines(&failed) {
                bl1z_core::log::write(&line);
            }
            if !failed.is_empty() {
                notes.push(i18n.t("table.summary_failed").to_owned());
            }
            // ไม่มี groupBy = แสดงแถวตรง ๆ; มี groupBy แต่กลุ่มถูกซ่อนหมด = ไม่มีแถว
            model.lines = crate::table::table_lines(
                model.table.rows.len(),
                view.group_by.is_some().then_some(model.groups.as_slice()),
                !model.summaries.is_empty(),
            );
        }
        ViewKind::Cards => {
            // รูปหน้าการ์ด (cover, โน้ตที่ลิงก์มา, รูปในเนื้อหา) หาตอนโหลด ไม่ใช่ตอนวาด:
            // ตัวหารูปตัวเดียวของการโหลดนี้เก็บผล โน้ตที่หลายแถวลิงก์ไปจึงถูกอ่านครั้งเดียว
            // และ frame แรกของ vault ใหญ่ไม่ค้าง (ถอดรหัสรูปเฉพาะการ์ดที่เห็น ตอนวาด)
            let cover = layout::view_option(view, "image");
            if let Some(assets) = model.assets.as_ref() {
                model.card_covers = model
                    .table
                    .rows
                    .iter()
                    .map(|row| card_cover(assets, &row.cells, cover.as_deref()))
                    .collect();
                model.cards_with_cover = model.card_covers.iter().any(Option::is_some);
            }
        }
        ViewKind::List => {}
        ViewKind::Kanban => {
            let columns = layout::kanban_columns(&model.table, view)
                .map_err(|error| fail("table.kanban_failed", &error))?;
            (model.groups, model.kanban_hidden) =
                layout::first_columns(columns, crate::views::MAX_KANBAN_COLUMNS);
        }
        ViewKind::Map => {
            if let Some(root) = model.assets.as_ref().map(AssetIndex::root) {
                model.graph = layout::map_graph(&model.table, root, crate::views::MAX_MAP_NODES);
            }
        }
    }
    (model.card_width, model.image_height) = crate::views::card_box(view);
    model.image_cover = crate::views::image_cover(view);
    let note = (!notes.is_empty()).then(|| notes.join(" · "));
    Ok((model, note))
}

/// วิวพื้นฐานของตาราง (ยังไม่มีกลุ่ม/สรุป)
fn view_model(
    request: &ViewRequest,
    kind: ViewKind,
    table: base_view::Table,
    root: PathBuf,
) -> ViewModel {
    let i18n = &request.i18n;
    let lines = crate::table::table_lines(table.rows.len(), None, false);
    let assets = AssetIndex::new(root);
    // หารูปตอนโหลด ไม่ใช่ตอนวาด: frame แรกของ vault ใหญ่จะไม่ค้าง
    // เฉพาะวิวที่แสดงช่องรูป (ตาราง และรายละเอียดบนการ์ด); list, kanban และ map แสดงแค่ชื่อแถว
    if matches!(kind, ViewKind::Table | ViewKind::Cards) {
        assets.resolve_table_images(&table);
    }
    ViewModel {
        formulas: Default::default(),
        formula_labels: Default::default(),
        base_path: None,
        kind,
        table,
        assets: Some(assets),
        labels: Vec::new(),
        groups: Vec::new(),
        summaries: Default::default(),
        lines,
        card_covers: Vec::new(),
        linked_label: i18n.t("view.linked_from").to_owned(),
        cards_with_cover: false,
        cards_width: std::cell::Cell::new(request.cards_width),
        graph: Default::default(),
        kanban_hidden: 0,
        hidden_label: i18n.t("view.hidden").to_owned(),
        card_width: crate::views::DEFAULT_CARD_WIDTH,
        image_height: crate::views::DEFAULT_IMAGE_HEIGHT,
        image_cover: false,
    }
}

/// นับรอบการโหลดวิว: ผลของรอบที่มีรอบใหม่เริ่มแล้ว หรือที่ตารางถูกปิดไปแล้ว ถูกทิ้ง
#[derive(Debug, Default)]
struct TableLoads {
    latest: u64,
    /// รอบล่าสุดยังไม่เสร็จ
    loading: bool,
}

impl TableLoads {
    /// เริ่มรอบใหม่ คืนเลขรอบไว้เทียบตอนผลกลับมา
    fn start(&mut self) -> u64 {
        self.latest += 1;
        self.loading = true;
        self.latest
    }

    /// ผลของรอบ `load` กลับมา: คืน `true` ถ้าเป็นรอบล่าสุดที่ควรวาง (และจบสถานะกำลังโหลด)
    fn finish(&mut self, load: u64) -> bool {
        let current = load == self.latest && self.loading;
        if current {
            self.loading = false;
        }
        current
    }

    /// รอบล่าสุดยังโหลดอยู่หรือไม่
    fn is_loading(&self) -> bool {
        self.loading
    }

    /// ตารางถูกปิด: ทิ้งผลของรอบที่ยังโหลดอยู่
    fn cancel(&mut self) {
        self.latest += 1;
        self.loading = false;
    }
}

/// แปลข้อความแจ้งผู้ใช้ และเขียนรายละเอียดเทคนิคลง log (`key` บอกว่าแจ้งเรื่องอะไร)
fn logged(i18n: &I18n, key: &str, args: &[(&str, &str)], detail: &dyn std::fmt::Display) -> String {
    bl1z_core::log::write(&format!("{key}: {detail}"));
    i18n.format(key, args)
}

#[cfg(test)]
mod tests {
    use super::{
        TableLoads, ViewRequest, carried_cards_width, load_view_data, replace_all_allowed,
        starred_files,
    };
    use base_view::card::{CardCover, CardImage, CardImageOrigin};
    use bl1z_core::I18n;

    // โหลดวิวทั้งก้อน (อ่านไฟล์ตาราง + หารูปของทุกช่อง) จบได้บน thread อื่นที่ไม่ใช่
    // เธรดหน้าจอ: ได้แถวครบ และรูปถูกหาไว้ใน cache แล้ว (ลบไฟล์รูปทิ้งก็ยังได้ path เดิม)
    #[test]
    fn table_loads_off_the_ui_thread() {
        let vault = tempfile::tempdir().unwrap();
        std::fs::write(
            vault.path().join("table.csv"),
            "name,cover\nA,[[cover.png]]\n",
        )
        .unwrap();
        image::RgbaImage::new(2, 2)
            .save(vault.path().join("cover.png"))
            .unwrap();
        let request = ViewRequest {
            root: Some(vault.path().to_path_buf()),
            relative: Some("table.csv".into()),
            view_index: 0,
            i18n: I18n::with_builtin("en"),
            cards_width: crate::views::DEFAULT_CARDS_WIDTH,
            embed: None,
        };
        let loaded = std::thread::spawn(move || load_view_data(request))
            .join()
            .unwrap();
        let (model, note) = loaded.view.unwrap();
        assert_eq!(note, None);
        assert_eq!(model.table.rows.len(), 1);
        std::fs::remove_file(vault.path().join("cover.png")).unwrap();
        assert!(model.assets.unwrap().resolve_image("cover.png").is_ok());
    }

    // แผงติดดาวแสดงเฉพาะโน้ตที่ไฟล์ยังอยู่ใน workspace: โน้ตที่ถูกลบหรือย้ายนอกแอป
    // ไม่ค้างเป็นแถวที่กดแล้วเปิดไม่ได้ ส่วนดาวในไฟล์ markers ยังอยู่ ถ้าไฟล์กลับมาก็แสดงอีก
    #[test]
    fn starred_panel_lists_only_files_that_still_exist() {
        let vault = tempfile::tempdir().unwrap();
        std::fs::write(vault.path().join("kept.md"), "").unwrap();
        let mut store = bl1z_core::MarkerStore::default();
        for name in ["kept.md", "gone.md"] {
            let mut markers = bl1z_core::Markers::default();
            markers.set_starred(true);
            store.set(name, markers);
        }
        assert_eq!(
            starred_files(&store, Some(vault.path())),
            vec![std::path::PathBuf::from("kept.md")]
        );
        assert!(starred_files(&store, None).is_empty());
    }

    // markers.json แก้ด้วยมือได้: ดาวที่ชี้ไฟล์นอก workspace (`../`, path เต็ม) ไม่แสดง
    // แม้ไฟล์นั้นมีอยู่จริง เพราะกดแล้วเปิดไม่ได้ (ตัวเปิดเอกสารไม่ยอมออกนอก workspace)
    #[test]
    fn starred_panel_hides_files_outside_the_workspace() {
        let base = tempfile::tempdir().unwrap();
        let vault = base.path().join("vault");
        std::fs::create_dir_all(&vault).unwrap();
        std::fs::write(vault.join("kept.md"), "").unwrap();
        let outside = base.path().join("outside.md");
        std::fs::write(&outside, "").unwrap();
        let mut store = bl1z_core::MarkerStore::default();
        for name in ["kept.md", "../outside.md", &outside.to_string_lossy()] {
            let mut markers = bl1z_core::Markers::default();
            markers.set_starred(true);
            store.set(name, markers);
        }
        assert_eq!(
            starred_files(&store, Some(&vault)),
            vec![std::path::PathBuf::from("kept.md")]
        );
    }

    // วิว list, kanban และ map แสดงแค่ชื่อแถว ไม่แสดงช่องรูป จึงไม่หารูปของช่องตอนโหลด:
    // ลบรูปหลังโหลดแล้ว การหารูปครั้งแรกต้องไปดูดิสก์ใหม่และไม่เจอ (ไม่มีผลเก่าที่หาไว้ล่วงหน้า)
    #[test]
    fn views_without_image_cells_do_not_look_up_images_while_loading() {
        for kind in ["list", "kanban", "map"] {
            let vault = tempfile::tempdir().unwrap();
            let root = vault.path();
            std::fs::create_dir_all(root.join("notes")).unwrap();
            std::fs::write(
                root.join("notes/a.md"),
                "---\ncover: \"[[cover.png]]\"\nstatus: todo\n---\n",
            )
            .unwrap();
            image::RgbaImage::new(2, 2)
                .save(root.join("cover.png"))
                .unwrap();
            std::fs::write(
                root.join("notes.base"),
                format!(
                    "filters: 'file.inFolder(\"notes\")'\nviews:\n  - type: {kind}\n    name: V\n    order: [cover]\n    groupBy:\n      property: status\n"
                ),
            )
            .unwrap();
            let request = ViewRequest {
                root: Some(root.to_path_buf()),
                relative: Some("notes.base".into()),
                view_index: 0,
                i18n: I18n::with_builtin("en"),
                cards_width: crate::views::DEFAULT_CARDS_WIDTH,
                embed: None,
            };
            let (model, _) = load_view_data(request).view.unwrap();
            assert_eq!(model.table.rows.len(), 1, "{kind}");
            std::fs::remove_file(root.join("cover.png")).unwrap();
            assert!(
                model.assets.unwrap().resolve_image("cover.png").is_err(),
                "{kind}"
            );
        }
    }

    // วิว cards ใน .base ที่ cover ของแถวลิงก์ไปโน้ต book ในตารางอื่น: ตอนโหลด (ไม่ใช่ตอนวาด)
    // การ์ดได้รูปของโน้ต book พร้อมบอกว่ามาจาก book และการ์ดที่ไม่มีรูปที่ใดเลยไม่มีรูป
    #[test]
    fn card_covers_are_found_while_loading() {
        let vault = tempfile::tempdir().unwrap();
        let root = vault.path();
        image::RgbaImage::new(2, 2)
            .save(root.join("dune.png"))
            .unwrap();
        std::fs::create_dir_all(root.join("books")).unwrap();
        std::fs::write(
            root.join("books/book.md"),
            "---\ncover: \"[[dune.png]]\"\n---\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("reading")).unwrap();
        std::fs::write(root.join("reading/a.md"), "---\ncover: \"[[book]]\"\n---\n").unwrap();
        std::fs::write(root.join("reading/b.md"), "ไม่มีรูป\n").unwrap();
        std::fs::write(
            root.join("reading.base"),
            "filters: 'file.inFolder(\"reading\")'\nviews:\n  - type: cards\n    name: Cards\n    image: cover\n",
        )
        .unwrap();
        let request = ViewRequest {
            root: Some(root.to_path_buf()),
            relative: Some("reading.base".into()),
            view_index: 0,
            i18n: I18n::with_builtin("en"),
            cards_width: crate::views::DEFAULT_CARDS_WIDTH,
            embed: None,
        };
        let (model, note) = load_view_data(request).view.unwrap();
        assert_eq!(note, None);
        let covers: Vec<_> = model
            .table
            .rows
            .iter()
            .zip(&model.card_covers)
            .map(|(row, cover)| (row.path.clone(), cover.clone()))
            .collect();
        assert_eq!(covers.len(), 2, "{covers:?}");
        for (path, cover) in covers {
            match (path.as_str(), cover) {
                (
                    "reading/a.md",
                    Some(CardCover::Image(CardImage {
                        image,
                        origin: CardImageOrigin::Linked { note },
                    })),
                ) => {
                    assert_eq!(image.path(), root.join("dune.png"));
                    assert_eq!(note, "book");
                }
                ("reading/b.md", None) => {}
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(model.linked_label, "From");
        // รู้ตั้งแต่ตอนโหลดว่าวิวนี้มีรูปหน้าการ์ด การวาดแต่ละ frame จึงไม่ต้องไล่ทุกแถว
        assert!(model.cards_with_cover);
    }

    // ความกว้างพื้นที่การ์ดที่หน้าจอวัดได้ในวิวที่โหลดอยู่ ติดไปกับการโหลดครั้งใหม่:
    // โหลดครั้งแรกด้วยค่าเดา หน้าจอวัดได้ 640 แล้วโหลดใหม่ วิวใหม่เริ่มที่ 640 ไม่กระโดดกลับไปค่าเดา
    // และถ้ายังไม่มีวิวเก่า ใช้ความกว้างล่าสุดที่จำไว้
    #[test]
    fn measured_cards_width_carries_over_to_the_next_load() {
        let vault = tempfile::tempdir().unwrap();
        std::fs::write(vault.path().join("table.csv"), "name\nA\n").unwrap();
        let request = |cards_width| ViewRequest {
            root: Some(vault.path().to_path_buf()),
            relative: Some("table.csv".into()),
            view_index: 0,
            i18n: I18n::with_builtin("en"),
            cards_width,
            embed: None,
        };
        let (first, _) = load_view_data(request(crate::views::DEFAULT_CARDS_WIDTH))
            .view
            .unwrap();
        first.cards_width.set(640.0);
        let carried = carried_cards_width(Some(&first), crate::views::DEFAULT_CARDS_WIDTH);
        let (second, _) = load_view_data(request(carried)).view.unwrap();
        assert_eq!(second.cards_width.get(), 640.0);
        assert_eq!(carried_cards_width(None, 500.0), 500.0);
    }

    // kanban ที่ค่า groupBy ต่างกันทุกโน้ต (60 คอลัมน์): แอปสร้างไม่เกิน MAX_KANBAN_COLUMNS คอลัมน์
    // และนับโน้ตในคอลัมน์ที่ไม่ได้แสดงเป็นจำนวนที่ซ่อน
    #[test]
    fn kanban_shows_at_most_the_column_limit() {
        let vault = tempfile::tempdir().unwrap();
        let root = vault.path();
        std::fs::create_dir_all(root.join("tasks")).unwrap();
        for index in 0..60 {
            std::fs::write(
                root.join(format!("tasks/t{index:02}.md")),
                format!("---\nstatus: s{index:02}\n---\n"),
            )
            .unwrap();
        }
        std::fs::write(
            root.join("tasks.base"),
            "filters: 'file.inFolder(\"tasks\")'\nviews:\n  - type: kanban\n    name: Board\n    groupBy:\n      property: status\n",
        )
        .unwrap();
        let request = ViewRequest {
            root: Some(root.to_path_buf()),
            relative: Some("tasks.base".into()),
            view_index: 0,
            i18n: I18n::with_builtin("en"),
            cards_width: crate::views::DEFAULT_CARDS_WIDTH,
            embed: None,
        };
        let (model, _) = load_view_data(request).view.unwrap();
        assert_eq!(model.groups.len(), crate::views::MAX_KANBAN_COLUMNS);
        assert_eq!(model.kanban_hidden, 60 - crate::views::MAX_KANBAN_COLUMNS);
    }

    // เปิดตารางสองครั้งติดกัน: ผลของรอบแรกที่เสร็จทีหลังต้องถูกทิ้ง ไม่ทับผลของรอบล่าสุด
    #[test]
    fn older_table_load_is_dropped() {
        let mut loads = TableLoads::default();
        let first = loads.start();
        let second = loads.start();
        assert!(!loads.finish(first));
        assert!(loads.finish(second));
    }

    // ระหว่างโหลดยังไม่มีวิว: สถานะต้องบอกว่ากำลังโหลด (หน้าจอจึงไม่ขึ้นคำแนะนำให้ไปแก้ settings)
    // พอผลรอบล่าสุดกลับมาแล้วไม่ใช่กำลังโหลดอีก
    #[test]
    fn loading_lasts_until_the_latest_result() {
        let mut loads = TableLoads::default();
        assert!(!loads.is_loading());
        let first = loads.start();
        let second = loads.start();
        assert!(loads.is_loading());
        assert!(!loads.finish(first));
        assert!(loads.is_loading());
        assert!(loads.finish(second));
        assert!(!loads.is_loading());
    }

    // ปิดตารางระหว่างโหลด (สลับกลับไปเอกสาร หรือเปิดเอกสารจากผลค้นหา):
    // ผลที่กลับมาทีหลังต้องถูกทิ้ง ไม่เติมข้อมูลวิวและตัวหารูปกลับเข้าไปค้างไว้
    #[test]
    fn closing_the_table_drops_the_running_load() {
        let mut loads = TableLoads::default();
        let running = loads.start();
        loads.cancel();
        assert!(!loads.is_loading());
        assert!(!loads.finish(running));
    }

    #[test]
    fn replace_all_allows_case_insensitive_search_queries() {
        assert!(replace_all_allowed("FOO"));
    }

    #[test]
    fn replace_all_rejects_only_empty_query() {
        assert!(!replace_all_allowed(""));
    }

    // ตาราง 5,000 แถวที่สูตรชื่อยาว 10,000 ตัวคำนวณไม่ได้ทุกแถว: log ไม่เกิน 20 บรรทัดที่ตัดสั้น
    // ทุกบรรทัด และอีกหนึ่งบรรทัดบอกจำนวนที่ไม่ได้ลง (ไม่ใช่ 5,000 บรรทัดยาวเท่าชื่อสูตร)
    #[test]
    fn formula_errors_are_logged_bounded() {
        let errors: Vec<base_view::formula::CellError> = (0..5_000)
            .map(|row| base_view::formula::CellError {
                formula: "f".repeat(10_000),
                path: format!("{}/{row}.md", "p".repeat(10_000)),
                message: "m".repeat(10_000),
            })
            .collect();
        let lines = super::cell_error_lines(&errors);
        assert_eq!(lines.len(), 21, "{}", lines.len());
        assert!(lines.iter().all(|line| line.chars().count() <= 1_000));
        assert!(lines[20].contains("4980"), "{}", lines[20]);
    }

    // summary ที่คำนวณไม่ได้หลายพันคอลัมน์ (จาก .base ที่ประกาศคอลัมน์ชื่อยาวไว้มาก): log ถูกจำกัดแบบเดียวกัน
    #[test]
    fn summary_errors_are_logged_bounded() {
        let failed: Vec<(String, String)> = (0..3_000)
            .map(|column| {
                (
                    format!("{}{column}", "c".repeat(10_000)),
                    "e".repeat(10_000),
                )
            })
            .collect();
        let lines = super::summary_error_lines(&failed);
        assert_eq!(lines.len(), 21, "{}", lines.len());
        assert!(lines.iter().all(|line| line.chars().count() <= 1_000));
        assert!(lines[20].contains("2980"), "{}", lines[20]);
    }
}

/// สีที่หน้า preview ใช้ (Copy — ยืมเข้า closure ของ element ได้)
#[derive(Clone, Copy)]
struct PreviewColors {
    text: Hsla,
    muted: Hsla,
    accent: Hsla,
    border: Hsla,
    surface: Hsla,
    base: crate::palette::BaseColors,
}

impl EditorView {
    /// เปิดโน้ตที่ wikilink อ้างถึง (`[[โน้ต]]`) — หาไฟล์ใน vault จากชื่อ
    ///
    /// ไม่เจอ = แจ้งบนหน้าจอ ไม่เงียบ (และไม่เปิดเอกสารอื่นแทน)
    fn open_by_name(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.settings.workspace.root.clone() else {
            return;
        };
        let store = DocumentStore::new(root);
        let Ok(files) = store.markdown_files() else {
            return;
        };
        let wanted = name.trim().trim_end_matches(".md").to_owned();
        let found = bl1z_core::notes::resolve(&files, &wanted)
            .first()
            .map(|path| (*path).clone());
        match found {
            Some(path) => self.open_document(&path, window, cx),
            None => self.report_failure(
                "notice.link_missing",
                &[("file", &wanted)],
                &"wikilink target not found",
            ),
        }
    }

    /// วาดหนึ่งบรรทัดของ preview จาก IR
    /// โหลดตารางที่ฝังในโน้ตบน thread เบื้องหลัง อ่านโน้ตทั้ง vault ครั้งเดียวใช้ทุกตาราง
    fn load_embeds(&mut self, embeds: Vec<BaseEmbed>, cx: &mut Context<Self>) {
        if embeds.is_empty() {
            return;
        }
        let root = self.settings.workspace.root.clone().map(PathBuf::from);
        let i18n = self.i18n.clone();
        let task = cx.background_executor().spawn(async move {
            let mut vault = None;
            embeds
                .into_iter()
                .map(|embed| {
                    let relative = match &embed {
                        BaseEmbed::Inline(_) => "inline.base".to_owned(),
                        BaseEmbed::File { target, .. } => root
                            .as_deref()
                            .filter(|root| !root.join(target).is_file())
                            .and_then(|root| base_view::dataset::find_file(root, target))
                            .map_or_else(|| target.clone(), |found| found.display().to_string()),
                    };
                    let request = ViewRequest {
                        root: root.clone(),
                        relative: Some(relative),
                        view_index: 0,
                        i18n: i18n.clone(),
                        cards_width: crate::views::DEFAULT_CARDS_WIDTH,
                        embed: Some(embed.clone()),
                    };
                    (embed, load_view_shared(request, &mut vault))
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let loaded = task.await;
            // หน้าต่างถูกปิดไปแล้ว = ไม่มีที่ให้วาง ทิ้งผลได้
            let _ = this.update(cx, |this, cx| {
                for (embed, loaded) in loaded {
                    let view = loaded.view.map(|(model, note)| (Rc::new(model), note));
                    this.embeds.insert(embed, view);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// ตารางที่ฝังในโน้ต: สูงตามจำนวนแถว เกิน 12 แถวเลื่อนในกรอบ
    fn preview_embed(
        &self,
        embed: &BaseEmbed,
        cx: &mut Context<Self>,
        colors: PreviewColors,
    ) -> AnyElement {
        let message = |text: String| {
            div()
                .text_size(px(crate::metrics::FONT_UI))
                .text_color(colors.muted)
                .child(SharedString::from(text))
        };
        match self.embeds.get(embed) {
            None => message(self.i18n.t("view.loading").to_owned()).into_any_element(),
            Some(Err(error)) => message(error.clone()).into_any_element(),
            Some(Ok((model, note))) => {
                let height = match model.kind {
                    ViewKind::Table => {
                        let rows = model.lines.len().clamp(1, 12) as f32;
                        crate::table::HEAD_H + crate::table::ROW_H * rows + 2.
                    }
                    ViewKind::List => {
                        crate::table::ROW_H * model.table.rows.len().clamp(1, 12) as f32
                    }
                    _ => 360.,
                };
                // ดูอย่างเดียว: แก้สูตรต้องเปิดไฟล์ .base
                let table = crate::views::render(model.clone(), Rc::new(|_, _, _| {}), cx);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(metrics::SPACE_XS))
                    .child(div().h(px(height)).w_full().child(table))
                    .children(note.clone().map(message))
                    .into_any_element()
            }
        }
    }

    fn preview_block(
        &self,
        line: &bl1z_core::preview::Line,
        cx: &mut Context<Self>,
        colors: PreviewColors,
    ) -> AnyElement {
        use bl1z_core::preview::Line;

        match line {
            Line::Heading { level, spans } => {
                let size = match level {
                    1 => 24.,
                    2 => 20.,
                    3 => 17.,
                    4 => 15.,
                    _ => 13.,
                };
                div()
                    .mt(px(metrics::SPACE_MD))
                    .child(self.preview_spans(spans, size, true, cx, colors))
                    .into_any_element()
            }
            Line::Paragraph(spans) => {
                self.preview_spans(spans, crate::metrics::FONT_CONTENT, false, cx, colors)
            }
            Line::Bullet { depth, spans } => div()
                .flex()
                .flex_row()
                .items_start()
                .pl(px(*depth as f32 * metrics::SPACE_MD))
                .child(marker("•", colors.accent))
                .child(div().flex_1().child(self.preview_spans(
                    spans,
                    crate::metrics::FONT_CONTENT,
                    false,
                    cx,
                    colors,
                )))
                .into_any_element(),
            Line::Ordered {
                depth,
                number,
                spans,
            } => div()
                .flex()
                .flex_row()
                .items_start()
                .pl(px(*depth as f32 * metrics::SPACE_MD))
                .child(marker(&format!("{number}."), colors.accent))
                .child(div().flex_1().child(self.preview_spans(
                    spans,
                    crate::metrics::FONT_CONTENT,
                    false,
                    cx,
                    colors,
                )))
                .into_any_element(),
            Line::Task { checked, spans } => div()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(metrics::SPACE_XS))
                .child(preview_icon(
                    if *checked {
                        icons::AppIcon::CheckboxChecked
                    } else {
                        icons::AppIcon::CheckboxUnchecked
                    },
                    colors,
                    self.settings.icons.style,
                ))
                .child(div().flex_1().child(self.preview_spans(
                    spans,
                    crate::metrics::FONT_CONTENT,
                    false,
                    cx,
                    colors,
                )))
                .into_any_element(),
            Line::Code { language, text } => {
                let mut block = div()
                    .p(px(metrics::SPACE_SM))
                    .rounded(px(metrics::RADIUS_SM))
                    .border_1()
                    .border_color(colors.border)
                    .bg(colors.surface)
                    .font_family(self.settings.fonts.mono.clone())
                    .text_size(px(crate::metrics::FONT_CONTENT))
                    .text_color(colors.text)
                    .child(SharedString::from(text.clone()));
                if let Some(language) = language {
                    block = block.child(
                        div()
                            .mt(px(metrics::SPACE_XS))
                            .text_size(px(crate::metrics::FONT_UI))
                            .text_color(colors.muted)
                            .child(SharedString::from(language.clone())),
                    );
                }
                block.into_any_element()
            }
            Line::Quote(spans) => div()
                .pl(px(metrics::SPACE_MD))
                .border_l_2()
                .border_color(colors.border)
                .child(self.preview_spans(
                    spans,
                    crate::metrics::FONT_CONTENT,
                    false,
                    cx,
                    PreviewColors {
                        text: colors.muted,
                        ..colors
                    },
                ))
                .into_any_element(),
            Line::Table { header, rows } => {
                let mut column = div().flex().flex_col().w_full();
                if !header.is_empty() {
                    column = column.child(table_row(header, true, colors));
                }
                for row in rows {
                    column = column.child(table_row(row, false, colors));
                }
                column.into_any_element()
            }
            Line::Callout { icon, color, lines } => {
                let mut inner = div().flex().flex_col().gap(px(metrics::SPACE_XS)).flex_1();
                for line in lines {
                    inner = inner.child(self.preview_block(line, cx, colors));
                }
                // สีของ callout (yellow_bg/red_bg/...) ต้องเห็นต่างกันจริง
                let tint = color.as_deref().and_then(|name| colors.base.callout(name));
                let mut card = div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(px(metrics::SPACE_SM))
                    .p(px(metrics::SPACE_SM))
                    .rounded(px(metrics::RADIUS_MD))
                    .border_1()
                    // alpha() ตั้งค่าความทึบตรง ๆ: สีธีมบางชุดโปร่งแสงอยู่แล้ว opacity() จะคูณซ้ำจนจาง
                    .border_color(tint.map_or(colors.border, |tint| tint.alpha(0.45)))
                    .bg(tint.map_or(colors.surface, |tint| tint.alpha(0.12)));
                if let Some(icon) = icon {
                    card = card.child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(crate::metrics::FONT_CONTENT))
                            .child(SharedString::from(icon.clone())),
                    );
                }
                card.child(inner).into_any_element()
            }
            Line::Media { kind, label } => {
                let icon = match kind {
                    bl1z_core::preview::MediaKind::Image => icons::AppIcon::Image,
                    bl1z_core::preview::MediaKind::File => icons::AppIcon::Attach,
                    bl1z_core::preview::MediaKind::Video => icons::AppIcon::Video,
                    bl1z_core::preview::MediaKind::Link => icons::AppIcon::ExternalLink,
                };
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(metrics::SPACE_XS))
                    .child(preview_icon(icon, colors, self.settings.icons.style))
                    .child(
                        div()
                            .text_size(px(crate::metrics::FONT_CONTENT))
                            .text_color(colors.muted)
                            .child(SharedString::from(label.clone())),
                    )
                    .into_any_element()
            }
            Line::Base(embed) => self.preview_embed(embed, cx, colors),
            Line::Rule => div()
                .h(px(1.))
                .w_full()
                .my(px(metrics::SPACE_SM))
                .bg(colors.border)
                .into_any_element(),
        }
    }

    /// วาด span หลายชิ้นในบรรทัดเดียว — wikilink กดได้ เปิดโน้ตปลายทาง
    fn preview_spans(
        &self,
        items: &[bl1z_core::preview::Span],
        size: f32,
        bold: bool,
        cx: &mut Context<Self>,
        colors: PreviewColors,
    ) -> AnyElement {
        let mut row = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_baseline()
            .gap(px(1.));
        for (index, span) in items.iter().enumerate() {
            // ให้ id ตั้งแต่ต้น: ปุ่มที่กดได้ต้องเป็น Stateful element
            let mut piece = div()
                .id(SharedString::from(format!("span:{index}:{}", span.text)))
                .text_size(px(size))
                .text_color(colors.text)
                .child(SharedString::from(span.text.clone()));
            if bold || span.bold {
                piece = piece.font_weight(gpui::FontWeight::BOLD);
            }
            if span.italic {
                piece = piece.italic();
            }
            if span.strike {
                piece = piece.line_through();
            }
            if span.code {
                piece = piece
                    .font_family(self.settings.fonts.mono.clone())
                    .px(px(metrics::SPACE_XS))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(colors.surface);
            }
            if span.link.is_some() {
                piece = piece.text_color(colors.accent).underline();
            }
            if let Some(target) = span.wiki_target.clone() {
                piece = piece
                    .text_color(colors.accent)
                    .underline()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _event, window, cx| {
                        this.open_by_name(&target, window, cx);
                    }));
            }
            row = row.child(piece);
        }
        row.into_any_element()
    }
}

/// ไอคอนของ preview — outline เท่านั้น และขนาดอิงตัวอักษรของผู้ใช้
fn preview_icon(
    icon: icons::AppIcon,
    colors: PreviewColors,
    policy: crate::settings::IconStyleSetting,
) -> AnyElement {
    icons::in_app(icon, icons::IconState::Idle, policy)
        .size(px(metrics::icon_px(crate::metrics::FONT_CONTENT)))
        .text_color(colors.muted)
        .into_any_element()
}

/// หลังหยุดพิมพ์นานเท่านี้ (มิลลิวินาที) จึงเขียนลงดิสก์
const AUTOSAVE_IDLE_MS: u64 = 1200;

fn marker(symbol: &str, accent: Hsla) -> AnyElement {
    div()
        .flex_shrink_0()
        .w(px(18.))
        .text_size(px(crate::metrics::FONT_CONTENT))
        .text_color(accent)
        .child(SharedString::from(symbol.to_owned()))
        .into_any_element()
}

fn table_row(cells: &[String], bold: bool, colors: PreviewColors) -> AnyElement {
    let mut row = div()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(metrics::SPACE_SM))
        .py(px(2.))
        .border_b_1()
        .border_color(colors.border);
    if bold {
        row = row.bg(colors.surface);
    }
    for cell in cells {
        let mut piece = div()
            .flex_1()
            .text_size(px(crate::metrics::FONT_CONTENT))
            .text_color(colors.text)
            .child(SharedString::from(cell.clone()));
        if bold {
            piece = piece.font_weight(gpui::FontWeight::BOLD);
        }
        row = row.child(piece);
    }
    row.into_any_element()
}

#[cfg(all(test, feature = "desktop-test"))]
mod screenshot_tests {
    use super::{EditorView, Settings};
    use gpui::AppContext;

    /// ถ่ายภาพหน้าจอของแอปจริงแบบ headless (ไม่ต้องมีจอ/X server)
    ///
    /// ใช้เมื่อตั้ง `BL1Z_SCREENSHOT=<ไฟล์.ppm>` และ `BL1Z_SHOT_VAULT=<vault>`
    /// (ไม่ตั้ง = ข้าม เพื่อไม่ให้ CI ปกติต้องมี GPU adapter)
    #[test]
    fn screenshot_writes_ppm_when_asked() {
        let Some(out) = std::env::var_os("BL1Z_SCREENSHOT") else {
            return;
        };
        let vault = std::env::var("BL1Z_SHOT_VAULT").expect("BL1Z_SHOT_VAULT");
        let note = std::env::var("BL1Z_SHOT_NOTE").unwrap_or_else(|_| "โน้ต.md".to_owned());
        let preview = std::env::var("BL1Z_SHOT_PREVIEW").is_ok();
        // ใช้ทำภาพโปรโมต: ธีม/ภาษา/ความละเอียด เลือกได้จาก env
        let locale = std::env::var("BL1Z_SHOT_LOCALE").unwrap_or_else(|_| "th".to_owned());
        let mode = std::env::var("BL1Z_SHOT_MODE").unwrap_or_else(|_| "dark".to_owned());
        let theme = std::env::var("BL1Z_SHOT_THEME").unwrap_or_else(|_| "Default Dark".to_owned());
        let scale: f32 = std::env::var("BL1Z_SHOT_SCALE")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(1.0);
        let width: f32 = std::env::var("BL1Z_SHOT_WIDTH")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(1240.0);
        let height: f32 = std::env::var("BL1Z_SHOT_HEIGHT")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(820.0);

        let document = bl1z_core::DocumentStore::new(vault.clone())
            .read(std::path::Path::new(&note))
            .expect("อ่านโน้ตตัวอย่างได้");
        let (body, frontmatter) = (document.body, document.frontmatter);

        let text_system = std::sync::Arc::new(gpui_wgpu::CosmicTextSystem::new("sans-serif"));
        let mut headless =
            gpui::HeadlessAppContext::with_platform(text_system, std::sync::Arc::new(()), || {
                gpui_platform::current_headless_renderer()
            });
        // ลงทะเบียนฟอนต์ชุดเดียวกับแอปจริง (Geist/Geist Mono/Noto Sans Thai)
        // ไม่งั้นภาพที่ได้จะไม่เหมือน production — และไทย/emoji จะเป็นกล่อง
        let shot_settings = Settings {
            locale: locale.clone(),
            ..Default::default()
        };
        headless.update(|cx| {
            gpui::component::init(cx);
            crate::fonts::install(cx, &shot_settings);
        });

        let settings = Settings {
            locale,
            mode,
            theme,
            workspace: crate::settings::WorkspaceSettings {
                root: Some(vault.clone()),
                ..Default::default()
            },
            ..Default::default()
        };
        let note_key = note.clone();
        let table = std::env::var("BL1Z_SHOT_TABLE").ok();
        let formula = std::env::var("BL1Z_SHOT_FORMULA").ok();
        let mut settings = settings;
        settings.workspace.table = table.clone();
        let opened = std::rc::Rc::new(std::cell::RefCell::new(None));
        let handle = opened.clone();

        let window = headless
            .open_window(
                gpui::size(gpui::px(width), gpui::px(height)),
                move |window, app| {
                    app.new(|cx| {
                        let mut view = EditorView::new(window, cx, settings);
                        view.preview_open = preview;
                        view.current_path = Some(note_key);
                        view.current_frontmatter = frontmatter;
                        let editor = view.editor.clone();
                        editor.update(cx, |state, cx| state.set_value(body, window, cx));
                        if table.is_some() {
                            view.table_open = true;
                            view.load_view(cx);
                        }
                        *handle.borrow_mut() = Some(cx.entity());
                        view
                    })
                },
            )
            .expect("เปิดหน้าต่าง headless ได้");
        if (scale - 1.0).abs() > f32::EPSILON {
            headless.simulate_window_scale_factor_change(window.into(), scale);
        }
        headless.run_until_parked();
        if let Some(name) = formula {
            let entity = opened.borrow().clone().expect("มีวิว");
            headless
                .update_window(window.into(), |_, window, cx| {
                    entity.update(cx, |view, cx| view.open_formula(Some(&name), window, cx));
                })
                .expect("หน้าต่างยังอยู่");
            headless.run_until_parked();
        }

        let image = headless
            .capture_screenshot(window.into())
            .expect("capture screenshot (ต้องมี GPU adapter ที่ทำ headless ได้)");
        let (width, height) = (image.width(), image.height());
        let mut ppm = format!("P6\n{width} {height}\n255\n").into_bytes();
        let raw = image.as_raw();
        for start in (0..raw.len()).step_by(4) {
            ppm.extend_from_slice(&raw[start..start + 3]);
        }
        std::fs::write(&out, ppm).expect("เขียนไฟล์ภาพได้");
    }
}
