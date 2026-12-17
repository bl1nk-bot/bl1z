//! Plugin store management for the bl1z CLI.
//!
//! Store layout: `<store>/<id>/plugin.json` + `<store>/state.json`
//! mapping each plugin id to `{ enabled, path }` (path may point outside
//! the store for `link`ed plugins). Default store: `~/.bl1z/plugins`,
//! overridable with `BL1Z_PLUGINS_DIR`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

mod table;
use serde::{Deserialize, Serialize};

use bl1z::error::{ErrorKind, FormulaError};
use bl1z::load_json_plugin;

/// Sanitize plugin ID: only allow [A-Za-z0-9_-]+ (no path traversal).
fn sanitize_plugin_id(id: &str) -> Result<String, FormulaError> {
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(FormulaError::new(
            ErrorKind::PluginError,
            "E804",
            &format!("รหัสปลั๊กอินไม่ถูกต้อง: `{id}` (อนุญาตเฉพาะ A-Z a-z 0-9 _ -)"),
            None,
        ));
    }
    Ok(id.to_string())
}

#[derive(Serialize, Deserialize)]
struct PluginEntry {
    #[serde(default = "default_true")]
    enabled: bool,
    path: String,
    #[serde(default)]
    managed: bool,
}

fn default_true() -> bool {
    true
}

fn is_managed_install(entry: &PluginEntry, store: &Path, id: &str) -> bool {
    entry.managed && Path::new(&entry.path) == store.join(id).join("plugin.json")
}

fn insert_scanned_plugin(
    state: &mut BTreeMap<String, PluginEntry>,
    id: &str,
    manifest: &Path,
) -> Result<(), FormulaError> {
    let safe_id = sanitize_plugin_id(id)?;
    // Same ownership rule as uninstall (`is_managed_install`): only a manifest
    // living in `<store>/<id>/` is managed; other layouts are tracked unmanaged
    // so uninstall never deletes a directory the id does not own.
    let canonical_layout = manifest
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name == std::ffi::OsStr::new(&safe_id));
    state.entry(safe_id).or_insert(PluginEntry {
        enabled: true,
        path: manifest.display().to_string(),
        managed: canonical_layout,
    });
    Ok(())
}

fn is_transient_store_dir(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with('.'))
}

fn cleanup_staging(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

/// Store root. `BL1Z_PLUGINS_DIR` overrides `~/.bl1z/plugins`.
pub fn store_dir() -> PathBuf {
    if let Ok(d) = std::env::var("BL1Z_PLUGINS_DIR") {
        return PathBuf::from(d);
    }
    // Shortcut: HOME only, no XDG_DATA_HOME. Add XDG when Linux desktop needs it.
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".bl1z").join("plugins")
}

fn state_path() -> PathBuf {
    store_dir().join("state.json")
}

fn load_state() -> Result<BTreeMap<String, PluginEntry>, FormulaError> {
    let p = state_path();
    if !p.exists() {
        return Ok(BTreeMap::new());
    }
    let text = fs::read_to_string(&p).map_err(io_err("อ่าน state.json"))?;
    serde_json::from_str(&text).map_err(|e| {
        FormulaError::new(
            ErrorKind::PluginError,
            "E805",
            &format!("state.json เสีย: {e} (ลบไฟล์ได้เพื่อรีเซ็ต)"),
            None,
        )
    })
}

fn save_state(state: &BTreeMap<String, PluginEntry>) -> Result<(), FormulaError> {
    fs::create_dir_all(store_dir()).map_err(io_err("สร้าง plugin store"))?;
    let text = serde_json::to_string_pretty(state).map_err(|e| {
        FormulaError::new(
            ErrorKind::PluginError,
            "E805",
            &format!("state.json เขียนไม่ได้: {e}"),
            None,
        )
    })?;
    let path = state_path();
    let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));
    if let Err(e) = fs::write(&tmp, text) {
        return Err(io_err("เขียน state.json")(e));
    }
    if let Err(e) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&tmp);
        return Err(io_err("แทนที่ state.json")(e));
    }
    Ok(())
}

fn io_err(what: &str) -> impl Fn(std::io::Error) -> FormulaError + '_ {
    move |e| {
        FormulaError::new(
            ErrorKind::PluginError,
            "E805",
            &format!("{what}: {e}"),
            None,
        )
    }
}

/// Manifest paths of all enabled plugins — used by eval/repl auto-load.
pub fn enabled_plugin_paths() -> Result<Vec<String>, FormulaError> {
    Ok(load_state()?
        .into_iter()
        .filter(|(_, e)| e.enabled)
        .map(|(_, e)| e.path)
        .collect())
}

fn get<'a>(
    state: &'a BTreeMap<String, PluginEntry>,
    id: &str,
) -> Result<&'a PluginEntry, FormulaError> {
    state.get(id).ok_or_else(|| {
        FormulaError::new(
            ErrorKind::PluginError,
            "E806",
            &format!("ไม่มีปลั๊กอิน '{id}' — ดู `bl1z-plugins list`"),
            None,
        )
    })
}

// ── subcommands ───────────────────────────────────────────────────────────

/// Route `bl1z-plugins <subcommand>` to the appropriate handler.
///
/// Subcommands: `install`, `list`, `uninstall`, `enable`, `disable`,
/// `link`, `reload`, `debug`, `fmt`, `fix`. Returns cargo-style exit
/// codes: 0 = success, 1 = error, 2 = usage error.
pub fn run_plugins(args: &[String]) -> std::process::ExitCode {
    let Some(cmd) = args.first() else {
        print!("{PLUGINS_HELP}");
        return std::process::ExitCode::SUCCESS;
    };
    match cmd.as_str() {
        "-h" | "--help" | "help" => {
            print!("{PLUGINS_HELP}");
            std::process::ExitCode::SUCCESS
        }
        "install" => sub_install(&args[1..]),
        "list" => sub_list(&args[1..]),
        "uninstall" => sub_uninstall(&args[1..]),
        "enable" => sub_set_enabled(&args[1..], true),
        "disable" => sub_set_enabled(&args[1..], false),
        "link" => sub_link(&args[1..]),
        "reload" => sub_reload(&args[1..]),
        "debug" => sub_debug(&args[1..]),
        "fmt" => sub_fmt(&args[1..], false),
        "fix" => sub_fmt(&args[1..], true),
        other => {
            eprintln!("error: unknown plugin command `{other}`");
            if let Some(s) = suggest(
                other,
                &[
                    "install",
                    "list",
                    "uninstall",
                    "enable",
                    "disable",
                    "link",
                    "reload",
                    "debug",
                    "fmt",
                    "fix",
                ],
            ) {
                eprintln!("did you mean `{s}`?");
            }
            eprintln!();
            eprintln!("{PLUGINS_HELP}");
            std::process::ExitCode::from(2)
        }
    }
}

fn sub_install(args: &[String]) -> std::process::ExitCode {
    let Some(src) = args.first() else {
        eprintln!("error: missing argument `<SOURCE>`\n\n{INSTALL_HELP}");
        return std::process::ExitCode::from(2);
    };
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{INSTALL_HELP}");
        return std::process::ExitCode::SUCCESS;
    }
    let url = match resolve_source(src) {
        Ok(u) => u,
        Err(msg) => {
            eprintln!("error: {msg}");
            return std::process::ExitCode::from(2);
        }
    };
    // Shortcut: shells out to curl (present on Termux and most Unix). Swap to
    // ureq/reqwest when Windows support or sandboxing matters.
    let tmp = store_dir().join(format!(".download.{}.json", std::process::id()));
    if let Err(e) = fs::create_dir_all(store_dir()) {
        return report(&io_err("สร้าง plugin store")(e));
    }
    let status = Command::new("curl")
        .args(["-fsSL", &url, "-o"])
        .arg(&tmp)
        .status();
    match status {
        Ok(s) if s.success() => {}
        Ok(_) => {
            eprintln!("error: ดาวน์โหลด {url} ไม่สำเร็จ (curl exit non-zero)");
            return std::process::ExitCode::from(1);
        }
        Err(e) => {
            eprintln!("error: เรียก curl ไม่ได้: {e}");
            return std::process::ExitCode::from(1);
        }
    }
    match install_from(&tmp, url.as_str()) {
        Ok(msg) => {
            println!("{msg}");
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::ExitCode::from(1)
        }
    }
}

/// Accepts a URL, `github:user/repo[/subdir]`, or bare `user/repo[/subdir]`.
/// A bare `user/repo` expects `plugin.json` at the repo root; with a subdir
/// it reads `<subdir>/plugin.json` (runner scripts resolve next to it).
/// Security: only HTTPS URLs allowed (no file://, no http://); GitHub shorthands
/// resolve to raw.githubusercontent.com over HTTPS.
fn resolve_source(src: &str) -> Result<String, String> {
    if src.starts_with("file://") {
        return Err(format!("source `{src}`: โพรโทคอล file:// ห้ามใช้ (security)"));
    }
    if src.starts_with("http://") {
        return Err(format!(
            "source `{src}`: โพรโทคอล http:// ห้ามใช้ — ใช้ https://"
        ));
    }
    if src.starts_with("https://") {
        return Ok(src.to_string());
    }
    let repo = src.strip_prefix("github:").unwrap_or(src);
    let parts: Vec<&str> = repo.split('/').collect();
    if parts.len() < 2 || parts[0].is_empty() || parts[1].is_empty() {
        return Err(format!(
            "source `{src}` ไม่ใช่ URL หรือ GitHub repo (user/repo[/subdir])"
        ));
    }
    if Path::new(src).exists() {
        return Err(format!(
            "`{src}` เป็นไฟล์ในเครื่อง — ใช้ `bl1z-plugins link` แทน"
        ));
    }
    let sub = if parts.len() > 2 {
        format!("/{}", parts[2..].join("/"))
    } else {
        String::new()
    };
    Ok(format!(
        "https://raw.githubusercontent.com/{}/{}/HEAD{sub}/plugin.json",
        parts[0], parts[1]
    ))
}

fn install_from(manifest_path: &Path, source: &str) -> Result<String, FormulaError> {
    let plugin = load_json_plugin(manifest_path.to_str().expect("path"))?;
    let store = store_dir();
    let dest_dir = store.join(sanitize_plugin_id(&plugin.id)?);
    let state = load_state()?;
    fs::create_dir_all(&store).map_err(io_err("สร้าง plugin store"))?;
    let nonce = format!(
        "{}.{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let staging_dir = store.join(format!(".{}.install.{nonce}", plugin.id));
    fs::create_dir(&staging_dir).map_err(io_err("สร้าง staging plugin dir"))?;

    let staged = (|| {
        // script อยู่โฟลเดอร์เดียวกับ plugin.json — ตัด '/plugin.json' ออก
        let base = source.trim_end_matches('/');
        let dir = base.strip_suffix("/plugin.json").unwrap_or(base);
        let files = plugin
            .files
            .iter()
            .chain((!plugin.script.is_empty()).then_some(&plugin.script));
        for file in files {
            if file.contains("..") || file.starts_with('/') {
                return Err(FormulaError::new(
                    ErrorKind::PluginError,
                    "E805",
                    &format!("เส้นทางไฟล์ปลั๊กอินไม่ถูกต้อง: `{file}`"),
                    None,
                ));
            }
            let file_dest = staging_dir.join(file);
            if !file_dest.starts_with(&staging_dir) {
                return Err(FormulaError::new(
                    ErrorKind::PluginError,
                    "E805",
                    &format!("เส้นทางไฟล์ปลั๊กอินอยู่นอกปลั๊กอิน: `{file}`"),
                    None,
                ));
            }
            if let Some(parent) = file_dest.parent()
                && let Err(e) = fs::create_dir_all(parent)
            {
                return Err(io_err("สร้างโฟลเดอร์ไฟล์ปลั๊กอิน")(
                    e,
                ));
            }
            let url = format!("{dir}/{file}");
            let ok = Command::new("curl")
                .args(["-fsSL", &url, "-o"])
                .arg(&file_dest)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !ok {
                return Err(FormulaError::new(
                    ErrorKind::PluginError,
                    "E803",
                    &format!("ดาวน์โหลดไฟล์ปลั๊กอิน '{url}' ไม่สำเร็จ"),
                    None,
                ));
            }
        }
        fs::copy(manifest_path, staging_dir.join("plugin.json"))
            .map_err(io_err("คัดลอก plugin.json"))?;
        Ok(())
    })();
    if let Err(e) = staged {
        cleanup_staging(&staging_dir);
        return Err(e);
    }

    let backup_dir = store.join(format!(".{}.backup.{nonce}", plugin.id));
    let had_existing = dest_dir.exists();
    if had_existing && let Err(e) = fs::rename(&dest_dir, &backup_dir) {
        cleanup_staging(&staging_dir);
        return Err(io_err("ย้ายปลั๊กอินเดิม")(
            e,
        ));
    }
    if let Err(e) = fs::rename(&staging_dir, &dest_dir) {
        if had_existing {
            let _ = fs::rename(&backup_dir, &dest_dir);
        }
        cleanup_staging(&staging_dir);
        return Err(io_err("ติดตั้งปลั๊กอิน")(e));
    }

    let mut state = state;
    state.insert(
        plugin.id.clone(),
        PluginEntry {
            enabled: true,
            path: dest_dir.join("plugin.json").display().to_string(),
            managed: true,
        },
    );
    if let Err(e) = save_state(&state) {
        let _ = fs::remove_dir_all(&dest_dir);
        if had_existing {
            let _ = fs::rename(&backup_dir, &dest_dir);
        }
        return Err(e);
    }
    if had_existing {
        let _ = fs::remove_dir_all(&backup_dir);
    }
    let _ = fs::remove_file(manifest_path);
    Ok(format!(
        "Installed {} v{} (id={}) จาก {source}",
        plugin.name, plugin.version, plugin.id
    ))
}

fn sub_list(args: &[String]) -> std::process::ExitCode {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{LIST_HELP}");
        return std::process::ExitCode::SUCCESS;
    }
    let markdown = args.iter().any(|a| a == "--markdown");
    let state = match load_state() {
        Ok(s) => s,
        Err(e) => return report(&e),
    };
    if state.is_empty() {
        println!(
            "ยังไม่มีปลั๊กอิน — `bl1z-plugins install <url|user/repo>` หรือ `bl1z-plugins link <path>`"
        );
        return std::process::ExitCode::SUCCESS;
    }
    let schema = table::TableSchema {
        left_pad: 1,
        right_pad: 1,
        columns: vec![
            table::ColumnSpec {
                title: "ID",
                max_width: 20,
                align: table::Align::Left,
                color: Some(table::Color::BoldWhite),
            },
            table::ColumnSpec {
                title: "NAME",
                max_width: 24,
                align: table::Align::Left,
                color: Some(table::Color::BoldWhite),
            },
            table::ColumnSpec {
                title: "SOURCE",
                max_width: 12,
                align: table::Align::Left,
                color: Some(table::Color::BoldWhite),
            },
            table::ColumnSpec {
                title: "STATUS",
                max_width: 10,
                align: table::Align::Left,
                color: Some(table::Color::BoldWhite),
            },
            table::ColumnSpec {
                title: "VERSION",
                max_width: 10,
                align: table::Align::Left,
                color: Some(table::Color::BoldWhite),
            },
        ],
    };
    let renderer = table::TableRenderer::new(schema);
    let rows: Vec<table::Row> = state
        .iter()
        .map(|(id, entry)| {
            let (name, version, author) = match load_json_plugin(&entry.path) {
                Ok(p) => (p.name, p.version, p.author),
                Err(_) => ("?".to_string(), "?".to_string(), String::new()),
            };
            let status = if entry.enabled { "enabled" } else { "disabled" };
            // official = ของ bl1z team; dev = ชื่อใน manifest; ไร้ชื่อ = local
            let official =
                author.eq_ignore_ascii_case("bl1z team") || author.eq_ignore_ascii_case("bl1z");
            let source = if official {
                "official".to_string()
            } else if !author.is_empty() {
                author
            } else {
                "local".to_string()
            };
            table::Row::new(vec![
                table::Cell::colored(id, table::Color::Cyan),
                table::Cell::new(name),
                table::Cell::colored(
                    source,
                    if official {
                        table::Color::BoldGreen
                    } else {
                        table::Color::Reset
                    },
                ),
                table::Cell::colored(
                    status,
                    if entry.enabled {
                        table::Color::BoldGreen
                    } else {
                        table::Color::BoldRed
                    },
                ),
                table::Cell::new(version),
            ])
        })
        .collect();
    if markdown {
        println!("{}", renderer.render_markdown(&rows));
    } else {
        println!("{}", renderer.render(&rows));
        println!("\nstore: {}", store_dir().display());
    }
    std::process::ExitCode::SUCCESS
}

fn sub_uninstall(args: &[String]) -> std::process::ExitCode {
    let Some(id) = args.first() else {
        eprintln!("error: missing argument `<ID>`\n\n{UNINSTALL_HELP}");
        return std::process::ExitCode::from(2);
    };
    let mut state = match load_state() {
        Ok(s) => s,
        Err(e) => return report(&e),
    };
    let Some(entry) = state.get(id) else {
        eprintln!("error: ไม่มีปลั๊กอิน '{id}'");
        return std::process::ExitCode::from(1);
    };
    // ลบเฉพาะ path ที่ install จัดการเอง — linked path ไม่แตะ แม้อยู่ใต้ store
    let store = store_dir();
    let is_managed = is_managed_install(entry, &store, id);
    state.remove(id);
    if let Err(e) = save_state(&state) {
        return report(&e);
    }
    if is_managed && let Err(e) = fs::remove_dir_all(store.join(id)) {
        return report(&io_err("ลบโฟลเดอร์ปลั๊กอิน")(
            e,
        ));
    }
    println!("Uninstalled {id}");
    std::process::ExitCode::SUCCESS
}

fn sub_set_enabled(args: &[String], enabled: bool) -> std::process::ExitCode {
    let verb = if enabled { "Enabled" } else { "Disabled" };
    let Some(id) = args.first() else {
        eprintln!("error: missing argument `<ID>`");
        return std::process::ExitCode::from(2);
    };
    let mut state = match load_state() {
        Ok(s) => s,
        Err(e) => return report(&e),
    };
    let entry = match get(&state, id) {
        Ok(e) => e,
        Err(e) => return report(&e),
    };
    let _ = entry; // borrow ends here
    if let Some(e) = state.get_mut(id) {
        e.enabled = enabled;
    }
    match save_state(&state) {
        Ok(()) => {
            println!("{verb} {id}");
            std::process::ExitCode::SUCCESS
        }
        Err(e) => report(&e),
    }
}

fn sub_link(args: &[String]) -> std::process::ExitCode {
    let Some(path) = args.first() else {
        eprintln!("error: missing argument `<PATH>`\n\n{LINK_HELP}");
        return std::process::ExitCode::from(2);
    };
    let abs = match fs::canonicalize(path) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {path}: {e}");
            return std::process::ExitCode::from(1);
        }
    };
    let manifest = if abs.is_dir() {
        abs.join("plugin.json")
    } else {
        abs.clone()
    };
    let plugin = match load_json_plugin(manifest.to_str().expect("path")) {
        Ok(p) => p,
        Err(e) => return report(&e),
    };
    // security: validate plugin ID (no path traversal)
    let safe_id = match sanitize_plugin_id(&plugin.id) {
        Ok(id) => id,
        Err(e) => return report(&e),
    };
    let mut state = match load_state() {
        Ok(s) => s,
        Err(e) => return report(&e),
    };
    state.insert(
        safe_id.clone(),
        PluginEntry {
            enabled: true,
            path: manifest.display().to_string(),
            managed: false,
        },
    );
    match save_state(&state) {
        Ok(()) => {
            println!(
                "Linked {} v{} (id={}) ← {}",
                plugin.name,
                plugin.version,
                safe_id,
                manifest.display()
            );
            std::process::ExitCode::SUCCESS
        }
        Err(e) => report(&e),
    }
}

fn sub_reload(args: &[String]) -> std::process::ExitCode {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{RELOAD_HELP}");
        return std::process::ExitCode::SUCCESS;
    }
    let mut state = match load_state() {
        Ok(s) => s,
        Err(e) => return report(&e),
    };
    // รับ plugin ที่อยู่ใน store แต่ยังไม่ลง state
    let mut scan_broken = 0;
    if let Ok(entries) = fs::read_dir(store_dir()) {
        for dir in entries.flatten() {
            if is_transient_store_dir(&dir.path()) {
                continue;
            }
            let manifest = dir.path().join("plugin.json");
            if manifest.is_file() {
                match load_json_plugin(manifest.to_str().expect("path")) {
                    Ok(p) => {
                        if let Err(e) = insert_scanned_plugin(&mut state, &p.id, &manifest) {
                            eprintln!("  scan: {} BROKEN: {e}", manifest.display());
                            scan_broken += 1;
                        }
                    }
                    Err(e) => {
                        eprintln!("  scan: {} BROKEN: {e}", manifest.display());
                        scan_broken += 1;
                    }
                }
            }
        }
    }
    if let Err(e) = save_state(&state) {
        return report(&e);
    }
    let (mut ok, mut broken) = (0, 0);
    for (id, entry) in &state {
        match load_json_plugin(&entry.path) {
            Ok(p) => {
                let status = if entry.enabled { "enabled" } else { "disabled" };
                println!("  {id:<20} v{:<10} {status}  {}", p.version, p.name);
                ok += 1;
            }
            Err(e) => {
                println!("  {id:<20} BROKEN: {e}");
                broken += 1;
            }
        }
    }
    println!("Reloaded: {ok} ok, {broken} broken, {scan_broken} scan-broken");
    if broken > 0 || scan_broken > 0 {
        std::process::ExitCode::from(1)
    } else {
        std::process::ExitCode::SUCCESS
    }
}

fn sub_debug(args: &[String]) -> std::process::ExitCode {
    let Some(id) = args.first() else {
        eprintln!("error: missing argument `<ID>`\n\n{DEBUG_HELP}");
        return std::process::ExitCode::from(2);
    };
    let state = match load_state() {
        Ok(s) => s,
        Err(e) => return report(&e),
    };
    let entry = match get(&state, id) {
        Ok(e) => e,
        Err(e) => return report(&e),
    };
    println!("id:        {id}");
    println!("path:      {}", entry.path);
    println!("enabled:   {}", entry.enabled);
    match load_json_plugin(&entry.path) {
        Ok(p) => {
            println!("name:      {}", p.name);
            println!("version:   {}", p.version);
            println!("description: {}", p.description);
            println!("author:    {}", p.author);
        }
        Err(e) => {
            eprintln!("LOAD ERROR: {e}");
            return std::process::ExitCode::from(1);
        }
    }
    std::process::ExitCode::SUCCESS
}

/// fmt = pretty-print; fix = fill defaults (id/description/author) + pretty.
fn sub_fmt(args: &[String], fix: bool) -> std::process::ExitCode {
    let verb = if fix { "Fixed" } else { "Formatted" };
    let targets: Vec<PathBuf> = if args.is_empty() {
        match load_state() {
            Ok(s) => s.into_values().map(|e| PathBuf::from(e.path)).collect(),
            Err(e) => return report(&e),
        }
    } else {
        args.iter().map(PathBuf::from).collect()
    };
    let mut all_ok = true;
    for path in targets {
        match format_manifest(&path, fix) {
            Ok(()) => println!("{verb} {}", path.display()),
            Err(e) => {
                eprintln!("error: {}: {e}", path.display());
                all_ok = false;
            }
        }
    }
    if all_ok {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::from(1)
    }
}

fn format_manifest(path: &Path, fix: bool) -> Result<(), FormulaError> {
    let original = fs::read_to_string(path).map_err(io_err("อ่าน manifest"))?;
    let mut value: serde_json::Value = serde_json::from_str(&original).map_err(|e| {
        FormulaError::new(
            ErrorKind::PluginError,
            "E802",
            &format!("JSON ไม่ถูกต้อง: {e}"),
            None,
        )
    })?;
    if fix && let serde_json::Value::Object(m) = &mut value {
        if m.get("id").is_none()
            && let Some(name) = m.get("name").and_then(|n| n.as_str())
        {
            let id = sanitize_plugin_id(name)?;
            m.insert("id".into(), serde_json::Value::String(id));
        }
        m.entry(String::from("description"))
            .or_insert(serde_json::Value::String(String::new()));
        m.entry(String::from("author"))
            .or_insert(serde_json::Value::String(String::new()));
    }
    let pretty = serde_json::to_string_pretty(&value).map_err(|e| {
        FormulaError::new(
            ErrorKind::PluginError,
            "E802",
            &format!("serialize ไม่ได้: {e}"),
            None,
        )
    })?;
    // validate ที่ไฟล์ชั่วคราวก่อน แล้วค่อย rename ทับ (atomic, กันข้อมูลหาย)
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, format!("{pretty}\n")).map_err(io_err("เขียน manifest ชั่วคราว"))?;
    if let Err(e) = load_json_plugin(tmp.to_str().expect("path")) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    fs::rename(&tmp, path).map_err(io_err("แทนที่ manifest"))?;
    let _ = original;
    Ok(())
}

fn report(e: &FormulaError) -> std::process::ExitCode {
    eprintln!("error: {e}");
    std::process::ExitCode::from(1)
}

// ── help texts ────────────────────────────────────────────────────────────

const PLUGINS_HELP: &str = "\
Manage bl1z-plugins

USAGE:
    bl1z-plugins <COMMAND>

COMMANDS:
    install    Install a plugin from a URL or GitHub repo (user/repo)
    list       List installed plugins
    uninstall  Remove an installed plugin
    enable     Enable a plugin
    disable    Disable a plugin
    link       Link a local plugin.json file or directory
    reload     Re-scan the plugin store and validate all manifests
    debug      Show details of an installed plugin
    fmt        Pretty-print plugin.json manifests
    fix        Fill missing defaults and re-validate manifests
    help       Print this message or the help of the given subcommand(s)

OPTIONS:
    -h, --help    Print help

Store: ~/.bl1z/plugins (override with BL1Z_PLUGINS_DIR)
";

const INSTALL_HELP: &str = "\
Install a plugin from a URL or GitHub repo

USAGE:
    bl1z-plugins install <SOURCE>

ARGS:
    <SOURCE>    URL ของ plugin.json, หรือ GitHub: user/repo[/subdir]
                (subdir = โฟลเดอร์ปลั๊กอินใน repo ที่มี plugin.json)

EXAMPLES:
    bl1z-plugins install https://example.com/plugin.json
    bl1z-plugins install github:bl1nk-bot/bl1z
    bl1z-plugins install bl1nk42/bl1z-plugins/math_extra
";

const LIST_HELP: &str = "\
List installed plugins

USAGE:
    bl1z-plugins list [OPTIONS]

OPTIONS:
    -h, --help       Print help
    --markdown       Output a GitHub-style markdown table (no ANSI colors)
";

const UNINSTALL_HELP: &str = "\
Remove an installed plugin

USAGE:
    bl1z-plugins uninstall <ID>

ARGS:
    <ID>    Plugin id (see `bl1z-plugins list`)
";

const LINK_HELP: &str = "\
Link a local plugin.json file or directory (no copy)

USAGE:
    bl1z-plugins link <PATH>

ARGS:
    <PATH>    Path to plugin.json or a directory containing plugin.json
";

const RELOAD_HELP: &str = "\
Re-scan the plugin store and validate all manifests

USAGE:
    bl1z-plugins reload [OPTIONS]

OPTIONS:
    -h, --help    Print help
";

const DEBUG_HELP: &str = "\
Show details of an installed plugin

USAGE:
    bl1z-plugins debug <ID>

ARGS:
    <ID>    Plugin id (see `bl1z-plugins list`)
";

/// Levenshtein distance สำหรับ "did you mean?" (คัดลอกจาก bl1z CLI; bl1z ไม่ export)
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j + 1] + 1)
                .min(cur[j] + 1)
                .min(prev[j] + usize::from(ca != cb));
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// คำสั่งที่ใกล้ที่สุดภายในระยะ 2
fn suggest(cmd: &str, known: &[&'static str]) -> Option<&'static str> {
    let mut best: Option<(&str, usize)> = None;
    for k in known {
        let d = edit_distance(cmd, k);
        if d <= 2 && best.is_none_or(|(_, bd)| d < bd) {
            best = Some((k, d));
        }
    }
    best.map(|(k, _)| k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transient_directories_are_not_plugins() {
        assert!(is_transient_store_dir(Path::new(".demo.install.1")));
        assert!(is_transient_store_dir(Path::new(".demo.backup.1")));
        assert!(!is_transient_store_dir(Path::new("demo")));
    }

    #[test]
    fn linked_entries_are_never_managed_installs() {
        let store = Path::new("/tmp/bl1z-store");
        let path = store.join("demo").join("plugin.json");
        let managed = PluginEntry {
            enabled: true,
            path: path.display().to_string(),
            managed: true,
        };
        assert!(is_managed_install(&managed, store, "demo"));
        let linked = PluginEntry {
            managed: false,
            ..managed
        };
        assert!(!is_managed_install(&linked, store, "demo"));
    }

    #[test]
    fn scanned_plugin_ids_are_sanitized_and_marked_managed() {
        let mut state = BTreeMap::new();
        let manifest = Path::new("/tmp/bl1z-store/demo/plugin.json");

        insert_scanned_plugin(&mut state, "demo", manifest).unwrap();

        let entry = state.get("demo").unwrap();
        assert!(entry.managed);
        assert_eq!(entry.path, manifest.display().to_string());
    }

    #[test]
    fn scanned_manifest_in_mismatched_directory_is_not_managed() {
        let mut state = BTreeMap::new();
        let manifest = Path::new("/tmp/bl1z-store/other-dir/plugin.json");

        insert_scanned_plugin(&mut state, "demo", manifest).unwrap();

        let entry = state.get("demo").unwrap();
        assert!(!entry.managed);
        assert!(!is_managed_install(
            entry,
            Path::new("/tmp/bl1z-store"),
            "demo"
        ));
    }

    #[test]
    fn invalid_scanned_plugin_id_is_not_inserted() {
        let mut state = BTreeMap::new();
        let manifest = Path::new("/tmp/bl1z-store/demo/plugin.json");

        let err = insert_scanned_plugin(&mut state, "../outside", manifest).unwrap_err();

        assert_eq!(err.code, "E804");
        assert!(state.is_empty());
    }

    #[test]
    fn cleanup_staging_removes_manifest() {
        let path = std::env::temp_dir().join(format!(".bl1z-staging-test-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("plugin.json"), "{}").unwrap();
        cleanup_staging(&path);
        assert!(!path.exists());
    }
}
