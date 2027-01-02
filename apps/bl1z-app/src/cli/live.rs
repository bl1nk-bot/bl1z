//! คำสั่งที่ต้องใช้แอปที่เปิดอยู่ คุยผ่าน [`bl1z_core::ipc`]

use super::commands::{commands, line, Args, Command, Error, Result as CommandResult};
use super::extras::unavailable;
use bl1z_core::ipc;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

commands! {
    "open", "file= path= newtab", "Open a file in the app", |a| open(a, &a.target()?, a.flag("newtab")).map(|()| String::new());
    "daily", "paneType=", "Open today's daily note", daily;
    "search:open", "query=", "Open the search view", |a| app(&["search", a.get("query").unwrap_or_default()]);
    "template:insert", "name=", "Insert a template into the active file", template_insert;
    "command", "id=", "Run an app command", |a| app(&["command", a.need("id")?]);
    "reload", "", "Reload the app window", |_| app(&["reload"]);
    "restart", "", "Restart the app", |_| app(&["restart"]);
    "vault:open", "name=", "Switch vault (TUI)", |_| Err(Error::Usage("vault:open works in the TUI; use vault=<name> here".into()));
    "web", "url= newtab", "Open a URL in the web browser", web;
    "tabs", "ids", "List open tabs", |a| app(&["tabs", if a.flag("ids") { "ids" } else { "" }]);
    "tab:open", "group= file= view=", "Open a new tab", tab_open;
    "workspace", "ids", "Show the workspace tree", |a| app(&["workspace", if a.flag("ids") { "ids" } else { "" }]);
    "workspaces", "total", "List saved workspaces", workspaces;
    "workspace:save", "name=", "Save the layout", |a| app(&["workspace-save", a.get("name").unwrap_or("default")]);
    "workspace:load", "name=", "Load a saved layout", |a| app(&["workspace-load", a.need("name")?]);
    "workspace:delete", "name=", "Delete a saved layout", workspace_delete;
    "devtools", "", "Toggle developer tools (coming soon)", |_| no_web_engine();
    "dev:debug", "on off", "Attach a debugger (coming soon)", |_| no_web_engine();
    "dev:cdp", "method= params=", "Run a DevTools protocol method (coming soon)", |_| no_web_engine();
    "dev:errors", "clear", "Show captured errors", |a| app(&["errors", if a.flag("clear") { "clear" } else { "" }]);
    "dev:screenshot", "path=", "Take a screenshot (PNG)", screenshot;
    "dev:console", "limit= level= clear", "Show log messages", console;
    "dev:css", "selector= prop=", "Inspect CSS (coming soon)", |_| no_web_engine();
    "dev:dom", "selector= attr= css= total text inner all", "Query the DOM (coming soon)", |_| no_web_engine();
    "dev:mobile", "on off", "Emulate a mobile device (coming soon)", |_| no_web_engine();
}

fn no_web_engine() -> CommandResult {
    unavailable("the app is native (GPUI): it has no Electron, DOM, CSS or JavaScript")
}

/// มีจอให้เปิดหน้าต่างได้หรือไม่ (`BL1Z_NO_LAUNCH` ปิดการเปิดแอปอัตโนมัติ)
fn can_launch() -> bool {
    cfg!(all(feature = "desktop", unix))
        && std::env::var_os("BL1Z_NO_LAUNCH").is_none()
        && (cfg!(target_os = "macos")
            || std::env::var_os("DISPLAY").is_some()
            || std::env::var_os("WAYLAND_DISPLAY").is_some())
}

fn running() -> bool {
    matches!(ipc::request(&["ping".to_owned()]), Ok(Some(Ok(_))))
}

/// แอปที่โปรเซสนี้เปิดไว้ — ยังเริ่มไม่เสร็จก็ต้องไม่เปิดซ้ำ
static STARTED: Mutex<Option<Child>> = Mutex::new(None);

fn spawn_app() -> std::io::Result<()> {
    let mut started = STARTED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(child) = started.as_mut() {
        if child.try_wait()?.is_none() {
            return Ok(());
        }
    }
    *started = Some(
        std::process::Command::new(std::env::current_exe()?)
            .arg("--gui")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    );
    Ok(())
}

/// เปิดแอปเมื่อยังไม่เปิดและเปิดได้ โดยไม่รอ
pub fn launch_in_background() {
    if can_launch() && !running() {
        if let Err(error) = spawn_app() {
            eprintln!("warning: cannot start the app: {error}");
        }
    }
}

fn send(argv: &[&str]) -> super::commands::Result<Option<String>> {
    let argv: Vec<String> = argv.iter().map(|s| (*s).to_owned()).collect();
    match ipc::request(&argv).map_err(Error::Failed)? {
        None => Ok(None),
        Some(Ok(out)) => Ok(Some(out)),
        Some(Err(error)) => Err(Error::Failed(error)),
    }
}

/// ส่งคำสั่งให้แอป เปิดแอปก่อนเมื่อยังไม่เปิด
fn app(argv: &[&str]) -> CommandResult {
    if let Some(out) = send(argv)? {
        return Ok(out);
    }
    if can_launch() {
        spawn_app().map_err(|e| Error::Failed(format!("cannot start the app: {e}")))?;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(200));
            if running() {
                if let Some(out) = send(argv)? {
                    return Ok(out);
                }
            }
        }
    }
    Err(Error::Failed(if cfg!(unix) {
        "the bl1z app is not running and cannot be started here".into()
    } else {
        "coming soon: controlling the app on this system".into()
    }))
}

/// แจ้งแอปที่เปิดอยู่ ไม่เปิดแอปใหม่
pub fn notify(argv: &[&str]) -> super::commands::Result<()> {
    send(argv).map(drop)
}

/// ไฟล์ที่ใช้งานอยู่ในแอป ต้องอยู่ใน vault `root`
pub fn active_file(root: &Path) -> super::commands::Result<PathBuf> {
    let need = || Error::Usage("specify file= or path= (no file is active in the app)".into());
    let reply = send(&["active"])?.ok_or_else(need)?;
    let (vault, path) = reply.split_once('\t').ok_or_else(need)?;
    if Path::new(vault).canonicalize().ok().as_deref() != Some(root) {
        return Err(Error::Failed(format!(
            "the app's active file is in another vault: {vault}"
        )));
    }
    Ok(PathBuf::from(path))
}

/// เปิดไฟล์ของ vault นี้ในแอป
pub fn open(a: &Args, path: &Path, newtab: bool) -> super::commands::Result<()> {
    if !a.store.has_file(path) {
        return Err(Error::Failed(format!("file not found: {}", path.display())));
    }
    app(&[
        "open",
        &a.root.to_string_lossy(),
        &path.to_string_lossy(),
        if newtab { "newtab" } else { "" },
    ])
    .map(drop)
}

fn daily(a: &Args) -> CommandResult {
    let path = bl1z_core::notes::daily_path();
    super::commands::daily(a)?;
    match a.get("paneType") {
        None | Some("tab") => {}
        Some("split" | "window") => {
            return unavailable("split and window panes (the app has tabs)")
        }
        Some(other) => return Err(Error::Usage(format!("unknown paneType `{other}`"))),
    }
    open(a, &path, a.get("paneType") == Some("tab"))?;
    Ok(line(path.display()))
}

fn template_insert(a: &Args) -> CommandResult {
    let name = a.need("name")?;
    let file = if name.ends_with(".md") {
        name.to_owned()
    } else {
        format!("{name}.md")
    };
    let path = Path::new(bl1z_core::notes::TEMPLATE_DIR).join(file);
    let body = a
        .store
        .read_text(&path)
        .map_err(|e| Error::Failed(e.to_string()))?;
    let active = active_file(&a.root)?;
    let title = active.file_stem().unwrap_or_default().to_string_lossy();
    app(&["insert", &bl1z_core::notes::render_template(&body, &title)])
}

fn web(a: &Args) -> CommandResult {
    let url = a.need("url")?;
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(Error::Usage(
            "url= must start with http:// or https://".into(),
        ));
    }
    app(&["web", url])
}

fn tab_open(a: &Args) -> CommandResult {
    if a.get("group").is_some() || a.get("view").is_some() {
        return unavailable("tab groups and view types");
    }
    let file = a.need("file")?;
    open(a, Path::new(file), true)?;
    Ok(String::new())
}

fn workspaces_path() -> PathBuf {
    bl1z_core::config::config_dir().join("workspaces.json")
}

fn load_workspaces() -> super::commands::Result<serde_json::Map<String, serde_json::Value>> {
    Ok(bl1z_core::state::load(&workspaces_path())
        .map_err(Error::Failed)?
        .as_object()
        .cloned()
        .unwrap_or_default())
}

fn workspaces(a: &Args) -> CommandResult {
    Ok(a.list(load_workspaces()?.keys().cloned().collect::<Vec<_>>()))
}

fn workspace_delete(a: &Args) -> CommandResult {
    let name = a.need("name")?;
    let mut all = load_workspaces()?;
    if all.remove(name).is_none() {
        return Err(Error::Failed(format!("workspace not found: {name}")));
    }
    bl1z_core::state::save(&workspaces_path(), &all.into()).map_err(Error::Failed)?;
    Ok(line(name))
}

fn console(a: &Args) -> CommandResult {
    if a.get("level").is_some() {
        return unavailable("log levels");
    }
    let limit = a.get("limit").unwrap_or("50");
    limit
        .parse::<usize>()
        .map_err(|_| Error::Usage("limit= must be a number".into()))?;
    app(&["console", limit, if a.flag("clear") { "clear" } else { "" }])
}

/// เปิดไฟล์ในแอปแล้วแสดงหน้าการกู้คืน
pub fn recovery(a: &Args, path: &Path) -> super::commands::Result<()> {
    open(a, path, false)?;
    app(&["recovery"]).map(drop)
}

fn screenshot(a: &Args) -> CommandResult {
    use base64::Engine;
    let encoded = app(&["screenshot"])?;
    let Some(path) = a.get("path") else {
        return Ok(line(encoded));
    };
    let png = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|e| Error::Failed(e.to_string()))?;
    bl1z_core::atomic_file::replace(Path::new(path), &png)
        .map_err(|e| Error::Failed(format!("cannot write {path}: {e}")))?;
    Ok(line(path))
}
