use base_view::{BaseView, Record, View, ViewKind};
use eframe::egui;
use serde_yaml::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

struct BaseViewApp {
    base: BaseView,
    records: Vec<Record>,
    active_view: usize,
    selected_record: Option<usize>,
    new_property: String,
    status: String,
    /// Raw text being edited, keyed by (file path, property). Kept separate
    /// from parsed YAML so partial input survives reloads and failed saves.
    drafts: HashMap<(String, String), String>,
}

/// Draw a single-line draft editor. Returns the text when the user confirms
/// with Enter; otherwise the draft stays in `drafts`.
fn draft_edit(
    ui: &mut egui::Ui,
    drafts: &mut HashMap<(String, String), String>,
    path: &str,
    key: &str,
    current: &str,
    width: f32,
) -> Option<String> {
    let id = (path.to_owned(), key.to_owned());
    let text = drafts
        .entry(id.clone())
        .or_insert_with(|| current.to_owned());
    let response = ui.add(egui::TextEdit::singleline(text).desired_width(width));
    if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
        return Some(text.clone());
    }
    // Drop untouched drafts so external changes show up after a reload.
    if !response.has_focus() && text.as_str() == current {
        drafts.remove(&id);
    }
    None
}

impl BaseViewApp {
    fn open(root: PathBuf, config_relative_path: PathBuf) -> Result<Self, String> {
        let base = BaseView::open(root, config_relative_path).map_err(|error| error.to_string())?;
        let mut app = Self {
            base,
            records: Vec::new(),
            active_view: 0,
            selected_record: None,
            new_property: String::new(),
            status: String::new(),
            drafts: HashMap::new(),
        };
        app.reload()?;
        Ok(app)
    }

    fn reload(&mut self) -> Result<(), String> {
        self.records = self
            .base
            .load_records()
            .map_err(|error| error.to_string())?;
        self.status = "โหลดข้อมูลจากไฟล์แล้ว".into();
        Ok(())
    }

    fn set_property(
        &mut self,
        record_index: usize,
        key: String,
        raw_value: &str,
    ) -> Result<(), String> {
        let path = self
            .records
            .get(record_index)
            .ok_or_else(|| "ไม่พบไฟล์ที่เลือก".to_owned())?
            .path
            .clone();
        let parsed = serde_yaml::from_str::<Value>(raw_value)
            .unwrap_or_else(|_| Value::String(raw_value.to_owned()));
        self.base
            .set_property(&path, &key, parsed)
            .map_err(|error| error.to_string())?;
        // Saved: the draft is no longer needed. On failure it is kept for retry.
        self.drafts.remove(&(path, key));
        self.reload()
    }

    fn remove_property(&mut self, record_index: usize, key: &str) -> Result<(), String> {
        let path = self
            .records
            .get(record_index)
            .ok_or_else(|| "ไม่พบไฟล์ที่เลือก".to_owned())?
            .path
            .clone();
        self.base
            .remove_property(&path, key)
            .map_err(|error| error.to_string())?;
        self.reload()
    }

    fn set_content(&mut self, record_index: usize, content: String) -> Result<(), String> {
        let path = self
            .records
            .get(record_index)
            .ok_or_else(|| "ไม่พบไฟล์ที่เลือก".to_owned())?
            .path
            .clone();
        self.base
            .set_content(&path, content)
            .map_err(|error| error.to_string())?;
        self.reload()
    }

    fn export_csv(&self, view: &View) -> Result<String, String> {
        self.base
            .export_table_csv(&view.name)
            .map_err(|error| error.to_string())
    }

    fn show_table(&mut self, ui: &mut egui::Ui, view: &View) {
        if ui.button("คัดลอกตารางเป็น CSV").clicked() {
            match self.export_csv(view) {
                Ok(csv) => {
                    ui.ctx().copy_text(csv);
                    self.status = "คัดลอก CSV ลง clipboard แล้ว".into();
                }
                Err(error) => self.status = error,
            }
        }

        let columns = if view.columns.is_empty() {
            let mut columns = std::collections::BTreeSet::new();
            for record in &self.records {
                columns.extend(record.properties.keys().cloned());
            }
            columns.into_iter().collect()
        } else {
            view.columns.clone()
        };
        let mut edits: Vec<(usize, String, String)> = Vec::new();

        egui::ScrollArea::both().show(ui, |ui| {
            egui::Grid::new("base_table")
                .striped(true)
                .min_col_width(120.0)
                .show(ui, |ui| {
                    ui.strong("ไฟล์");
                    for column in &columns {
                        ui.strong(column);
                    }
                    ui.end_row();

                    for (record_index, record) in self.records.iter().enumerate() {
                        if ui
                            .selectable_label(
                                self.selected_record == Some(record_index),
                                &record.path,
                            )
                            .clicked()
                        {
                            self.selected_record = Some(record_index);
                        }
                        for column in &columns {
                            let current = record
                                .properties
                                .get(column)
                                .map(value_to_string)
                                .unwrap_or_default();
                            if let Some(text) = draft_edit(
                                ui,
                                &mut self.drafts,
                                &record.path,
                                column,
                                &current,
                                130.0,
                            ) {
                                edits.push((record_index, column.clone(), text));
                            }
                        }
                        ui.end_row();
                    }
                });
        });

        for (record_index, key, value) in edits {
            if let Err(error) = self.set_property(record_index, key, &value) {
                self.status = error;
            }
        }
    }

    fn show_list(&mut self, ui: &mut egui::Ui, view: &View) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (index, record) in self.records.iter().enumerate() {
                let title = record_title(record, view);
                if ui
                    .selectable_label(self.selected_record == Some(index), title)
                    .clicked()
                {
                    self.selected_record = Some(index);
                }
            }
        });
    }

    fn show_cards(&mut self, ui: &mut egui::Ui, view: &View) {
        let columns = if view.columns.is_empty() {
            let mut columns = std::collections::BTreeSet::new();
            for record in &self.records {
                columns.extend(record.properties.keys().cloned());
            }
            columns.into_iter().collect()
        } else {
            view.columns.clone()
        };
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (index, record) in self.records.iter().enumerate() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    if ui
                        .selectable_label(
                            self.selected_record == Some(index),
                            record_title(record, view),
                        )
                        .clicked()
                    {
                        self.selected_record = Some(index);
                    }
                    ui.small(&record.path);
                    for key in &columns {
                        if let Some(value) = record.properties.get(key) {
                            ui.label(format!("{key}: {}", value_to_string(value)));
                        }
                    }
                });
                ui.add_space(6.0);
            }
        });
    }

    fn show_kanban(&mut self, ui: &mut egui::Ui, view: &View) {
        let group_by = view.group_by.as_deref().unwrap_or("status");
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, record) in self.records.iter().enumerate() {
            let group = record
                .properties
                .get(group_by)
                .map(value_to_string)
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "ไม่ระบุ".into());
            groups.entry(group).or_default().push(index);
        }
        egui::ScrollArea::both().show(ui, |ui| {
            ui.horizontal_top(|ui| {
                for (group, indexes) in groups {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_min_width(210.0);
                        ui.heading(group);
                        ui.separator();
                        for index in indexes {
                            let record = &self.records[index];
                            if ui
                                .selectable_label(
                                    self.selected_record == Some(index),
                                    record_title(record, view),
                                )
                                .clicked()
                            {
                                self.selected_record = Some(index);
                            }
                            ui.small(&record.path);
                        }
                    });
                }
            });
        });
    }

    fn show_dashboard(&self, ui: &mut egui::Ui, view: &View) {
        ui.heading(format!("ทั้งหมด {} รายการ", self.records.len()));
        if let Some(property) = &view.group_by {
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
            for record in &self.records {
                let value = record
                    .properties
                    .get(property)
                    .map(value_to_string)
                    .filter(|value| !value.is_empty())
                    .unwrap_or_else(|| "ไม่ระบุ".into());
                *counts.entry(value).or_default() += 1;
            }
            ui.label(format!("สรุปตาม property: {property}"));
            ui.separator();
            for (value, count) in counts {
                ui.horizontal(|ui| {
                    ui.label(value);
                    ui.add(egui::ProgressBar::new(
                        count as f32 / self.records.len().max(1) as f32,
                    ));
                    ui.label(count.to_string());
                });
            }
        } else {
            ui.label("กำหนด group_by ใน config เพื่อแสดงสรุปตาม property");
        }
    }

    fn show_feed(&mut self, ui: &mut egui::Ui, view: &View) {
        let mut content_edits = Vec::new();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (index, record) in self.records.iter().enumerate() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    if ui
                        .selectable_label(
                            self.selected_record == Some(index),
                            record_title(record, view),
                        )
                        .clicked()
                    {
                        self.selected_record = Some(index);
                    }
                    ui.small(&record.path);
                    let mut content = record.content.clone();
                    if ui
                        .add(
                            egui::TextEdit::multiline(&mut content)
                                .desired_rows(5)
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        content_edits.push((index, content));
                    }
                });
                ui.add_space(8.0);
            }
        });
        for (index, content) in content_edits {
            if let Err(error) = self.set_content(index, content) {
                self.status = error;
            }
        }
    }

    fn show_inspector(&mut self, ui: &mut egui::Ui) {
        let Some(index) = self.selected_record else {
            ui.label("เลือกแถว การ์ด หรือรายการ เพื่อแก้ property");
            return;
        };
        let Some(record) = self.records.get(index) else {
            self.selected_record = None;
            return;
        };
        let record_path = record.path.clone();
        ui.heading("แก้ไขไฟล์จริง");
        ui.small(&record_path);
        ui.separator();
        let properties: Vec<(String, String)> = record
            .properties
            .iter()
            .map(|(key, value)| (key.clone(), value_to_string(value)))
            .collect();
        let mut edits = Vec::new();
        let mut remove = None;
        for (key, current) in properties {
            ui.horizontal(|ui| {
                ui.label(&key);
                if let Some(text) =
                    draft_edit(ui, &mut self.drafts, &record_path, &key, &current, 160.0)
                {
                    edits.push((key.clone(), text));
                }
                if ui.small_button("ลบ").clicked() {
                    remove = Some(key.clone());
                }
            });
        }
        for (key, value) in edits {
            if let Err(error) = self.set_property(index, key, &value) {
                self.status = error;
            }
        }
        if let Some(key) = remove {
            if let Err(error) = self.remove_property(index, &key) {
                self.status = error;
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.new_property);
            if ui.button("เพิ่ม property").clicked() && !self.new_property.trim().is_empty()
            {
                let key = self.new_property.trim().to_owned();
                self.new_property.clear();
                if let Err(error) = self.set_property(index, key, "") {
                    self.status = error;
                }
            }
        });
    }
}

impl eframe::App for BaseViewApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("base-view");
                let views = self.base.config().views.clone();
                if !views.is_empty() {
                    self.active_view = self.active_view.min(views.len() - 1);
                    egui::ComboBox::from_id_salt("view_picker")
                        .selected_text(&views[self.active_view].name)
                        .show_ui(ui, |ui| {
                            for (index, view) in views.iter().enumerate() {
                                ui.selectable_value(&mut self.active_view, index, &view.name);
                            }
                        });
                } else {
                    ui.label("ยังไม่มี view ในไฟล์ Base");
                }
                if ui.button("โหลดไฟล์ใหม่").clicked() {
                    if let Err(error) = self.reload() {
                        self.status = error;
                    }
                }
                ui.separator();
                ui.label(&self.status);
            });
        });
        let view = self.base.config().views.get(self.active_view).cloned();
        if let Some(view) = view {
            egui::SidePanel::right("inspector")
                .default_width(320.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.show_inspector(ui));
                });
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading(&view.name);
                ui.separator();
                match view.kind {
                    ViewKind::Table => self.show_table(ui, &view),
                    ViewKind::List => self.show_list(ui, &view),
                    ViewKind::Card => self.show_cards(ui, &view),
                    ViewKind::Kanban => self.show_kanban(ui, &view),
                    ViewKind::Dashboard => self.show_dashboard(ui, &view),
                    ViewKind::Feed => self.show_feed(ui, &view),
                }
            });
        } else {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading("ไม่พบ view");
                ui.label("เพิ่ม view ในไฟล์ Base config ก่อนเปิดใช้งาน");
            });
        }
    }
}

fn main() -> eframe::Result<()> {
    let mut args = std::env::args().skip(1);
    let root = args.next().unwrap_or_else(|| ".".into());
    let base_file = args.next().unwrap_or_else(|| "project.base.json".into());
    let app = match BaseViewApp::open(PathBuf::from(root), PathBuf::from(base_file)) {
        Ok(app) => app,
        Err(error) => {
            eprintln!("เปิด Base ไม่สำเร็จ: {error}");
            return Ok(());
        }
    };
    eframe::run_native(
        "base-view",
        eframe::NativeOptions::default(),
        Box::new(|_creation_context| Ok(Box::new(app))),
    )
}

fn record_title(record: &Record, view: &View) -> String {
    if let Some(property) = &view.title_property {
        if let Some(value) = record.properties.get(property) {
            let title = value_to_string(value);
            if !title.is_empty() {
                return title;
            }
        }
    }
    std::path::Path::new(&record.path)
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or(&record.path)
        .to_owned()
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => serde_yaml::to_string(other)
            .unwrap_or_default()
            .trim()
            .to_owned(),
    }
}
