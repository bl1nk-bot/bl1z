//! หน้าตา editor ของแอป (GPUI): sidebar + header + editor + autocomplete
//! + theme picker + document search (fuzzy/literal จาก mylist-core)

use crate::actions::{
    AcceptCompletion, AcceptOrIndent, AcceptOrNewline, NextBookmark, PrevBookmark, SelectNext,
    SelectPrev, ToggleBookmark, ToggleBreakpoint, ToggleFind, ToggleStar, ToggleTable,
};
use crate::settings::Settings;
use crate::{autocomplete, icons, metrics, themes};

/// จำนวนแถวที่ popup แสดง — navigation ต้องวนไม่เกินนี้
const POPUP_ROWS: usize = 8;
use gpui::component::input::{Editor, EditorState, Input, InputEvent, InputState, Position};
use gpui::component::ActiveTheme;
use gpui::prelude::*;
use gpui::{
    div, px, AnyElement, Context, Entity, FocusHandle, Hsla, InteractiveElement, Render,
    SharedString, StatefulInteractiveElement, Subscription, Window,
};
use mylist_core::complete::{
    cycle_index, token_prefix, word_candidates, CompletionEngine, Symbol, SymbolKind,
};
use mylist_core::{DocumentStore, MarkerFile, MarkerKind, Markers, SourceSpec};
use std::path::PathBuf;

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
    starred: bool,
    theme_open: bool,
    search_open: bool,
    search_input: Entity<InputState>,
    find_open: bool,
    find_input: Entity<InputState>,
    find_replacement: Entity<InputState>,
    search_results: Vec<SearchRow>,
    table_open: bool,
    table: Option<base_view::Table>,
    /// ตัวหารูปของ vault ที่ตารางอ้าง (เก็บผลไว้ใช้ซ้ำทุก frame)
    table_assets: Option<base_view::asset::AssetIndex>,
    /// กลุ่มตาม `groupBy` ของ view: `None` = ไม่มี groupBy (แสดงทุกแถวตรง ๆ);
    /// `Some` = แสดงตามกลุ่ม โดย `Some` ที่ว่างคือ groupOrder ซ่อนทุกกลุ่ม (ไม่มีแถว)
    table_groups: Option<Vec<base_view::RowGroup>>,
    /// summary ท้ายคอลัมน์ตาม `summaries` ของ view
    table_summaries: std::collections::BTreeMap<String, String>,
    table_labels: Vec<(String, String)>,
    table_note: Option<String>,
    /// รอบการโหลดตารางเบื้องหลัง (ทิ้งผลของรอบเก่า)
    table_loads: TableLoads,
    /// error ล่าสุดที่ต้องเห็นบนหน้าจอ (ไม่ใช่ log เงียบ)
    error: ScreenError,
    table_focus: FocusHandle,
    markers: Markers,
    /// markers.json — ไฟล์เสียจะถูกล็อกไม่ให้บันทึกทับ
    marker_file: MarkerFile,
    current_path: Option<String>,
    settings: Settings,
    _sub: Subscription,
    _search_sub: Subscription,
    _find_sub: Subscription,
}

impl EditorView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, settings: Settings) -> Self {
        let editor = cx.new(|cx| EditorState::new(window, cx).placeholder("Start typing…"));
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search documents…"));
        let find_input = cx.new(|cx| InputState::new(window, cx).placeholder("Find…"));
        let find_replacement = cx.new(|cx| InputState::new(window, cx).placeholder("Replace…"));

        let engine = CompletionEngine::new(autocomplete::default_symbols());
        let marker_file = MarkerFile::open(marker_store_path());
        let mut error = ScreenError::default();
        if let Some(message) = marker_file.load_error() {
            eprintln!("mylist: {message}");
            error.report(message.to_owned(), true);
        }
        let sub = cx.subscribe(&editor, |this, _input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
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

        Self {
            editor,
            engine,
            suggest: Vec::new(),
            open: false,
            selected: 0,
            starred: false,
            theme_open: false,
            search_open: false,
            search_input,
            find_open: false,
            find_input,
            find_replacement,
            search_results: Vec::new(),
            table_open: false,
            table: None,
            table_assets: None,
            table_groups: None,
            table_summaries: Default::default(),
            table_labels: Vec::new(),
            table_note: None,
            table_loads: TableLoads::default(),
            error,
            table_focus: cx.focus_handle(),
            markers: Markers::default(),
            marker_file,
            current_path: None,
            settings,
            _sub: sub,
            _search_sub: search_sub,
            _find_sub: find_sub,
        }
    }

    /// คำนวณ candidate จากข้อความ + cursor (byte offset → char index)
    fn refresh(&mut self, cx: &mut Context<Self>) {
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

    /// รายงาน error ให้ผู้ใช้เห็น (stderr + แถบแดงในหน้าต่าง) ไม่กลืนเงียบ
    ///
    /// `from_markers` = error ของ markers.json ซึ่งหายเองเมื่อบันทึก markers สำเร็จ
    fn report_error(&mut self, message: String, from_markers: bool) {
        eprintln!("mylist: {message}");
        self.error.report(message, from_markers);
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
        match saved {
            Ok(_) => self.error.markers_saved(),
            Err(error) => self.report_error(error.to_string(), true),
        }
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
            self.report_error(format!("บันทึก settings ไม่ได้: {error}"), false);
        }
        let dark = self.settings.is_dark();
        themes::apply_named(cx, &self.settings.theme, dark);
        self.theme_open = false;
        cx.notify();
    }

    /// เปิดตาราง: อ่านไฟล์ตาราง คำนวณ และหารูปบน thread เบื้องหลัง แล้ววางผลเมื่อเสร็จ
    ///
    /// ระหว่างโหลดแสดงข้อความว่ากำลังโหลด หน้าจอไม่ค้างแม้ vault ใหญ่
    /// ผลของรอบที่ถูกแทนด้วยรอบใหม่แล้วถูกทิ้ง ([`TableLoads`])
    fn load_table(&mut self, cx: &mut Context<Self>) {
        self.apply_table(LoadedTable::note(Some("กำลังโหลดตาราง…".to_owned())));
        let load = self.table_loads.start();
        let root = self.settings.workspace.root.clone().map(PathBuf::from);
        let relative = self.settings.workspace.table.clone();
        let task = cx
            .background_executor()
            .spawn(async move { load_table_data(root, relative) });
        cx.spawn(async move |this, cx| {
            let loaded = task.await;
            // หน้าต่างถูกปิดไปแล้ว = ไม่มีที่ให้วาง ทิ้งผลได้
            let _ = this.update(cx, |this, cx| {
                if this.table_loads.finish(load) {
                    this.apply_table(loaded);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// วางผลโหลดตารางลงสถานะที่หน้าจออ่าน
    fn apply_table(&mut self, loaded: LoadedTable) {
        self.table = loaded.table;
        self.table_assets = loaded.assets;
        self.table_groups = loaded.groups;
        self.table_summaries = loaded.summaries;
        self.table_labels = loaded.labels;
        self.table_note = loaded.note;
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
        self.search_results.clear();

        if !query.trim().is_empty() {
            if let Some(root) = self.settings.workspace.root.clone() {
                let store = DocumentStore::new(root);
                if let Ok(dataset) = store.list(&SourceSpec::Vault) {
                    for hit in mylist_core::search(&dataset, &query, 20) {
                        self.search_results.push(SearchRow {
                            path: hit.document.path.clone(),
                            filename: hit.document.filename.clone(),
                            snippet: hit.snippet,
                        });
                    }
                }
            }
        }
        cx.notify();
    }

    fn open_result(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.search_results.get(index).cloned() else {
            return;
        };
        let Some(root) = self.settings.workspace.root.clone() else {
            return;
        };
        let store = DocumentStore::new(root);
        self.persist_markers();
        let Ok(document) = store.read(&row.path) else {
            return; // อ่านไม่ได้ = ไม่เปลี่ยนเอกสาร/identity
        };
        let body = document.body;
        self.editor.update(cx, |state, cx| {
            state.set_value(body, window, cx);
            state.set_cursor_position(Position::new(0, 0), window, cx);
        });
        let key = row.path.to_string_lossy().to_string();
        self.markers = self
            .marker_file
            .store()
            .get(&key)
            .cloned()
            .unwrap_or_default();
        self.current_path = Some(key);
        self.table_open = false;
        self.table_loads.cancel();
        self.table = None;
        self.table_assets = None;
        self.table_groups = None;
        self.table_summaries.clear();
        self.table_labels.clear();
        self.table_note = None;
        self.search_open = false;
        self.search_results.clear();
        cx.notify();
    }
}

/// ผลโหลดตารางหนึ่งรอบ สร้างบน thread เบื้องหลังแล้วส่งกลับมาวางที่หน้าจอ
#[derive(Default)]
struct LoadedTable {
    table: Option<base_view::Table>,
    /// ตัวหารูปที่หารูปของทุกช่องไว้แล้ว การวาดแต่ละ frame จึงอ่านจาก cache อย่างเดียว
    assets: Option<base_view::asset::AssetIndex>,
    groups: Option<Vec<base_view::RowGroup>>,
    summaries: std::collections::BTreeMap<String, String>,
    labels: Vec<(String, String)>,
    note: Option<String>,
}

impl LoadedTable {
    /// ไม่มีตาราง มีแต่ข้อความบอกเหตุ (หรือบอกว่ากำลังโหลด)
    fn note(note: Option<String>) -> Self {
        Self {
            note,
            ..Self::default()
        }
    }

    /// ตารางพร้อมตัวหารูปของ vault `root` ที่หารูปของทุกช่องไว้แล้ว
    fn table(table: base_view::Table, root: PathBuf) -> Self {
        let assets = base_view::asset::AssetIndex::new(root);
        // หารูปตอนโหลด ไม่ใช่ตอนวาด: frame แรกของ vault ใหญ่จะไม่ค้าง
        assets.resolve_table_images(&table);
        Self {
            table: Some(table),
            assets: Some(assets),
            ..Self::default()
        }
    }
}

/// โหลดตารางจาก settings: `.base` (view แรก) หรือ `.csv`/`.tsv` ทั้งหมดในฟังก์ชันเดียว
/// ที่ไม่แตะสถานะของหน้าจอ จึงรันบน thread เบื้องหลังได้
///
/// เหตุที่โหลดไม่ได้อยู่ใน `note` ของผล — ไม่แสดงตารางว่างเงียบ ๆ
fn load_table_data(root: Option<PathBuf>, relative: Option<String>) -> LoadedTable {
    let (Some(root), Some(relative)) = (root, relative) else {
        return LoadedTable::note(Some("ตั้ง workspace.root และ workspace.table ก่อน".to_owned()));
    };
    let relative_path = PathBuf::from(&relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|component| component == std::path::Component::ParentDir)
    {
        return LoadedTable::note(Some(
            "workspace.table ต้องเป็น path สัมพัทธ์ภายใน root".to_owned(),
        ));
    }

    let root = match std::fs::canonicalize(root) {
        Ok(root) => root,
        Err(error) => {
            return LoadedTable::note(Some(format!("หา workspace ไม่ได้: {error}")));
        }
    };
    let path = match std::fs::canonicalize(root.join(&relative_path)) {
        Ok(path) if path.starts_with(&root) => path,
        Ok(_) => {
            return LoadedTable::note(Some("workspace.table อยู่นอก workspace root".to_owned()));
        }
        Err(error) => {
            return LoadedTable::note(Some(format!("หาไฟล์ตารางไม่ได้: {error}")));
        }
    };
    let is_base = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("base"));

    if !is_base {
        return match base_view::dataset::load_single(&path) {
            Ok(table) => LoadedTable::table(table, root),
            Err(error) => LoadedTable::note(Some(format!("อ่านตารางไม่ได้: {error}"))),
        };
    }

    let source = match std::fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) => {
            return LoadedTable::note(Some(format!("อ่าน .base ไม่ได้: {error}")));
        }
    };
    let base = match base_view::BaseFile::parse(&source) {
        Ok(base) => base,
        Err(error) => {
            return LoadedTable::note(Some(format!(".base ไม่ถูกต้อง: {error}")));
        }
    };
    let Some(view) = base.views.first() else {
        return LoadedTable::note(Some(".base ไม่มี view".to_owned()));
    };
    if view.kind != "table" {
        return LoadedTable::note(Some(format!(
            "view `{}` เป็นชนิด {} — ยังรองรับเฉพาะ table",
            view.name, view.kind
        )));
    }

    let labels = base.columns(view);
    let files = match base_view::dataset::collect_markdown(&root) {
        Ok(files) => files,
        Err(error) => {
            return LoadedTable::note(Some(format!("อ่าน vault ไม่ได้: {error}")));
        }
    };
    let mut table = match base_view::dataset::load(&root, &files, &view.order) {
        Ok(table) => table,
        Err(error) => {
            return LoadedTable::note(Some(format!("โหลด dataset ไม่ได้: {error}")));
        }
    };

    // สูตรก่อน filter เพราะ filter อ้าง `formula.*` ได้
    let mut notes = Vec::new();
    // สูตรและ summary ของรอบนี้ใช้งบเวลาก้อนเดียวกัน
    let budget = base_view::formula::TableBudget::new(base_view::formula::TABLE_EVAL_LIMIT);
    let typed = match base_view::formula::apply(&mut table, &base.formulas, &view.order, &budget) {
        Ok(report) => {
            if let Some(first) = report.cell_errors.first() {
                notes.push(format!(
                    "สูตรคำนวณไม่ได้ {} ช่อง (เช่น `{}` ที่ {}: {})",
                    report.cell_errors.len(),
                    first.formula,
                    first.path,
                    first.message
                ));
            }
            report.values
        }
        Err(error) => {
            return LoadedTable::note(Some(error.to_string()));
        }
    };

    for filters in [base.filters.as_ref(), view.filters.as_ref()]
        .into_iter()
        .flatten()
    {
        if let Err(error) = base_view::filter::apply(&mut table, filters) {
            // filter ใช้ไม่ได้ = ไม่แสดงข้อมูล (การแสดงทั้งชุดทำให้ผู้ใช้เข้าใจผิด)
            return LoadedTable::note(Some(format!("filter ใช้ไม่ได้: {error}")));
        }
    }
    base_view::apply_sort(&mut table, &view.sort);
    base_view::apply_limit(&mut table, view.limit);

    // groupOrder ซ่อนบางกลุ่มได้: ตัดตารางเหลือแถวที่เห็นก่อน summary จะนับ
    // None = ไม่มี groupBy (แสดงแถวตรง ๆ); Some(ว่าง) = กลุ่มถูกซ่อนหมด ไม่แสดงแถวเลย
    let groups = view
        .group_by
        .as_ref()
        .map(|group_by| base_view::group_table(&mut table, group_by, view.group_order.as_deref()));
    let mut summaries = std::collections::BTreeMap::new();
    for (column, summary) in
        base_view::summary::compute(&table, &view.summaries, &base.summaries, &typed, &budget)
    {
        match summary {
            Ok(text) => {
                summaries.insert(column, text);
            }
            Err(error) => notes.push(error.to_string()),
        }
    }

    LoadedTable {
        groups,
        summaries,
        labels,
        note: (!notes.is_empty()).then(|| notes.join(" · ")),
        ..LoadedTable::table(table, root)
    }
}

/// นับรอบการโหลดตาราง: ผลของรอบที่มีรอบใหม่เริ่มแล้ว หรือที่ตารางถูกปิดไปแล้ว ถูกทิ้ง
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

/// แปลง byte offset → lsp Position (line/character)
fn position_at(text: &str, byte: usize) -> Position {
    let head = &text[..byte.min(text.len())];
    let line = head.matches('\n').count() as u32;
    let character = head.rsplit('\n').next().unwrap_or("").chars().count() as u32;
    Position::new(line, character)
}

impl Render for EditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (
            bg,
            fg,
            sidebar,
            sidebar_fg,
            muted_fg,
            accent,
            popover,
            popover_fg,
            border,
            selection,
            danger,
        ) = {
            let t = cx.theme();
            (
                t.background,
                t.foreground,
                t.sidebar,
                t.sidebar_foreground,
                t.muted_foreground,
                t.primary,
                t.popover,
                t.popover_foreground,
                t.border,
                t.selection,
                t.danger,
            )
        };

        let starred = self.starred;
        let star = if starred {
            icons::AppIcon::Star.icon(icons::IconStyle::Filled)
        } else {
            icons::AppIcon::Star.icon(icons::IconStyle::Regular)
        };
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

        // theme picker (รายชื่อธีม)
        let current_theme = self.settings.theme.clone();
        let theme_rows: Vec<AnyElement> = themes::names()
            .into_iter()
            .enumerate()
            .map(|(index, name)| {
                let active = name.eq_ignore_ascii_case(&current_theme);
                let chosen = name.clone();
                div()
                    .id(SharedString::from(format!("theme-{index}")))
                    .px(px(metrics::SPACE_SM))
                    .py(px(metrics::SPACE_XS))
                    .rounded(px(metrics::RADIUS_SM))
                    .text_size(px(crate::metrics::FONT_UI))
                    .text_color(if active { accent } else { fg })
                    .child(name)
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.pick_theme(chosen.clone(), cx);
                    }))
                    .into_any_element()
            })
            .collect();

        // ผู้ใช้วางไฟล์ธีมใหม่หลังแอปเปิด → ให้ปุ่มรีสตาร์ท
        let restart_button = (self.theme_open && themes::needs_restart()).then(|| {
            div()
                .id("theme-restart")
                .px(px(metrics::SPACE_SM))
                .py(px(metrics::SPACE_XS))
                .rounded(px(metrics::RADIUS_SM))
                .text_size(px(crate::metrics::FONT_UI))
                .text_color(accent)
                .child("Restart to load new themes")
                .on_click(cx.listener(|_this, _ev, _window, cx| themes::restart(cx)))
        });

        let theme_panel = div()
            .mx(px(metrics::SPACE_MD))
            .mb(px(metrics::SPACE_SM))
            .p(px(metrics::SPACE_SM))
            .bg(popover)
            .text_color(popover_fg)
            .border_1()
            .border_color(border)
            .rounded(px(metrics::RADIUS_MD))
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(4.))
            .children(theme_rows)
            .children(restart_button);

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
            .children(search_rows);

        let body: AnyElement = if self.table_open {
            let table_body = match &self.table {
                Some(table) => crate::table::render(
                    table,
                    self.table_assets.as_ref(),
                    self.table_groups.as_deref(),
                    &self.table_summaries,
                    &self.table_labels,
                    cx,
                ),
                // ระหว่างโหลดมีแค่ข้อความ "กำลังโหลด" ไม่บอกให้ไปแก้ settings ที่อาจถูกอยู่แล้ว
                None if self.table_loads.is_loading() => div().into_any_element(),
                None => div()
                    .text_color(muted_fg)
                    .text_size(px(crate::metrics::FONT_UI))
                    .child("ไม่มีตาราง — ตั้ง workspace.table เป็น .base/.csv/.tsv")
                    .into_any_element(),
            };
            let mut table_area = div()
                .id("table-area")
                .key_context("Editor")
                .track_focus(&self.table_focus)
                .flex()
                .flex_col()
                .gap(px(metrics::SPACE_SM));
            if let Some(note) = &self.table_note {
                table_area = table_area.child(
                    div()
                        .text_color(muted_fg)
                        .text_size(px(crate::metrics::FONT_UI))
                        .child(note.clone()),
                );
            }
            table_area.child(table_body).into_any_element()
        } else {
            Editor::new(&self.editor).h_full().into_any_element()
        };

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
            .child(find_button(
                "Prev",
                cx.listener(|this, _ev, _window, cx| this.find_step(true, cx)),
            ))
            .child(find_button(
                "Next",
                cx.listener(|this, _ev, _window, cx| this.find_step(false, cx)),
            ))
            .child(find_button(
                "Replace",
                cx.listener(|this, _ev, window, cx| this.replace_one(window, cx)),
            ))
            .child(find_button(
                "All",
                cx.listener(|this, _ev, window, cx| this.replace_every(window, cx)),
            ))
            .child(find_button(
                "Close",
                cx.listener(|this, _ev, _window, cx| {
                    this.find_open = false;
                    this.editor.update(cx, |state, cx| state.close_search(cx));
                    cx.notify();
                }),
            ));

        let mut editor_area = div()
            .flex_1()
            .relative()
            .p(px(metrics::SPACE_MD))
            .child(body);
        if self.open {
            editor_area = editor_area.child(popup);
        }

        let header = div()
            .h(px(48.))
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
                    .gap(px(metrics::SPACE_SM))
                    .child(
                        icons::in_app(icons::AppIcon::Document)
                            .size(px(16.))
                            .text_color(muted_fg),
                    )
                    .child(
                        div()
                            .text_size(px(crate::metrics::FONT_UI))
                            .child("Untitled"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(metrics::SPACE_SM))
                    .child(
                        div()
                            .id("search-toggle")
                            .px(px(metrics::SPACE_SM))
                            .py(px(metrics::SPACE_XS))
                            .rounded(px(metrics::RADIUS_SM))
                            .child(
                                icons::in_app(icons::AppIcon::Search)
                                    .size(px(16.))
                                    .text_color(muted_fg),
                            )
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.search_open = !this.search_open;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("theme-toggle")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(metrics::SPACE_XS))
                            .px(px(metrics::SPACE_SM))
                            .py(px(metrics::SPACE_XS))
                            .rounded(px(metrics::RADIUS_SM))
                            .child(
                                icons::in_app(icons::AppIcon::Theme)
                                    .size(px(16.))
                                    .text_color(muted_fg),
                            )
                            .child(
                                div()
                                    .text_size(px(crate::metrics::FONT_UI))
                                    .text_color(muted_fg)
                                    .child(current_theme),
                            )
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.theme_open = !this.theme_open;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("star-toggle")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(metrics::SPACE_XS))
                            .px(px(metrics::SPACE_SM))
                            .py(px(metrics::SPACE_XS))
                            .rounded(px(metrics::RADIUS_SM))
                            .child(star.size(px(18.)).text_color(star_color))
                            .child(
                                div()
                                    .text_size(px(crate::metrics::FONT_UI))
                                    .text_color(muted_fg)
                                    .child(if starred { "Starred" } else { "Star" }),
                            )
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.starred = !this.starred;
                                cx.notify();
                            })),
                    ),
            );

        let mut main_col = div().flex_1().h_full().flex().flex_col().child(header);
        if let Some(error) = self.error.message() {
            main_col = main_col.child(
                div()
                    .mx(px(metrics::SPACE_MD))
                    .mb(px(metrics::SPACE_SM))
                    .p(px(metrics::SPACE_SM))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(popover)
                    .border_1()
                    .border_color(danger)
                    .text_color(danger)
                    .text_size(px(metrics::FONT_UI))
                    .child(error),
            );
        }
        if self.search_open {
            main_col = main_col.child(search_panel);
        }
        if self.theme_open {
            main_col = main_col.child(theme_panel);
        }
        if self.find_open && !self.table_open {
            main_col = main_col.child(find_bar);
        }
        main_col = main_col.child(editor_area);

        div()
            .id("editor-root")
            .key_context("Editor")
            .size_full()
            .bg(bg)
            .text_color(fg)
            .flex()
            .flex_row()
            .on_action(cx.listener(|this, _: &ToggleTable, window, cx| {
                this.table_open = !this.table_open;
                if !this.table_open {
                    this.table_loads.cancel();
                }
                if this.table_open {
                    this.find_open = false;
                    this.editor.update(cx, |state, cx| state.close_search(cx));
                    this.open = false;
                    this.suggest.clear();
                    this.load_table(cx);
                    let table_focus = this.table_focus.clone();
                    window.defer(cx, move |window, cx| {
                        table_focus.focus(window, cx);
                    });
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleFind, window, cx| {
                this.toggle_find(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleStar, _window, cx| {
                this.starred = !this.starred;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &AcceptCompletion, window, cx| {
                if this.open {
                    let selected = this.selected;
                    this.accept(selected, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &AcceptOrIndent, window, cx| {
                if this.open {
                    let selected = this.selected;
                    this.accept(selected, window, cx);
                } else {
                    this.indent(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &AcceptOrNewline, window, cx| {
                if this.open {
                    let selected = this.selected;
                    this.accept(selected, window, cx);
                } else {
                    this.newline(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SelectNext, window, cx| {
                if this.open {
                    this.selected =
                        cycle_index(this.selected, this.suggest.len().min(POPUP_ROWS), 1);
                    cx.notify();
                } else {
                    this.move_vertical(1, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SelectPrev, window, cx| {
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
                            .child(div().text_size(px(crate::metrics::FONT_UI)).child("Mylist")),
                    )
                    .child(nav_item(icons::AppIcon::Search, "Search", sidebar_fg))
                    .child(nav_item(icons::AppIcon::Agent, "Agent", sidebar_fg))
                    .child(nav_item(icons::AppIcon::Dashboard, "Dashboard", sidebar_fg))
                    .child(nav_item(icons::AppIcon::Star, "Starred", sidebar_fg))
                    .child(
                        div()
                            .pt(px(metrics::SPACE_MD))
                            .text_size(px(crate::metrics::FONT_UI))
                            .text_color(muted_fg)
                            .child("Marks"),
                    )
                    .children(mark_rows),
            )
            .child(main_col)
    }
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

fn nav_item(icon: icons::AppIcon, label: &'static str, fg: Hsla) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(metrics::SPACE_SM))
        .px(px(metrics::SPACE_SM))
        .py(px(metrics::SPACE_XS))
        .rounded(px(metrics::RADIUS_SM))
        .child(icons::in_app(icon).size(px(16.)).text_color(fg))
        .child(
            div()
                .text_size(px(crate::metrics::FONT_UI))
                .text_color(fg)
                .child(label),
        )
}

/// ปุ่มเล็ก ๆ ของ find bar
fn find_button(
    label: &'static str,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(SharedString::from(format!("find-{label}")))
        .px(px(metrics::SPACE_SM))
        .py(px(2.))
        .rounded(px(metrics::RADIUS_SM))
        .text_size(px(12.))
        .child(label)
        .on_click(on_click)
        .into_any_element()
}

/// error บนจอ แยกช่องของ markers.json กับของที่อื่น (เช่น settings)
///
/// บันทึก markers สำเร็จ = ล้างเฉพาะช่องของ markers; error ของที่อื่นอยู่ต่อจนมีอันใหม่มาแทน
#[derive(Debug, Default)]
struct ScreenError {
    markers: Option<String>,
    other: Option<String>,
}

impl ScreenError {
    /// แสดง `message` แทน error เดิมของแหล่งเดียวกัน
    fn report(&mut self, message: String, from_markers: bool) {
        if from_markers {
            self.markers = Some(message);
        } else {
            self.other = Some(message);
        }
    }

    /// markers บันทึกได้แล้ว: error ของ markers ที่ค้างอยู่หมดความหมาย
    fn markers_saved(&mut self) {
        self.markers = None;
    }

    /// ข้อความที่แสดง: ทุก error ที่ยังค้าง คั่นด้วย " · "
    fn message(&self) -> Option<String> {
        let parts: Vec<&str> = [self.other.as_deref(), self.markers.as_deref()]
            .into_iter()
            .flatten()
            .collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

#[cfg(test)]
mod tests {
    use super::{load_table_data, replace_all_allowed, ScreenError, TableLoads};

    // โหลดตารางทั้งก้อน (อ่านไฟล์ตาราง + หารูปของทุกช่อง) จบได้บน thread อื่นที่ไม่ใช่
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
        let root = vault.path().to_path_buf();
        let loaded =
            std::thread::spawn(move || load_table_data(Some(root), Some("table.csv".into())))
                .join()
                .unwrap();
        assert_eq!(loaded.note, None);
        assert_eq!(loaded.table.as_ref().map(|table| table.rows.len()), Some(1));
        std::fs::remove_file(vault.path().join("cover.png")).unwrap();
        assert!(loaded.assets.unwrap().resolve_image("cover.png").is_ok());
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

    // ระหว่างโหลดยังไม่มีตาราง: สถานะต้องบอกว่ากำลังโหลด (หน้าจอจึงไม่ขึ้นคำแนะนำให้ไปแก้ settings)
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
    // ผลที่กลับมาทีหลังต้องถูกทิ้ง ไม่เติมข้อมูลตารางและตัวหารูปกลับเข้าไปค้างไว้
    #[test]
    fn closing_the_table_drops_the_running_load() {
        let mut loads = TableLoads::default();
        let running = loads.start();
        loads.cancel();
        assert!(!loads.is_loading());
        assert!(!loads.finish(running));
    }

    // markers.json เสียตอนเปิด แล้วผู้ใช้ซ่อมจนบันทึกได้: แถบ error ของ markers ต้องหาย
    #[test]
    fn marker_error_clears_after_markers_save() {
        let mut error = ScreenError::default();
        error.report("markers.json เสีย".into(), true);
        error.markers_saved();
        assert_eq!(error.message(), None);
    }

    // error ของ settings ที่มาทีหลังต้องไม่ถูกล้างเพราะ markers บันทึกได้
    #[test]
    fn settings_error_stays_after_markers_save() {
        let mut error = ScreenError::default();
        error.report("markers.json เสีย".into(), true);
        error.report("บันทึก settings ไม่ได้".into(), false);
        error.markers_saved();
        assert_eq!(error.message().as_deref(), Some("บันทึก settings ไม่ได้"));
    }

    // error ของ settings ที่มาก่อนต้องยังอยู่ ทั้งตอน markers บันทึกไม่ได้และตอนบันทึกได้แล้ว
    #[test]
    fn settings_error_survives_marker_failure_and_recovery() {
        let mut error = ScreenError::default();
        error.report("บันทึก settings ไม่ได้".into(), false);
        error.report("markers.json เสีย".into(), true);
        assert_eq!(
            error.message().as_deref(),
            Some("บันทึก settings ไม่ได้ · markers.json เสีย")
        );
        error.markers_saved();
        assert_eq!(error.message().as_deref(), Some("บันทึก settings ไม่ได้"));
    }

    #[test]
    fn replace_all_allows_case_insensitive_search_queries() {
        assert!(replace_all_allowed("FOO"));
    }

    #[test]
    fn replace_all_rejects_only_empty_query() {
        assert!(!replace_all_allowed(""));
    }
}
