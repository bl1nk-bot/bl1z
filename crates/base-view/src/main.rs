use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

type Properties = BTreeMap<String, Value>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ViewKind {
    Table,
    List,
    Card,
    #[serde(rename = "kanban")]
    Kanban,
    Dashboard,
    Feed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct View {
    /// ชื่อที่แสดงในแถบเลือก view ไม่จำเป็นต้องตรงกับชื่อไฟล์ Base
    name: String,
    kind: ViewKind,

    #[serde(default)]
    columns: Vec<String>,

    #[serde(default)]
    group_by: Option<String>,

    #[serde(default)]
    title_property: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct BaseConfig {
    #[serde(default)]
    files: Vec<String>,

    #[serde(default)]
    views: Vec<View>,
}

#[derive(Debug, Clone)]
struct Record {
    path: String,
    properties: Properties,
    content: String,
}

struct BaseViewApp {
    root: PathBuf,
    config: BaseConfig,
    records: Vec<Record>,
    active_view: usize,
    selected_record: Option<usize>,
    new_property: String,
    status: String,
}

impl BaseViewApp {
    fn open(root: PathBuf, config_relative_path: PathBuf) -> Result<Self, String> {
        validate_relative_path(&config_relative_path)?;

        let config_path = root.join(config_relative_path);
        let config = if config_path.exists() {
            let bytes = fs::read(&config_path).map_err(|e| e.to_string())?;
            serde_json_compat(&bytes)?
        } else {
            BaseConfig::default()
        };

        for file in &config.files {
            validate_relative_path(Path::new(file))?;
        }

        let mut app = Self {
            root,
            config,
            records: Vec::new(),
            active_view: 0,
            selected_record: None,
            new_property: String::new(),
            status: String::new(),
        };
        app.reload()?;
        Ok(app)
    }

    fn reload(&mut self) -> Result<(), String> {
        self.records = self
            .config
            .files
            .iter()
            .map(|relative| {
                let path = safe_path(&self.root, relative)?;
                let source = fs::read_to_string(path).map_err(|e| e.to_string())?;
                parse_markdown(relative.clone(), &source)
            })
            .collect::<Result<Vec<_>, String>>()?;
        self.status = "โหลดข้อมูลจากไฟล์แล้ว".into();
        Ok(())
    }

    /// แก้ property และบันทึก frontmatter ลงไฟล์จริงทันที
    fn set_property(
        &mut self,
        record_index: usize,
        key: String,
        raw_value: &str,
    ) -> Result<(), String> {
        let parsed = serde_yaml::from_str::<Value>(raw_value)
            .unwrap_or_else(|_| Value::String(raw_value.to_owned()));

        let record = self
            .records
            .get_mut(record_index)
            .ok_or_else(|| "ไม่พบไฟล์ที่เลือก".to_owned())?;

        record.properties.insert(key, parsed);
        self.write_record(record_index)?;
        Ok(())
    }

    fn remove_property(&mut self, record_index: usize, key: &str) -> Result<(), String> {
        let record = self
            .records
            .get_mut(record_index)
            .ok_or_else(|| "ไม่พบไฟล์ที่เลือก".to_owned())?;

        record.properties.remove(key);
        self.write_record(record_index)
    }

    /// แก้เนื้อหา Markdown แล้วเขียนกลับลงไฟล์จริงทันที
    fn set_content(&mut self, record_index: usize, content: String) -> Result<(), String> {
        let record = self
            .records
            .get_mut(record_index)
            .ok_or_else(|| "ไม่พบไฟล์ที่เลือก".to_owned())?;

        record.content = content;
        self.write_record(record_index)
    }

    fn write_record(&mut self, record_index: usize) -> Result<(), String> {
        let record = self
            .records
            .get(record_index)
            .ok_or_else(|| "ไม่พบไฟล์ที่เลือก".to_owned())?;

        let mut mapping = Mapping::new();
        for (key, value) in &record.properties {
            mapping.insert(Value::String(key.clone()), value.clone());
        }

        let yaml = serde_yaml::to_string(&Value::Mapping(mapping)).map_err(|e| e.to_string())?;

        let body = record.content.trim_start_matches('\n');
        let output = format!("---\n{yaml}---\n{body}");
        let path = safe_path(&self.root, &record.path)?;

        fs::write(path, output).map_err(|e| e.to_string())?;
        self.status = format!("บันทึก {} แล้ว", record.path);
        Ok(())
    }

    fn export_csv(&self, view: &View) -> Result<String, String> {
        let columns = view_columns(view, &self.records);
        let mut writer = csv::Writer::from_writer(Vec::new());

        let mut header = vec!["file".to_owned()];
        header.extend(columns.iter().cloned());
        writer.write_record(header).map_err(|e| e.to_string())?;

        for record in &self.records {
            let mut row = vec![record.path.clone()];
            row.extend(columns.iter().map(|column| {
                record
                    .properties
                    .get(column)
                    .map(value_to_string)
                    .unwrap_or_default()
            }));
            writer.write_record(row).map_err(|e| e.to_string())?;
        }

        let bytes = writer
            .into_inner()
            .map_err(|e| e.into_error().to_string())?;

        String::from_utf8(bytes).map_err(|e| e.to_string())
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

        let columns = view_columns(view, &self.records);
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
                            let mut text = record
                                .properties
                                .get(column)
                                .map(value_to_string)
                                .unwrap_or_default();

                            if ui
                                .add(egui::TextEdit::singleline(&mut text).desired_width(130.0))
                                .changed()
                            {
                                edits.push((record_index, column.clone(), text));
                            }
                        }
                        ui.end_row();
                    }
                });
        });

        // เขียนหลังจบการวนอ่าน records เพื่อหลีกเลี่ยง mutable/immutable borrow ชนกัน
        for (record_index, key, value) in edits {
            if let Err(error) = self.set_property(record_index, key, &value) {
                self.status = error;
            }
        }
    }

    fn show_list(&mut self, ui: &mut egui::Ui, view: &View) {
        for (index, record) in self.records.iter().enumerate() {
            let title = record_title(record, view);
            if ui
                .selectable_label(self.selected_record == Some(index), title)
                .clicked()
            {
                self.selected_record = Some(index);
            }
        }
    }

    fn show_cards(&mut self, ui: &mut egui::Ui, view: &View) {
        let columns = view_columns(view, &self.records);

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
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "ไม่ระบุ".into());
            groups.entry(group).or_default().push(index);
        }

        egui::ScrollArea::horizontal().show(ui, |ui| {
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
                    .filter(|s| !s.is_empty())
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

        ui.heading("แก้ไขไฟล์จริง");
        ui.small(&record.path);
        ui.separator();

        let properties: Vec<(String, String)> = record
            .properties
            .iter()
            .map(|(key, value)| (key.clone(), value_to_string(value)))
            .collect();

        let mut edits = Vec::new();
        let mut remove = None;

        for (key, mut text) in properties {
            ui.horizontal(|ui| {
                ui.label(&key);
                if ui
                    .add(egui::TextEdit::singleline(&mut text).desired_width(160.0))
                    .changed()
                {
                    edits.push((key.clone(), text.clone()));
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

                if !self.config.views.is_empty() {
                    self.active_view = self.active_view.min(self.config.views.len() - 1);

                    egui::ComboBox::from_id_salt("view_picker")
                        .selected_text(&self.config.views[self.active_view].name)
                        .show_ui(ui, |ui| {
                            for (index, view) in self.config.views.iter().enumerate() {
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

        if let Some(view) = self.config.views.get(self.active_view).cloned() {
            egui::SidePanel::right("inspector")
                .default_width(320.0)
                .show(ctx, |ui| self.show_inspector(ui));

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

    let app = BaseViewApp::open(PathBuf::from(root), PathBuf::from(base_file))
        .unwrap_or_else(|error| panic!("เปิด Base ไม่สำเร็จ: {error}"));

    eframe::run_native(
        "base-view",
        eframe::NativeOptions::default(),
        Box::new(|_creation_context| Ok(Box::new(app))),
    )
}

fn serde_json_compat(bytes: &[u8]) -> Result<BaseConfig, String> {
    // ไฟล์ config ใช้ JSON เพื่อให้แก้ไขง่ายและไม่ต้องผูกกับชื่อ view
    serde_json::from_slice(bytes).map_err(|e| e.to_string())
}

fn parse_markdown(path: String, source: &str) -> Result<Record, String> {
    if let Some(rest) = source.strip_prefix("---\n") {
        if let Some((yaml, body)) = rest.split_once("\n---") {
            let parsed: Value = serde_yaml::from_str(yaml).map_err(|e| e.to_string())?;

            let properties = match parsed {
                Value::Mapping(mapping) => mapping
                    .into_iter()
                    .filter_map(|(key, value)| match key {
                        Value::String(key) => Some((key, value)),
                        _ => None,
                    })
                    .collect(),
                Value::Null => Properties::new(),
                _ => return Err(format!("frontmatter ของ {path} ต้องเป็น YAML mapping")),
            };

            return Ok(Record {
                path,
                properties,
                content: body.strip_prefix('\n').unwrap_or(body).to_owned(),
            });
        }
    }

    Ok(Record {
        path,
        properties: Properties::new(),
        content: source.to_owned(),
    })
}

fn view_columns(view: &View, records: &[Record]) -> Vec<String> {
    if !view.columns.is_empty() {
        return view.columns.clone();
    }

    let mut columns = std::collections::BTreeSet::new();
    for record in records {
        columns.extend(record.properties.keys().cloned());
    }
    columns.into_iter().collect()
}

fn record_title(record: &Record, view: &View) -> String {
    if let Some(key) = &view.title_property {
        if let Some(value) = record.properties.get(key) {
            let title = value_to_string(value);
            if !title.is_empty() {
                return title;
            }
        }
    }

    Path::new(&record.path)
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

fn validate_relative_path(path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_) | Component::CurDir))
    {
        return Err(format!(
            "path ต้องเป็น relative path ที่ปลอดภัย: {}",
            path.display()
        ));
    }
    Ok(())
}

fn safe_path(root: &Path, relative: &str) -> Result<PathBuf, String> {
    validate_relative_path(Path::new(relative))?;
    Ok(root.join(relative))
}
