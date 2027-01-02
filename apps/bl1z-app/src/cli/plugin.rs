//! คำสั่ง `bl1z plugin ...` จัดการร้านปลั๊กอิน (ข้อมูลและการติดตั้งอยู่ในไลบรารี `plugin`)

use bl1z::error::FormulaError;
use bl1z::load_json_plugin;
use plugin::formula::manifest_in;
use plugin::formula::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

mod table;

/// Route `bl1z plugin <subcommand>` to the appropriate handler.
///
/// Subcommands: `install`, `list`, `uninstall`, `enable`, `disable`,
/// `link`, `reload`, `debug`, `fmt`, `fix`. Returns cargo-style exit
/// codes: 0 = success, 1 = error, 2 = usage error.
pub fn run(args: &[String]) -> std::process::ExitCode {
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
    // ponytail: shelling out to curl (present on Termux/most Unix); swap to
    // ureq/reqwest when Windows support or sandboxing matters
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
/// A bare `user/repo` expects `plugin.yaml` at the repo root; with a subdir
/// it reads `<subdir>/plugin.yaml` (runner scripts resolve next to it).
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
        return Err(format!("`{src}` เป็นไฟล์ในเครื่อง — ใช้ `bl1z plugin link` แทน"));
    }
    let sub = if parts.len() > 2 {
        format!("/{}", parts[2..].join("/"))
    } else {
        String::new()
    };
    Ok(format!(
        "https://raw.githubusercontent.com/{}/{}/HEAD{sub}/plugin.yaml",
        parts[0], parts[1]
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
            "ยังไม่มีปลั๊กอิน — `bl1z plugin install <url|user/repo>` หรือ `bl1z plugin link <path>`"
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
                color: Some(table::Color::BoldWhite),
            },
            table::ColumnSpec {
                title: "NAME",
                max_width: 24,
                color: Some(table::Color::BoldWhite),
            },
            table::ColumnSpec {
                title: "SOURCE",
                max_width: 12,
                color: Some(table::Color::BoldWhite),
            },
            table::ColumnSpec {
                title: "STATUS",
                max_width: 10,
                color: Some(table::Color::BoldWhite),
            },
            table::ColumnSpec {
                title: "VERSION",
                max_width: 10,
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
    if is_managed {
        if let Err(e) = fs::remove_dir_all(store.join(id)) {
            return report(&io_err("ลบโฟลเดอร์ปลั๊กอิน")(
                e,
            ));
        }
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
        manifest_in(&abs)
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
            let manifest = manifest_in(&dir.path());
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

fn report(e: &FormulaError) -> std::process::ExitCode {
    eprintln!("error: {e}");
    std::process::ExitCode::from(1)
}

// ── help texts ────────────────────────────────────────────────────────────

const PLUGINS_HELP: &str = "\
Manage bl1z plugin

USAGE:
    bl1z plugin <COMMAND>

COMMANDS:
    install    Install a plugin from a URL or GitHub repo (user/repo)
    list       List installed plugins
    uninstall  Remove an installed plugin
    enable     Enable a plugin
    disable    Disable a plugin
    link       Link a local plugin.yaml file or directory
    reload     Re-scan the plugin store and validate all manifests
    debug      Show details of an installed plugin
    fmt        Pretty-print plugin.yaml manifests
    fix        Fill missing defaults and re-validate manifests
    help       Print this message or the help of the given subcommand(s)

OPTIONS:
    -h, --help    Print help

Store: ~/.bl1z/plugins (override with BL1Z_PLUGINS_DIR)
";

const INSTALL_HELP: &str = "\
Install a plugin from a URL or GitHub repo

USAGE:
    bl1z plugin install <SOURCE>

ARGS:
    <SOURCE>    URL ของ plugin.yaml, หรือ GitHub: user/repo[/subdir]
                (subdir = โฟลเดอร์ปลั๊กอินใน repo ที่มี plugin.yaml)

EXAMPLES:
    bl1z plugin install https://example.com/plugin.yaml
    bl1z plugin install github:bl1nk-bot/bl1z
    bl1z plugin install bl1nk42/bl1z plugin/math_extra
";

const LIST_HELP: &str = "\
List installed plugins

USAGE:
    bl1z plugin list [OPTIONS]

OPTIONS:
    -h, --help       Print help
    --markdown       Output a GitHub-style markdown table (no ANSI colors)
";

const UNINSTALL_HELP: &str = "\
Remove an installed plugin

USAGE:
    bl1z plugin uninstall <ID>

ARGS:
    <ID>    Plugin id (see `bl1z plugin list`)
";

const LINK_HELP: &str = "\
Link a local plugin.yaml file or directory (no copy)

USAGE:
    bl1z plugin link <PATH>

ARGS:
    <PATH>    Path to plugin.yaml or a directory containing plugin.yaml
";

const RELOAD_HELP: &str = "\
Re-scan the plugin store and validate all manifests

USAGE:
    bl1z plugin reload [OPTIONS]

OPTIONS:
    -h, --help    Print help
";

const DEBUG_HELP: &str = "\
Show details of an installed plugin

USAGE:
    bl1z plugin debug <ID>

ARGS:
    <ID>    Plugin id (see `bl1z plugin list`)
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
