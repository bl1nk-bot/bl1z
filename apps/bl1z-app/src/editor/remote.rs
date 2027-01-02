//! คำสั่งจาก CLI (ผ่าน `bl1z_core::ipc`) แท็บ และการตามดูไฟล์ที่ถูกแก้จากข้างนอก

use super::EditorView;
use bl1z_core::{ipc, state, DocumentStore};
use gpui::{Context, Window};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// รอบตรวจคำขอจาก CLI
const POLL: Duration = Duration::from_millis(100);

type Reply = Result<String, String>;

impl EditorView {
    /// เปิดรับคำสั่งจาก CLI และโหลดไฟล์ที่เปิดอยู่ใหม่เมื่อถูกแก้จากข้างนอก
    pub fn serve_cli(
        &mut self,
        receiver: Option<Receiver<ipc::Incoming>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(root) = self.vault_path() {
            if let Err(error) = state::remember_vault(&root) {
                bl1z_core::log::write(&error);
            }
        }
        self.refresh_files(cx);
        cx.spawn_in(window, async move |this, cx| {
            let mut ticks = 0u32;
            loop {
                cx.background_executor().timer(POLL).await;
                ticks = ticks.wrapping_add(1);
                let alive = this.update_in(cx, |this, window, cx| {
                    if let Some(receiver) = &receiver {
                        while let Ok(request) = receiver.try_recv() {
                            let reply = this.remote(&request.argv, window, cx);
                            let _ = request.reply.send(reply);
                        }
                    }
                    if ticks.is_multiple_of(10) {
                        this.reload_if_changed(window, cx);
                        this.refresh_files(cx);
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn vault_path(&self) -> Option<PathBuf> {
        Path::new(self.settings.workspace.root.as_deref()?)
            .canonicalize()
            .ok()
    }

    /// ไฟล์เปลี่ยนบนดิสก์และในแอปไม่มีงานค้าง = โหลดใหม่ (มีงานค้าง = ตัวบันทึกจะแจ้ง conflict เอง)
    fn reload_if_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dirty {
            return;
        }
        let (Some(root), Some(path)) = (
            self.settings.workspace.root.clone(),
            self.current_path.clone(),
        ) else {
            return;
        };
        let current = DocumentStore::new(root).fingerprint(Path::new(&path));
        if current.is_some() && current != self.saved_fingerprint {
            self.reload_current(window, cx);
        }
    }

    fn reload_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.current_path.clone() else {
            return;
        };
        let table_open = self.table_open;
        self.open_document(Path::new(&path), window, cx);
        if table_open {
            self.toggle_table(window, cx);
        }
    }

    /// บันทึกงานค้างให้เสร็จก่อนเปลี่ยน vault; บันทึกไม่ได้ = ไม่เปลี่ยน
    pub(super) fn switch_vault(
        &mut self,
        vault: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if self.vault_path().as_deref() == Some(vault) {
            return Ok(());
        }
        self.persist_markers();
        // ยังไม่เคยมี vault: ข้อความที่พิมพ์ไว้ตามไปเป็นโน้ตแรกของ vault ใหม่
        let carried = (self.dirty && self.settings.workspace.root.is_none())
            .then(|| self.editor.read(cx).value().to_string());
        if self.dirty && carried.is_none() {
            self.flush(cx);
        }
        if self.dirty && carried.is_none() {
            return Err("the current note has unsaved changes that cannot be saved".into());
        }
        self.settings.workspace.root = Some(vault.to_string_lossy().into_owned());
        // ตารางที่เปิดค้างอ้าง path ของ vault เดิม
        self.settings.workspace.table = None;
        if let Err(error) = state::remember_vault(vault) {
            bl1z_core::log::write(&error);
        }
        self.settings
            .save()
            .map_err(|e| format!("cannot save settings: {e}"))?;
        self.current_path = None;
        self.markers = Default::default();
        self.current_frontmatter = Default::default();
        self.editor
            .update(cx, |state, cx| state.set_value("", window, cx));
        // set_value นับเป็นการแก้ไข ต้องไม่ทำให้บันทึกอะไร
        self.dirty = false;
        self.tabs.clear();
        self.table_open = false;
        self.table_loads.cancel();
        self.view = None;
        self.expanded.clear();
        self.refresh_files(cx);
        if let Some(text) = carried {
            self.editor
                .update(cx, |state, cx| state.set_value(text, window, cx));
            self.dirty = true;
            self.flush(cx);
        }
        Ok(())
    }

    fn open_remote(
        &mut self,
        path: &str,
        newtab: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Reply {
        if super::files::is_table(Path::new(path)) {
            self.open_table(Path::new(path), window, cx);
            window.activate_window();
            return Ok(String::new());
        }
        self.new_tab = newtab;
        self.open_document(Path::new(path), window, cx);
        self.new_tab = false;
        if self.current_path.as_deref() == Some(path) {
            window.activate_window();
            Ok(String::new())
        } else {
            Err(format!("cannot open {path}"))
        }
    }

    fn tab_list(&self, ids: bool) -> String {
        self.tabs
            .iter()
            .enumerate()
            .map(|(index, path)| {
                let active = self.current_path.as_deref() == Some(path.to_string_lossy().as_ref());
                let mark = if active { "*" } else { " " };
                let id = if ids {
                    format!("{index}\t")
                } else {
                    String::new()
                };
                format!("{mark} {id}{}\n", path.display())
            })
            .collect()
    }

    fn save_workspace(&self, name: &str) -> Reply {
        let vault = self.vault_path().ok_or("no vault is open")?;
        let path = bl1z_core::config::config_dir().join("workspaces.json");
        let mut all = state::load(&path)?;
        if !all.is_object() {
            all = json!({});
        }
        all[name] = json!({
            "vault": vault.to_string_lossy(),
            "tabs": self.tabs.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
            "active": self.current_path,
            "table": self.table_open,
        });
        state::save(&path, &all)?;
        Ok(format!("saved {name}\n"))
    }

    fn load_workspace(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) -> Reply {
        let path = bl1z_core::config::config_dir().join("workspaces.json");
        let all = state::load(&path)?;
        let saved = &all[name];
        let vault = saved["vault"]
            .as_str()
            .ok_or_else(|| format!("workspace not found: {name}"))?;
        self.switch_vault(Path::new(vault), window, cx)?;
        let store = DocumentStore::new(vault);
        self.tabs = saved["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .map(PathBuf::from)
            .filter(|p| store.has_file(p))
            .collect();
        if let Some(active) = saved["active"].as_str() {
            if store.has_file(Path::new(active)) {
                self.open_remote(active, true, window, cx)?;
            }
        }
        if saved["table"].as_bool().unwrap_or_default() != self.table_open {
            self.toggle_table(window, cx);
        }
        Ok(format!("loaded {name}\n"))
    }

    fn run_command(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> Reply {
        let action =
            crate::keymap::action_for(id).ok_or_else(|| format!("unknown command {id}"))?;
        // action ส่งตาม focus: ต้อง focus ส่วนที่ถูกวาดอยู่ ไม่งั้นคำสั่งหายเงียบ
        if self.table_open {
            self.table_focus.clone().focus(window, cx);
        } else if self.preview_open {
            self.preview_focus.clone().focus(window, cx);
        } else {
            self.editor.update(cx, |state, cx| state.focus(window, cx));
        }
        window.dispatch_action(action, cx);
        Ok(String::new())
    }

    /// รันคำสั่งหนึ่งรายการจาก CLI
    fn remote(&mut self, argv: &[String], window: &mut Window, cx: &mut Context<Self>) -> Reply {
        let args: Vec<&str> = argv.iter().map(String::as_str).collect();
        let reply = match args.as_slice() {
            ["ping"] => Ok(String::new()),
            ["active"] => match (self.vault_path(), &self.current_path) {
                (Some(vault), Some(path)) => Ok(format!("{}\t{path}", vault.display())),
                _ => Err("no file is active in the app".into()),
            },
            ["open", vault, path, tab] => self
                .switch_vault(Path::new(vault), window, cx)
                .and_then(|()| self.open_remote(path, *tab == "newtab", window, cx)),
            ["reload"] => {
                if self.dirty {
                    self.flush(cx);
                }
                if self.dirty {
                    Err("unsaved changes cannot be saved, not reloading".into())
                } else {
                    self.reload_current(window, cx);
                    if self.table_open {
                        self.load_view(cx);
                    }
                    Ok(String::new())
                }
            }
            ["restart"] => {
                self.persist_markers();
                if self.dirty {
                    self.flush(cx);
                }
                if self.dirty {
                    Err("unsaved changes cannot be saved, not restarting".into())
                } else {
                    crate::themes::restart_soon(cx)
                }
            }
            ["command", id] => self.run_command(id, window, cx),
            ["recovery"] => self.open_recovery(),
            ["screenshot"] => super::screenshot::png_base64(window),
            ["search", query] => {
                self.search_open = true;
                self.search_input
                    .update(cx, |state, cx| state.set_value(*query, window, cx));
                self.run_search(cx);
                Ok(String::new())
            }
            ["insert", text] => {
                if self.current_path.is_none() {
                    Err("no file is active in the app".into())
                } else {
                    self.editor
                        .update(cx, |state, cx| state.insert(*text, window, cx));
                    self.dirty = true;
                    self.schedule_autosave(cx);
                    Ok(String::new())
                }
            }
            ["theme", name] => {
                // CLI บันทึก settings แล้ว โหลดเฉพาะธีมเข้าหน้าต่างนี้
                self.settings.theme = (*name).to_owned();
                crate::themes::apply_named(cx, name, self.settings.is_dark());
                Ok(String::new())
            }
            ["web", url] => {
                cx.open_url(url);
                Ok(String::new())
            }
            ["tabs", ids] => Ok(self.tab_list(*ids == "ids")),
            ["workspace", ids] => Ok(format!(
                "vault  {}\ntable  {}\ntabs\n{}",
                self.settings.workspace.root.as_deref().unwrap_or("-"),
                if self.table_open { "open" } else { "closed" },
                self.tab_list(*ids == "ids"),
            )),
            ["workspace-save", name] => self.save_workspace(name),
            ["workspace-load", name] => self.load_workspace(name, window, cx),
            ["errors", clear] => {
                let out = bl1z_core::log::recent(usize::MAX);
                if *clear == "clear" {
                    bl1z_core::log::clear();
                }
                Ok(out)
            }
            ["console", limit, clear] => {
                let out = bl1z_core::log::recent(limit.parse().unwrap_or(50));
                if *clear == "clear" {
                    bl1z_core::log::clear();
                }
                Ok(out)
            }
            _ => Err(format!("unknown request: {}", args.join(" "))),
        };
        cx.notify();
        reply
    }
}
