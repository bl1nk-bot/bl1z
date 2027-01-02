//! คำสั่งจัดการ: ประวัติ บุ๊กมาร์ก ฮ็อตคีย์ ปลั๊กอิน ธีม vault และคำสั่งที่ยังไม่มีบริการรองรับ

use super::commands::{
    Args, Command, Error, Result as CommandResult, commands, failed, line, table,
};
use bl1z_core::app_commands::APP_COMMANDS;
use bl1z_core::{MarkerFile, config, history, state};
use plugin::formula::{PluginEntry, load_state, store_dir};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// ธีมที่ฝังมากับแอป (โฟลเดอร์เดียวกับที่ GUI โหลด)
#[derive(rust_embed::RustEmbed)]
#[folder = "themes/"]
struct BundledThemes;

commands! {
    "bookmarks", "format= total verbose", "List bookmarks", bookmarks;
    "bookmark", "file= subpath= folder= search= url= title=", "Add a bookmark", bookmark;
    "commands", "filter=", "List app command IDs", app_commands;
    "hotkeys", "format= total verbose", "List hotkeys", hotkeys;
    "hotkey", "id= verbose", "Show a command's hotkey", hotkey;
    "recents", "total", "Recently opened files", recents;
    "random", "folder= newtab", "Open a random note", random;
    "diff", "file= path= from= to= filter=", "List or compare versions", diff;
    "history", "file= path=", "List local versions", history_versions;
    "history:list", "total", "Files with local history", history_list;
    "history:read", "file= path= version=", "Print a local version", history_read;
    "history:restore", "file= path= version=", "Restore a local version", history_restore;
    "history:open", "file= path=", "Open file recovery", history_open;
    "plugins", "filter= format= versions", "List installed plugins", |a| plugins(a, false);
    "plugins:enabled", "filter= format= versions", "List enabled plugins", |a| plugins(a, true);
    "plugins:restrict", "on off", "Toggle or show restricted mode", restrict;
    "plugin", "id=", "Show plugin info", plugin_info;
    "plugin:enable", "id= filter=", "Enable a plugin", |a| set_plugin(a, "enable");
    "plugin:disable", "id= filter=", "Disable a plugin", |a| set_plugin(a, "disable");
    "plugin:install", "id= enable", "Install a plugin (user/repo or https URL)", |a| set_plugin(a, "install");
    "plugin:uninstall", "id=", "Uninstall a plugin", |a| set_plugin(a, "uninstall");
    "plugin:reload", "id=", "Reload plugins", plugin_reload;
    "fonts", "query= total", "List installed fonts", fonts;
    "themes", "versions", "List themes", themes;
    "theme", "name=", "Show the active theme or one theme", theme;
    "theme:set", "name=", "Set the active theme", theme_set;
    "theme:install", "name= enable", "Install a theme (https URL or local file)", theme_install;
    "theme:uninstall", "name=", "Uninstall a theme", theme_uninstall;
    "snippets", "", "List CSS snippets (coming soon)", |_| no_css();
    "snippets:enabled", "", "List enabled CSS snippets (coming soon)", |_| no_css();
    "snippet:enable", "name=", "Enable a CSS snippet (coming soon)", |_| no_css();
    "snippet:disable", "name=", "Disable a CSS snippet (coming soon)", |_| no_css();
    "vaults", "total verbose", "List known vaults", vaults;
    "publish:site", "", "Published site info (Pro, coming soon)", |_| no_publish();
    "publish:list", "total", "List published files (Pro, coming soon)", |_| no_publish();
    "publish:status", "total new changed deleted", "List publish changes (Pro, coming soon)", |_| no_publish();
    "publish:add", "file= path= changed", "Publish files (Pro, coming soon)", |_| no_publish();
    "publish:remove", "file= path=", "Unpublish a file (Pro, coming soon)", |_| no_publish();
    "publish:open", "file= path=", "Open a published file (Pro, coming soon)", |_| no_publish();
    "sync", "on off", "Pause or resume sync (Pro, coming soon)", |_| no_sync();
    "sync:status", "", "Sync status (Pro, coming soon)", |_| no_sync();
    "sync:history", "file= path= total", "Sync versions of a file (Pro, coming soon)", |_| no_sync();
    "sync:read", "file= path= version=", "Read a sync version (Pro, coming soon)", |_| no_sync();
    "sync:restore", "file= path= version=", "Restore a sync version (Pro, coming soon)", |_| no_sync();
    "sync:open", "file= path=", "Open sync history (Pro, coming soon)", |_| no_sync();
    "sync:deleted", "total", "Files deleted in sync (Pro, coming soon)", |_| no_sync();
}

// คำสั่งที่ยังไม่มีของรองรับ: บอกตรง ๆ และจบด้วย error ไม่ทำเป็นสำเร็จ
pub fn unavailable(reason: &str) -> CommandResult {
    Err(Error::Failed(format!("coming soon: {reason}")))
}

fn no_publish() -> CommandResult {
    unavailable("Publish is a Pro feature")
}

fn no_sync() -> CommandResult {
    unavailable("Sync is a Pro feature")
}

fn no_css() -> CommandResult {
    unavailable("the app is not web based, so CSS snippets do not apply")
}

fn bookmarks(a: &Args) -> CommandResult {
    let mut all = state::bookmarks(&a.root).map_err(Error::Failed)?;
    // ไฟล์ที่ติดดาวในแอปนับเป็นบุ๊กมาร์กของ vault ที่แอปใช้
    let app_vault = config::workspace_root()
        .map_err(Error::Failed)?
        .and_then(|root| root.canonicalize().ok());
    if app_vault.as_ref() == Some(&a.root) {
        let markers = MarkerFile::open(config::config_dir().join("markers.json"));
        if let Some(error) = markers.load_error() {
            return Err(Error::Failed(error.to_owned()));
        }
        for path in markers.store().starred_paths() {
            let entry = json!({"type": "file", "path": path});
            if a.store.has_file(Path::new(path)) && !all.contains(&entry) {
                all.push(entry);
            }
        }
    }
    let verbose = a.flag("verbose");
    let rows = all
        .iter()
        .map(|e| {
            let text = |key: &str| e[key].as_str().unwrap_or_default().to_owned();
            let kind = text("type");
            let target = match kind.as_str() {
                "search" => text("query"),
                "url" => text("url"),
                _ => format!("{}{}", text("path"), text("subpath")),
            };
            let mut row = vec![target, text("title")];
            if verbose {
                row.push(kind);
            }
            row
        })
        .collect();
    let headers: &[&str] = if verbose {
        &["target", "title", "type"]
    } else {
        &["target", "title"]
    };
    table(a, headers, rows, "tsv")
}

fn bookmark(a: &Args) -> CommandResult {
    let mut entry = if let Some(file) = a.get("file") {
        if !a.store.has_file(Path::new(file)) {
            return Err(Error::Failed(format!("file not found: {file}")));
        }
        json!({"type": "file", "path": file})
    } else if let Some(folder) = a.get("folder") {
        if !a.root.join(folder).is_dir() {
            return Err(Error::Failed(format!("folder not found: {folder}")));
        }
        json!({"type": "folder", "path": folder})
    } else if let Some(query) = a.get("search") {
        json!({"type": "search", "query": query})
    } else if let Some(url) = a.get("url") {
        json!({"type": "url", "url": url})
    } else {
        return Err(Error::Usage(
            "specify file=, folder=, search= or url=".into(),
        ));
    };
    for key in ["subpath", "title"] {
        if let Some(value) = a.get(key) {
            entry[key] = value.into();
        }
    }
    state::add_bookmark(&a.root, entry).map_err(Error::Failed)?;
    Ok(line("bookmarked"))
}

fn app_commands(a: &Args) -> CommandResult {
    let prefix = a.get("filter").unwrap_or_default();
    Ok(APP_COMMANDS
        .iter()
        .filter(|(id, ..)| id.starts_with(prefix))
        .map(|(id, ..)| line(id))
        .collect())
}

/// (คีย์ลัด, ผู้ใช้ตั้งเองหรือไม่) หลังรวม `keymap` ใน settings.json
fn bindings() -> super::commands::Result<Vec<(String, String, bool)>> {
    let settings =
        state::load(&config::config_dir().join("settings.json")).map_err(Error::Failed)?;
    let custom = settings["keymap"].as_array().cloned().unwrap_or_default();
    Ok(APP_COMMANDS
        .iter()
        .map(|(id, default, _)| {
            let user = custom
                .iter()
                .rev()
                .find(|b| b["action"] == *id)
                .and_then(|b| b["keystroke"].as_str());
            (
                (*id).to_owned(),
                user.unwrap_or(default).to_owned(),
                user.is_some(),
            )
        })
        .collect())
}

fn hotkey_rows(a: &Args, only: Option<&str>) -> CommandResult {
    let verbose = a.flag("verbose");
    let rows: Vec<_> = bindings()?
        .into_iter()
        .filter(|(id, ..)| only.is_none_or(|wanted| id == wanted))
        .map(|(id, key, custom)| {
            let mut row = vec![id, key];
            if verbose {
                row.push(if custom { "custom" } else { "default" }.to_owned());
            }
            row
        })
        .collect();
    if only.is_some() && rows.is_empty() {
        return Err(Error::Failed("command not found".into()));
    }
    let headers: &[&str] = if verbose {
        &["id", "hotkey", "source"]
    } else {
        &["id", "hotkey"]
    };
    table(a, headers, rows, "tsv")
}

fn hotkeys(a: &Args) -> CommandResult {
    hotkey_rows(a, None)
}

fn hotkey(a: &Args) -> CommandResult {
    let id = a.need("id")?;
    hotkey_rows(a, Some(id))
}

fn recents(a: &Args) -> CommandResult {
    Ok(a.list(state::recents(&a.root).map_err(Error::Failed)?))
}

fn random(a: &Args) -> CommandResult {
    let path = super::commands::random_note(a)?;
    super::live::open(a, &path, a.flag("newtab"))?;
    Ok(line(path.display()))
}

fn vaults(a: &Args) -> CommandResult {
    let all = state::vaults().map_err(Error::Failed)?;
    Ok(a.list(all.iter().map(|p| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        if a.flag("verbose") {
            format!("{name}\t{}\t{}", p.display(), state::vault_id(p))
        } else {
            name.into_owned()
        }
    })))
}

fn version_number(value: &str) -> super::commands::Result<usize> {
    value
        .parse::<usize>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| Error::Usage(format!("version must be 1 or more, got `{value}`")))
}

fn version_text(a: &Args, path: &Path, number: &str) -> CommandResult {
    let n = version_number(number)?;
    let (_, copy) = history::versions(&a.root, path)
        .into_iter()
        .nth(n - 1)
        .ok_or_else(|| Error::Failed(format!("no version {n} for {}", path.display())))?;
    std::fs::read_to_string(copy).map_err(failed)
}

fn version_list(a: &Args, path: &Path) -> CommandResult {
    Ok(history::versions(&a.root, path)
        .into_iter()
        .enumerate()
        .map(|(index, (stamp, copy))| {
            let when = i64::try_from(stamp)
                .ok()
                .and_then(|ms| jiff::Timestamp::from_millisecond(ms).ok())
                .map_or_else(|| stamp.to_string(), |t| t.to_string());
            let size = std::fs::metadata(copy).map_or(0, |m| m.len());
            line(format!("{}\t{when}\t{size}\tlocal", index + 1))
        })
        .collect())
}

fn history_versions(a: &Args) -> CommandResult {
    version_list(a, &a.target()?)
}

fn history_open(a: &Args) -> CommandResult {
    super::live::recovery(a, &a.target()?)?;
    Ok(String::new())
}

fn history_list(a: &Args) -> CommandResult {
    Ok(a.list(
        history::files(&a.root)
            .iter()
            .map(|p| p.display().to_string()),
    ))
}

fn history_read(a: &Args) -> CommandResult {
    version_text(a, &a.target()?, a.get("version").unwrap_or("1"))
}

fn history_restore(a: &Args) -> CommandResult {
    let number = a.need("version")?;
    let path = a.target()?;
    let text = version_text(a, &path, number)?;
    a.store.write_text(&path, &text, true).map_err(failed)?;
    Ok(line(format!("restored {}", path.display())))
}

fn diff(a: &Args) -> CommandResult {
    match a.get("filter") {
        None | Some("local") => {}
        Some("sync") => return no_sync(),
        Some(other) => return Err(Error::Usage(format!("unknown filter `{other}`"))),
    }
    let path = a.target()?;
    let Some(from) = a.get("from") else {
        return version_list(a, &path);
    };
    let old = version_text(a, &path, from)?;
    let (label, new) = match a.get("to") {
        Some(to) => (to.to_owned(), version_text(a, &path, to)?),
        None => (
            "current".to_owned(),
            a.store.read_text(&path).map_err(failed)?,
        ),
    };
    Ok(similar::TextDiff::from_lines(&old, &new)
        .unified_diff()
        .header(
            &format!("{} (version {from})", path.display()),
            &format!("{} ({label})", path.display()),
        )
        .to_string())
}

fn restricted_path() -> PathBuf {
    store_dir().join("restricted")
}

fn restrict(a: &Args) -> CommandResult {
    match (a.flag("on"), a.flag("off")) {
        (true, false) => {
            std::fs::create_dir_all(store_dir()).map_err(failed)?;
            std::fs::write(restricted_path(), "").map_err(failed)?;
        }
        (false, true) => {
            if restricted_path().exists() {
                std::fs::remove_file(restricted_path()).map_err(failed)?;
            }
        }
        (false, false) => {}
        _ => return Err(Error::Usage("use either on or off".into())),
    }
    Ok(line(if restricted_path().exists() {
        "on"
    } else {
        "off"
    }))
}

fn manifest_version(entry: &PluginEntry) -> String {
    bl1z::load_json_plugin(&entry.path).map_or_else(|_| "?".to_owned(), |p| p.version.to_string())
}

/// ปลั๊กอินที่ผู้ใช้ติดตั้งเป็นชนิด community
fn check_filter(a: &Args) -> super::commands::Result<bool> {
    match a.get("filter") {
        None | Some("community") => Ok(true),
        Some("core") => Ok(false),
        Some(other) => Err(Error::Usage(format!("unknown filter `{other}`"))),
    }
}

fn plugins(a: &Args, enabled_only: bool) -> CommandResult {
    let show = check_filter(a)?;
    let versions = a.flag("versions");
    // core ปลั๊กอินเปิดอยู่เสมอ
    let core = (a.get("filter") != Some("community")).then(|| {
        plugin::icons::packs()
            .into_iter()
            // ชุดของผู้ใช้อยู่ใน state ของปลั๊กอินแล้ว ไม่นับซ้ำ
            .filter(|pack| pack.core)
            .map(|pack| {
                let mut row = vec![pack.id];
                if versions {
                    row.push("-".to_owned());
                }
                row
            })
            .collect::<Vec<_>>()
    });
    let mut rows: Vec<Vec<String>> = load_state()
        .map_err(failed)?
        .into_iter()
        .filter(|(_, e)| show && (!enabled_only || e.enabled))
        .map(|(id, entry)| {
            let mut row = vec![id];
            if versions {
                row.push(manifest_version(&entry));
            }
            row
        })
        .collect();
    let headers: &[&str] = if versions {
        &["id", "version"]
    } else {
        &["id"]
    };
    rows.extend(core.into_iter().flatten());
    table(a, headers, rows, "tsv")
}

fn is_core(id: &str) -> bool {
    plugin::icons::packs()
        .iter()
        .any(|pack| pack.core && pack.id == id)
}

fn plugin_info(a: &Args) -> CommandResult {
    let id = a.need("id")?;
    if is_core(id) {
        return Ok(format!(
            "id       {id}\ntype     core\nkind     icons\nenabled  true\n"
        ));
    }
    let state = load_state().map_err(failed)?;
    let entry = state
        .get(id)
        .ok_or_else(|| Error::Failed(format!("plugin not found: {id}")))?;
    Ok(format!(
        "id       {id}\ntype     community\nkind     {}\nversion  {}\nenabled  {}\npath     {}\n",
        bl1z::load_json_plugin(&entry.path).map_or_else(|_| "?".to_owned(), |p| p.kind),
        manifest_version(entry),
        entry.enabled,
        entry.path
    ))
}

/// ใช้ตัวจัดการปลั๊กอินเดิม (`bl1z plugin <sub>`) ซึ่งพิมพ์ผลเอง
fn run_plugin(args: &[&str]) -> CommandResult {
    let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    if super::plugin::run(&args) == ExitCode::SUCCESS {
        Ok(String::new())
    } else {
        Err(Error::Failed("plugin command failed".into()))
    }
}

fn set_plugin(a: &Args, action: &str) -> CommandResult {
    let id = a.need("id")?;
    if !check_filter(a)? || is_core(id) {
        return Err(Error::Failed(
            "core plugins are built in and always on".into(),
        ));
    }
    if restricted_path().exists() && matches!(action, "enable" | "install") {
        return Err(Error::Failed(
            "restricted mode is on (plugins:restrict off)".into(),
        ));
    }
    // ชื่อเปล่าคือ ID ในคลังปลั๊กอิน ซึ่งยังไม่มีคลัง
    if action == "install" && !id.contains(['/', ':']) {
        return unavailable("the plugin registry; pass user/repo or an https URL");
    }
    run_plugin(&[action, id])
}

fn plugin_reload(a: &Args) -> CommandResult {
    let id = a.need("id")?;
    if !load_state().map_err(failed)?.contains_key(id) {
        return Err(Error::Failed(format!("plugin not found: {id}")));
    }
    run_plugin(&["reload"])
}

struct Theme {
    name: String,
    appearance: String,
    file: Option<PathBuf>,
    /// ปลั๊กอินที่ธีมนี้มาจาก
    plugin: Option<String>,
}

fn user_themes_dir() -> PathBuf {
    config::config_dir().join("themes")
}

fn parse_themes(bytes: &[u8], file: Option<&Path>) -> Option<Vec<Theme>> {
    let set: Value = serde_json::from_slice(bytes).ok()?;
    Some(
        set["themes"]
            .as_array()?
            .iter()
            .filter_map(|t| {
                Some(Theme {
                    name: t["name"].as_str()?.to_owned(),
                    appearance: t["appearance"].as_str().unwrap_or("dark").to_owned(),
                    file: file.map(Path::to_path_buf),
                    plugin: None,
                })
            })
            .collect(),
    )
}

/// ธีมที่ฝังมา + ไฟล์ของผู้ใช้ (ไฟล์ของผู้ใช้ชื่อซ้ำชนะ)
fn all_themes() -> Vec<Theme> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(user_themes_dir())
        .into_iter()
        .flatten()
        .flatten()
    {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "json") {
            match std::fs::read(&path)
                .ok()
                .and_then(|b| parse_themes(&b, Some(&path)))
            {
                Some(themes) => found.extend(themes),
                None => eprintln!("warning: cannot read theme file {}", path.display()),
            }
        }
    }
    for (id, path) in plugin::theme::files() {
        match std::fs::read(&path)
            .ok()
            .and_then(|b| parse_themes(&b, Some(&path)))
        {
            Some(themes) => found.extend(themes.into_iter().map(|mut theme| {
                theme.plugin = Some(id.clone());
                theme
            })),
            None => eprintln!("warning: cannot read theme file {}", path.display()),
        }
    }
    for file in BundledThemes::iter() {
        if let Some(themes) = BundledThemes::get(&file).and_then(|a| parse_themes(&a.data, None)) {
            found.extend(themes);
        }
    }
    // สองธีมนี้มากับชุด UI ไม่มีไฟล์ในแอป
    found.extend([("Default Dark", "dark"), ("Default Light", "light")].map(
        |(name, appearance)| Theme {
            name: name.to_owned(),
            appearance: appearance.to_owned(),
            file: None,
            plugin: None,
        },
    ));
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found.dedup_by(|b, a| a.name == b.name);
    found
}

fn find_theme(name: &str) -> super::commands::Result<Theme> {
    all_themes()
        .into_iter()
        .find(|t| t.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| Error::Failed(format!("theme not found: {name}")))
}

fn fonts(a: &Args) -> CommandResult {
    let mut names = crate::system_fonts::families().map_err(failed)?;
    if let Some(query) = a.get("query") {
        let query = query.to_lowercase();
        names.retain(|name| name.to_lowercase().contains(&query));
    }
    Ok(a.list(names))
}

fn themes(a: &Args) -> CommandResult {
    // รูปแบบธีมของ Zed ไม่มีเลขเวอร์ชัน
    let versions = a.flag("versions");
    Ok(a.list(all_themes().into_iter().map(|t| {
        if versions {
            format!("{}\t-", t.name)
        } else {
            t.name
        }
    })))
}

fn settings_path() -> PathBuf {
    config::config_dir().join("settings.json")
}

fn theme(a: &Args) -> CommandResult {
    let name = match a.get("name") {
        Some(name) => name.to_owned(),
        None => state::load(&settings_path()).map_err(Error::Failed)?["theme"]
            .as_str()
            .unwrap_or("Default Dark")
            .to_owned(),
    };
    let theme = find_theme(&name)?;
    Ok(format!(
        "name        {}\nappearance  {}\nsource      {}\n",
        theme.name,
        theme.appearance,
        theme
            .file
            .map_or_else(|| "bundled".to_owned(), |f| f.display().to_string()),
    ))
}

fn apply_theme(name: &str) -> CommandResult {
    let path = settings_path();
    let mut settings = state::load(&path).map_err(Error::Failed)?;
    if !settings.is_object() {
        settings = json!({});
    }
    if name.is_empty() {
        settings.as_object_mut().map(|o| o.remove("theme"));
    } else {
        settings["theme"] = name.into();
    }
    state::save(&path, &settings).map_err(Error::Failed)?;
    // แอปที่เปิดอยู่เปลี่ยนสีทันที
    let shown = if name.is_empty() {
        "Default Dark"
    } else {
        name
    };
    super::live::notify(&["theme", shown])?;
    Ok(line(shown))
}

fn theme_set(a: &Args) -> CommandResult {
    let name = a.need("name")?;
    if name.is_empty() {
        return apply_theme("");
    }
    apply_theme(&find_theme(name)?.name)
}

fn theme_install(a: &Args) -> CommandResult {
    let source = a.need("name")?;
    let bytes = if source.starts_with("https://") {
        let out = std::process::Command::new("curl")
            .args(["-fsSL", "--", source])
            .output()
            .map_err(failed)?;
        if !out.status.success() {
            return Err(Error::Failed(format!("cannot download {source}")));
        }
        out.stdout
    } else if Path::new(source).is_file() {
        std::fs::read(source).map_err(failed)?
    } else {
        return unavailable("the theme registry; pass an https URL or a local .json file");
    };
    let themes = parse_themes(&bytes, None)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| Error::Failed("not a Zed theme file".into()))?;
    let file = Path::new(source.split(['?', '#']).next().unwrap_or(source))
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let target = user_themes_dir().join(format!("{file}.json"));
    if target.exists() {
        return Err(Error::Failed(format!(
            "already installed: {}",
            target.display()
        )));
    }
    std::fs::create_dir_all(user_themes_dir()).map_err(failed)?;
    bl1z_core::atomic_file::replace(&target, &bytes).map_err(failed)?;
    if a.flag("enable") {
        apply_theme(&themes[0].name)?;
    }
    Ok(themes.iter().map(|t| line(&t.name)).collect())
}

fn theme_uninstall(a: &Args) -> CommandResult {
    let theme = find_theme(a.need("name")?)?;
    // ลบไฟล์ในปลั๊กอินไม่ได้ ต้องถอนทั้งปลั๊กอิน
    if let Some(id) = &theme.plugin {
        return Err(Error::Failed(format!(
            "this theme comes from a plugin: use plugin:uninstall id={id}"
        )));
    }
    let file = theme
        .file
        .ok_or_else(|| Error::Failed("bundled themes cannot be uninstalled".into()))?;
    std::fs::remove_file(&file).map_err(failed)?;
    Ok(line(format!("removed {}", file.display())))
}
