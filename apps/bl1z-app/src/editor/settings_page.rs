//! หน้าตั้งค่า: กลุ่มรายการในการ์ดมน กดเข้าหน้าย่อย มีช่องค้นหาและปุ่มย้อนกลับ
//!
//! ใส่เฉพาะรายการที่ทำงานได้จริง ของที่ยังไม่มีขึ้น coming soon

use super::EditorView;
use super::ui::chrome;
use crate::icons::AppIcon;
use crate::metrics;
use crate::palette::Palette;
use crate::themes;
use bl1z_core::app_commands::APP_COMMANDS;
use gpui::component::input::Input;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, SharedString, Stateful, Window, div, px};

/// ความกว้างสูงสุดของคอลัมน์รายการ
const COLUMN: f32 = 680.0;
const SIDEBAR: f32 = 280.0;
const ROW: f32 = 36.0;
const GLYPH: f32 = 16.0;
const LOG_LINES: usize = 200;
const FONT_SIZES: [f32; 5] = [12.0, 14.0, 16.0, 18.0, 20.0];

/// ฟอนต์ที่ฝังมากับแอปรวมกับของเครื่อง อ่านครั้งเดียว (ฟอนต์ที่ติดตั้งใหม่เห็นหลังเปิดแอปใหม่)
fn font_families() -> &'static [String] {
    static FAMILIES: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        let mut names = crate::system_fonts::families().unwrap_or_else(|error| {
            bl1z_core::log::write(&format!("fonts: {error}"));
            Vec::new()
        });
        names.extend(crate::fonts::bundled_families().map(str::to_owned));
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        names
    });
    &FAMILIES
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Main,
    About,
    Log,
    Appearance,
    UiFont,
    EditorFont,
    Interface,
    Editor,
    Files,
    Hotkeys,
    CorePlugins,
    Plugins,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Main => "settings.title",
            Page::About => "settings.about",
            Page::Log => "settings.log",
            Page::Appearance => "settings.appearance",
            Page::UiFont => "settings.ui_font",
            Page::EditorFont => "settings.editor_font",
            Page::Interface => "settings.interface",
            Page::Editor => "settings.editor",
            Page::Files => "settings.files",
            Page::Hotkeys => "settings.hotkeys",
            Page::CorePlugins => "settings.core_plugins",
            Page::Plugins => "settings.plugins",
        }
    }

    fn parent(self) -> Option<Page> {
        match self {
            Page::Log => Some(Page::About),
            Page::UiFont | Page::EditorFont => Some(Page::Appearance),
            _ => None,
        }
    }
}

/// สิ่งที่อยู่ท้ายแถว
enum Trail {
    /// กดเข้าหน้าย่อย
    Chevron,
    Value(String),
    Switch(bool),
    None,
}

type Action = Box<dyn Fn(&mut EditorView, &mut Window, &mut Context<EditorView>)>;

struct Row {
    icon: Option<AppIcon>,
    label: String,
    trail: Trail,
    action: Option<Action>,
}

impl Row {
    fn new(label: impl Into<String>) -> Self {
        Self {
            icon: None,
            label: label.into(),
            trail: Trail::None,
            action: None,
        }
    }

    fn icon(mut self, icon: AppIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    fn trail(mut self, trail: Trail) -> Self {
        self.trail = trail;
        self
    }

    fn on(
        mut self,
        action: impl Fn(&mut EditorView, &mut Window, &mut Context<EditorView>) + 'static,
    ) -> Self {
        self.action = Some(Box::new(action));
        self
    }
}

impl EditorView {
    fn goto_settings(&mut self, page: Page, cx: &mut Context<Self>) {
        self.settings_page = page;
        cx.notify();
    }

    /// ย้อนหนึ่งชั้น; `false` = อยู่ชั้นบนสุดแล้ว
    pub(super) fn settings_back(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(parent) = self.settings_page.parent() else {
            return false;
        };
        self.goto_settings(parent, cx);
        true
    }

    fn save_settings(&mut self) {
        if let Err(error) = self.settings.save() {
            self.report_failure("notice.settings_save_failed", &[], &error);
        }
    }

    /// ภาษาเปลี่ยนต้องเริ่มแอปใหม่ (ข้อความในช่องกรอกถูกตั้งตอนสร้าง)
    fn set_language(&mut self, locale: &str, cx: &mut Context<Self>) {
        if self.settings.locale == locale {
            return;
        }
        if self.dirty {
            self.flush(cx);
        }
        if self.dirty {
            return;
        }
        self.settings.locale = locale.to_owned();
        self.save_settings();
        self.persist_markers();
        if let Err(problem) = themes::restart(cx) {
            self.report_failure("notice.restart_failed", &[], &problem);
        }
        cx.notify();
    }

    fn set_plugin_enabled(&mut self, id: &str, enabled: bool, cx: &mut Context<Self>) {
        let result = plugin::formula::load_state().and_then(|mut state| {
            if let Some(entry) = state.get_mut(id) {
                entry.enabled = enabled;
            }
            plugin::formula::save_state(&state)
        });
        if let Err(error) = result {
            self.report_failure("notice.settings_save_failed", &[], &error);
        }
        self.refresh_files(cx);
        cx.notify();
    }

    fn set_restricted(&mut self, on: bool, cx: &mut Context<Self>) {
        let dir = plugin::formula::store_dir();
        let marker = dir.join("restricted");
        let result = if on {
            std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&marker, ""))
        } else {
            match std::fs::remove_file(&marker) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            }
        };
        if let Err(error) = result {
            self.report_failure("notice.settings_save_failed", &[], &error);
        }
        self.refresh_files(cx);
        cx.notify();
    }

    fn hotkey_rows(&self) -> Vec<Row> {
        APP_COMMANDS
            .iter()
            .map(|(id, default, _)| {
                let key = self
                    .settings
                    .keymap
                    .iter()
                    .rev()
                    .find(|spec| spec.action == *id)
                    .map_or(*default, |spec| spec.keystroke.as_str());
                Row::new(id.replace('_', " ")).trail(Trail::Value(key.to_owned()))
            })
            .collect()
    }

    /// กลุ่มของหน้า: (หัวข้อ, แถว)
    fn groups(&self, page: Page) -> Vec<(Option<String>, Vec<Row>)> {
        let t = |key: &str| self.i18n.t(key).to_owned();
        let open = |label: &str, icon: AppIcon, to: Page| {
            Row::new(t(label))
                .icon(icon)
                .trail(Trail::Chevron)
                .on(move |this, _window, cx| this.goto_settings(to, cx))
        };
        let soon = |label: &str, icon: AppIcon| {
            Row::new(t(label))
                .icon(icon)
                .trail(Trail::Value(t("settings.coming_soon")))
        };
        match page {
            Page::Main => {
                let recovery = Row::new(t("recovery.title")).icon(AppIcon::History);
                let recovery = if self.current_path.is_some() {
                    recovery.trail(Trail::Chevron).on(|this, window, cx| {
                        window.remove_window();
                        this.in_main_window(cx, |this, _window, cx| {
                            if let Err(error) = this.open_recovery() {
                                this.report_failure("notice.open_failed", &[("file", "")], &error);
                            }
                            cx.notify();
                        });
                    })
                } else {
                    recovery.trail(Trail::Value(t("settings.open_note_first")))
                };
                vec![
                    (
                        Some(t("settings.options")),
                        vec![
                            open("settings.about", AppIcon::Book, Page::About),
                            open("settings.appearance", AppIcon::Theme, Page::Appearance),
                            open("settings.interface", AppIcon::Dashboard, Page::Interface),
                            open("settings.editor", AppIcon::Edit, Page::Editor),
                            open("settings.files", AppIcon::Folder, Page::Files),
                            open("settings.hotkeys", AppIcon::TextProperty, Page::Hotkeys),
                            open("settings.core_plugins", AppIcon::Attach, Page::CorePlugins),
                            open("settings.plugins", AppIcon::ExternalLink, Page::Plugins),
                        ],
                    ),
                    (
                        Some(t("settings.features")),
                        vec![
                            recovery,
                            soon("nav.agent", AppIcon::Agent),
                            soon("settings.sync", AppIcon::ReplaceAll),
                            soon("settings.publish", AppIcon::ArrowUp),
                        ],
                    ),
                ]
            }
            Page::About => vec![(
                None,
                vec![
                    Row::new(t("settings.version"))
                        .trail(Trail::Value(env!("CARGO_PKG_VERSION").to_owned())),
                    Row::new(t("settings.log"))
                        .trail(Trail::Chevron)
                        .on(|this, _window, cx| this.goto_settings(Page::Log, cx)),
                ],
            )],
            Page::Appearance => {
                let mut rows: Vec<Row> = themes::names()
                    .into_iter()
                    .map(|name| {
                        let active = name.eq_ignore_ascii_case(&self.settings.theme);
                        let chosen = name.clone();
                        Row::new(name)
                            .trail(if active {
                                Trail::Value("✓".to_owned())
                            } else {
                                Trail::None
                            })
                            .on(move |this, _window, cx| this.pick_theme(chosen.clone(), cx))
                    })
                    .collect();
                if themes::needs_restart() {
                    rows.insert(
                        0,
                        Row::new(t("theme.restart")).on(|this, _window, cx| {
                            if !this.save_before_leaving(cx) {
                                return;
                            }
                            if let Err(problem) = themes::restart(cx) {
                                this.report_failure("notice.restart_failed", &[], &problem);
                                cx.notify();
                            }
                        }),
                    );
                }
                let font = |label: &str, current: &str, page: Page| {
                    Row::new(t(label))
                        .trail(Trail::Value(current.to_owned()))
                        .on(move |this, _window, cx| this.goto_settings(page, cx))
                };
                let fonts = vec![
                    font("settings.ui_font", &self.settings.fonts.ui, Page::UiFont),
                    font(
                        "settings.editor_font",
                        &self.settings.fonts.editor,
                        Page::EditorFont,
                    ),
                ];
                vec![
                    (Some(t("settings.fonts")), fonts),
                    (Some(t("settings.theme")), rows),
                ]
            }
            Page::UiFont | Page::EditorFont => {
                let ui = page == Page::UiFont;
                let current = match ui {
                    true => &self.settings.fonts.ui,
                    false => &self.settings.fonts.editor,
                };
                let rows = font_families()
                    .iter()
                    .map(|family| {
                        let chosen = family.clone();
                        Row::new(family.clone())
                            .trail(match family == current {
                                true => Trail::Value("✓".to_owned()),
                                false => Trail::None,
                            })
                            .on(move |this, _window, cx| this.pick_font(ui, chosen.clone(), cx))
                    })
                    .collect();
                vec![(None, rows)]
            }
            Page::Interface => {
                let language = |label: &str, code: &'static str| {
                    Row::new(label)
                        .trail(if self.settings.locale == code {
                            Trail::Value("✓".to_owned())
                        } else {
                            Trail::None
                        })
                        .on(move |this, _window, cx| this.set_language(code, cx))
                };
                vec![
                    (
                        Some(t("settings.language")),
                        vec![language("English", "en"), language("ไทย", "th")],
                    ),
                    (
                        Some(t("settings.command_line")),
                        vec![
                            Row::new(t("cli.enable_label"))
                                .trail(Trail::Switch(crate::register::is_registered()))
                                .on(|this, _window, cx| this.toggle_cli(cx)),
                        ],
                    ),
                ]
            }
            Page::Editor => {
                let autocomplete = self.settings.editor.autocomplete;
                let size = |value: f32| {
                    Row::new(format!("{value} px"))
                        .trail(if self.settings.editor.font_size == value {
                            Trail::Value("✓".to_owned())
                        } else {
                            Trail::None
                        })
                        .on(move |this, _window, cx| {
                            this.settings.editor.font_size = value;
                            this.save_settings();
                            cx.notify();
                        })
                };
                vec![
                    (
                        None,
                        vec![
                            Row::new(t("settings.autocomplete"))
                                .trail(Trail::Switch(autocomplete))
                                .on(move |this, _window, cx| {
                                    this.settings.editor.autocomplete = !autocomplete;
                                    this.open = false;
                                    this.suggest.clear();
                                    this.save_settings();
                                    cx.notify();
                                }),
                        ],
                    ),
                    (
                        Some(t("settings.font_size")),
                        FONT_SIZES.into_iter().map(size).collect(),
                    ),
                ]
            }
            Page::Files => {
                let vault = self
                    .settings
                    .workspace
                    .root
                    .clone()
                    .unwrap_or_else(|| t("settings.none"));
                vec![
                    (
                        Some(t("settings.vault")),
                        vec![
                            Row::new(vault),
                            Row::new(t("files.open_folder"))
                                .icon(AppIcon::OpenFolder)
                                .trail(Trail::Chevron)
                                .on(|this, _window, cx| {
                                    this.in_main_window(cx, |this, window, cx| {
                                        this.choose_folder(window, cx);
                                    });
                                }),
                        ],
                    ),
                    (
                        None,
                        vec![
                            Row::new(t("settings.deleted_files"))
                                .trail(Trail::Value(".trash".to_owned())),
                            Row::new(t("settings.update_links"))
                                .trail(Trail::Value(t("settings.always"))),
                        ],
                    ),
                ]
            }
            Page::Hotkeys => vec![(Some(t("settings.hotkeys_hint")), self.hotkey_rows())],
            Page::CorePlugins => vec![(
                Some(t("settings.icon_packs")),
                plugin::icons::packs()
                    .into_iter()
                    .filter(|pack| pack.core)
                    .map(|pack| Row::new(pack.name).trail(Trail::Value(t("settings.always_on"))))
                    .collect(),
            )],
            Page::Plugins => {
                let restricted = plugin::formula::restricted();
                let installed = match plugin::formula::load_state() {
                    Ok(state) if state.is_empty() => vec![Row::new(t("settings.no_plugins"))],
                    Ok(state) => state
                        .into_iter()
                        .map(|(id, entry)| {
                            let on = entry.enabled;
                            let name = id.clone();
                            Row::new(name)
                                .trail(Trail::Switch(on))
                                .on(move |this, _window, cx| {
                                    this.set_plugin_enabled(&id, !on, cx);
                                })
                        })
                        .collect(),
                    Err(error) => vec![Row::new(error.to_string())],
                };
                vec![
                    (
                        None,
                        vec![
                            Row::new(t("settings.restricted"))
                                .trail(Trail::Switch(restricted))
                                .on(move |this, _window, cx| this.set_restricted(!restricted, cx)),
                        ],
                    ),
                    (Some(t("settings.installed")), installed),
                ]
            }
            Page::Log => Vec::new(),
        }
    }

    fn settings_row(
        &self,
        id: SharedString,
        row: Row,
        divider: bool,
        colors: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let clickable = row.action.is_some();
        let (hover, accent) = (colors.selection, colors.accent);
        let trail: Option<AnyElement> = match row.trail {
            Trail::Chevron => Some(
                chrome(AppIcon::ChevronRight)
                    .size(px(16.))
                    .text_color(colors.muted)
                    .into_any_element(),
            ),
            Trail::Value(value) => Some(
                div()
                    .text_color(colors.muted)
                    .child(SharedString::from(value))
                    .into_any_element(),
            ),
            Trail::Switch(on) => Some(
                div()
                    .flex()
                    .flex_row()
                    .w(px(40.))
                    .h(px(22.))
                    .p(px(2.))
                    .rounded(px(11.))
                    .bg(if on { accent } else { colors.border })
                    .when(on, |track| track.justify_end())
                    .child(div().size(px(18.)).rounded(px(9.)).bg(if on {
                        colors.background
                    } else {
                        colors.muted
                    }))
                    .into_any_element(),
            ),
            Trail::None => None,
        };
        let action = row.action;
        div()
            .id(id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics::SPACE_MD))
            .px(px(metrics::SPACE_MD))
            .children(row.icon.map(|icon| {
                chrome(icon)
                    .size(px(GLYPH))
                    .flex_shrink_0()
                    .text_color(colors.sidebar_text)
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(metrics::SPACE_SM))
                    .min_h(px(ROW))
                    .when(divider, |line| {
                        line.border_b_1().border_color(colors.border)
                    })
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(SharedString::from(row.label)),
                    )
                    .children(trail),
            )
            .when(clickable, |el| {
                el.cursor_pointer()
                    .tab_index(0)
                    .rounded(px(metrics::RADIUS_LG))
                    .focus_visible(move |s| s.bg(hover))
                    .hover(move |s| s.bg(hover))
            })
            .when_some(action, |el, action| {
                el.on_click(cx.listener(move |this, _ev, window, cx| action(this, window, cx)))
            })
    }

    /// เนื้อหาหน้าต่างตั้งค่า: แถบหมวดด้านซ้าย หน้าที่เลือกด้านขวา
    pub(super) fn settings_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let page = self.settings_page;
        let colors = Palette::from(cx);
        let query = self
            .settings_search
            .as_ref()
            .map_or_else(String::new, |search| {
                search.read(cx).value().trim().to_lowercase()
            });

        let mut categories = self.groups(Page::Main);
        if !query.is_empty() {
            // ค้นทั้งชื่อหมวดและชื่อรายการในหน้าย่อย แล้วแสดงหมวดที่ตรง
            let pages = [
                Page::About,
                Page::Appearance,
                Page::Interface,
                Page::Editor,
                Page::Files,
                Page::Hotkeys,
                Page::CorePlugins,
                Page::Plugins,
            ];
            let inside: Vec<String> = pages
                .into_iter()
                .filter(|page| {
                    self.groups(*page).iter().any(|(heading, rows)| {
                        heading
                            .iter()
                            .chain(rows.iter().map(|r| &r.label))
                            .any(|text| text.to_lowercase().contains(&query))
                    })
                })
                .map(|page| self.i18n.t(page.title()).to_owned())
                .collect();
            for (_, rows) in &mut categories {
                rows.retain(|row| {
                    row.label.to_lowercase().contains(&query) || inside.contains(&row.label)
                });
            }
            categories.retain(|(_, rows)| !rows.is_empty());
        }

        // หมวดที่เปิดอยู่ (หน้าย่อยนับเป็นของหมวดแม่)
        let current = self
            .i18n
            .t(page.parent().unwrap_or(page).title())
            .to_owned();
        let mut sidebar = div()
            .id("settings-sidebar")
            .w(px(SIDEBAR))
            .flex_shrink_0()
            .h_full()
            .overflow_y_scroll()
            .bg(colors.surface)
            .p(px(metrics::SPACE_SM))
            .flex()
            .flex_col()
            .gap(px(metrics::SPACE_MD));
        if let Some(search) = &self.settings_search {
            sidebar = sidebar.child(
                Input::new(search).prefix(
                    chrome(AppIcon::Search)
                        .size(px(GLYPH))
                        .text_color(colors.muted),
                ),
            );
        }
        if categories.is_empty() {
            sidebar = sidebar.child(div().text_color(colors.muted).child(SharedString::from(
                self.i18n.t("status.no_matches").to_owned(),
            )));
        }
        for (group_index, (_, rows)) in categories.into_iter().enumerate() {
            let mut list = div().flex().flex_col().flex_shrink_0();
            for (index, mut row) in rows.into_iter().enumerate() {
                let selected = row.label == current;
                // ลูกศรไม่จำเป็นในแถบข้าง
                if matches!(row.trail, Trail::Chevron) {
                    row.trail = Trail::None;
                }
                let id = format!("category-{group_index}-{index}").into();
                list = list.child(
                    self.settings_row(id, row, false, &colors, cx)
                        .rounded(px(metrics::RADIUS_MD))
                        .when(selected, |el| el.bg(colors.selection)),
                );
            }
            sidebar = sidebar.child(list);
        }

        let mut column = div()
            .w_full()
            .max_w(px(COLUMN))
            .flex()
            .flex_col()
            .gap(px(metrics::SPACE_MD))
            .pb(px(metrics::SPACE_MD));
        if page == Page::Log {
            let log = bl1z_core::log::recent(LOG_LINES);
            let lines: Vec<String> = if log.is_empty() {
                vec![self.i18n.t("settings.log_empty").to_owned()]
            } else {
                log.lines().map(str::to_owned).collect()
            };
            column = column.child(
                div()
                    .p(px(metrics::SPACE_MD))
                    .rounded(px(metrics::RADIUS_LG))
                    .bg(colors.surface)
                    .flex()
                    .flex_col()
                    .gap(px(metrics::SPACE_XS))
                    .text_size(px(metrics::FONT_UI))
                    .children(lines.into_iter().map(SharedString::from)),
            );
        }
        for (group_index, (heading, rows)) in self.groups(page).into_iter().enumerate() {
            let count = rows.len();
            let mut card = div()
                .flex()
                .flex_col()
                .rounded(px(metrics::RADIUS_LG))
                .overflow_hidden()
                .bg(colors.surface);
            for (index, row) in rows.into_iter().enumerate() {
                let id = format!("setting-{group_index}-{index}").into();
                card = card.child(self.settings_row(id, row, index + 1 < count, &colors, cx));
            }
            column = column.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .gap(px(metrics::SPACE_XS))
                    .children(heading.map(|heading| {
                        div()
                            .px(px(metrics::SPACE_MD))
                            .text_size(px(metrics::FONT_UI))
                            .text_color(colors.muted)
                            .child(SharedString::from(heading))
                    }))
                    .child(card),
            );
        }

        let mut header = div()
            .h(px(52.))
            .flex_shrink_0()
            .px(px(metrics::SPACE_MD))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics::SPACE_SM));
        if page.parent().is_some() {
            header = header.child(
                self.icon_button(
                    "settings-back",
                    AppIcon::ArrowLeft,
                    self.i18n.t("settings.back").to_owned(),
                    false,
                    &colors,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.settings_back(cx);
                })),
            );
        }
        header = header.child(
            div()
                .text_size(px(18.))
                .child(SharedString::from(self.i18n.t(page.title()).to_owned())),
        );

        div()
            .size_full()
            .flex()
            .flex_row()
            .bg(colors.background)
            .text_color(colors.text)
            .child(sidebar)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(
                        div()
                            .id("settings-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px(px(metrics::SPACE_MD))
                            .child(column),
                    ),
            )
            .into_any_element()
    }
}
