//! คำสั่งที่ทำงานกับ vault: ตารางคำสั่งเดียวใช้ทั้งตรวจพารามิเตอร์ help และ autocomplete

use super::{extras, live};
use base_view::formula::{TABLE_EVAL_LIMIT, TableBudget};
use base_view::{BaseFile, Table};
use bl1z_core::notes::{self, TEMPLATE_DIR};
use bl1z_core::state;
use bl1z_core::{DocumentStore, PropertyValue, SourceSpec};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub enum Error {
    /// ใช้คำสั่งผิด
    Usage(String),
    /// คำสั่งถูกแต่ทำไม่สำเร็จ
    Failed(String),
}

pub type Result<T = String> = std::result::Result<T, Error>;

pub fn failed(error: impl std::fmt::Display) -> Error {
    Error::Failed(error.to_string())
}

pub struct Command {
    pub name: &'static str,
    /// พารามิเตอร์ลงท้ายด้วย `=`, ที่เหลือคือแฟล็ก
    pub params: &'static str,
    pub summary: &'static str,
    pub run: fn(&Args) -> Result,
}

macro_rules! commands {
    ($($name:literal, $params:literal, $summary:literal, $run:expr_2021;)*) => {
        pub const COMMANDS: &[Command] = &[$(Command {
            name: $name, params: $params, summary: $summary, run: $run,
        }),*];
    };
}
pub(super) use commands;

commands! {
    "version", "", "Print version", |_| Ok(line(format!("bl1z {}", super::VERSION)));
    "eval", "code=", "Evaluate a formula", eval;
    "vault", "info=", "Show vault info", vault;
    "files", "folder= ext= total", "List files", |a| entries(a, false);
    "folders", "folder= total", "List folders", |a| entries(a, true);
    "folder", "path= info=", "Show folder info", folder;
    "file", "file= path=", "Show file info", file_info;
    "read", "file= path=", "Print a file", |a| a.store.read_text(&a.target()?).map_err(failed);
    "create", "name= path= content= template= overwrite open newtab", "Create a note", create;
    "append", "file= path= content= heading= inline", "Append to a file", |a| add(a, a.target()?, false);
    "prepend", "file= path= content= heading= inline", "Insert after frontmatter", |a| add(a, a.target()?, true);
    "move", "file= path= to=", "Move a file and update links", move_file;
    "rename", "file= path= name=", "Rename a file and update links", rename;
    "delete", "file= path= permanent", "Move a file to .trash (or delete permanently)", delete;
    "daily:path", "", "Print today's daily note path", |_| Ok(line(notes::daily_path().display()));
    "daily:read", "", "Print today's daily note", |a| a.store.read_text(&notes::daily_path()).map_err(failed);
    "daily:append", "content= heading= paneType= inline open", "Append to the daily note", |a| add_daily(a, false);
    "daily:prepend", "content= heading= paneType= inline open", "Prepend to the daily note", |a| add_daily(a, true);
    "unique", "name= content= paneType= open", "Create a uniquely named note", unique;
    "random:read", "folder=", "Print a random note", random_read;
    "search", "query= path= limit= format= total case", "Find matching files", search;
    "search:context", "query= path= limit= format= case", "Find matching lines (path:line: text)", search_context;
    "tasks", "file= path= status= format= done todo total verbose active daily", "List tasks", tasks;
    "task", "file= path= line= ref= status= toggle done todo daily", "Show or update one task", task;
    "tags", "file= path= sort= format= counts total active", "List tags", tags;
    "tag", "name= total verbose", "Show one tag", tag;
    "outline", "file= path= format= total", "Show headings", outline;
    "links", "file= path= total", "Outgoing links", links;
    "backlinks", "file= path= format= counts total", "Files that link here", backlinks;
    "unresolved", "format= total counts verbose", "Links with no target", unresolved;
    "orphans", "total", "Files with no incoming link", |a| unlinked(a, true);
    "deadends", "total", "Files with no outgoing link", |a| unlinked(a, false);
    "aliases", "file= path= total verbose active", "List aliases", aliases;
    "properties", "file= path= name= sort= format= total counts active", "List properties", properties;
    "property:read", "file= path= name=", "Read a property", property_read;
    "property:set", "file= path= name= value= type=", "Set a property", property_set;
    "property:remove", "file= path= name=", "Remove a property", property_remove;
    "templates", "total", "List templates", templates;
    "template:read", "name= title= resolve", "Print a template", template_read;
    "wordcount", "file= path= words characters", "Count words and characters", wordcount;
    "bases", "total", "List .base files", bases;
    "base:views", "file= path=", "List views of a base", base_views;
    "base:create", "file= path= view= name= content= open newtab", "Create a new item in a base", base_create;
    "base:query", "file= path= view= format=", "Run a view (json|csv|tsv|md|paths)", base_query;
}

/// คำสั่งทั้งหมด
pub fn all() -> impl Iterator<Item = &'static Command> {
    [COMMANDS, extras::COMMANDS, live::COMMANDS]
        .into_iter()
        .flatten()
}

pub fn find(name: &str) -> Option<&'static Command> {
    all().find(|command| command.name == name)
}

pub struct Args {
    pub root: PathBuf,
    pub store: DocumentStore,
    values: BTreeMap<String, String>,
    flags: BTreeSet<String>,
}

fn eval(a: &Args) -> Result {
    let code = a.need("code")?;
    // `app.…` คือ JavaScript ซึ่งแอป native รันไม่ได้
    if code.trim_start().starts_with("app.") {
        return extras::unavailable("JavaScript; eval runs formulas only");
    }
    super::eval_code(code).map(line).map_err(Error::Failed)
}

fn help(topic: Option<&str>) -> Result {
    if let Some(name) = topic {
        let command = find(name).ok_or_else(|| unknown(name))?;
        return Ok(format!(
            "{}\n\n  bl1z {} {}\n",
            command.summary, command.name, command.params
        ));
    }
    let mut out = String::from(
        "USAGE:\n    bl1z [vault=<dir>] <command> [param=value] [flag]\n    bl1z [vault=<dir>]    open the terminal UI\n\nCOMMANDS:\n",
    );
    let mut sorted: Vec<_> = all().collect();
    sorted.sort_by_key(|c| c.name);
    for command in sorted {
        let _ = writeln!(out, "    {:<18} {}", command.name, command.summary);
    }
    out.push_str(
        "    repl               Formula calculator\n    functions          List formula functions\n    plugin <sub>       Formula plugin tools\n    help [command]     Show help\n\nAdd --copy to copy the output to the clipboard.\n",
    );
    Ok(out)
}

fn unknown(name: &str) -> Error {
    let mut names: Vec<&str> = all().map(|c| c.name).collect();
    names.extend(["repl", "functions", "help"]);
    let close = super::suggest(name, &names)
        .map(|c| format!(" (did you mean `{c}`?)"))
        .unwrap_or_default();
    Error::Usage(format!("unknown command `{name}`{close}, see `bl1z help`"))
}

/// รันคำสั่งและพิมพ์ผล
pub fn run(vault: Option<&str>, args: &[String]) -> std::process::ExitCode {
    use std::io::Write;
    use std::process::ExitCode;
    match execute(vault, args) {
        // ต่อท่อไป `head` แล้วท่อปิดก่อน ต้องไม่ panic
        Ok(output) => match std::io::stdout().write_all(output.as_bytes()) {
            Err(error) if error.kind() != std::io::ErrorKind::BrokenPipe => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
            _ => ExitCode::SUCCESS,
        },
        Err(Error::Usage(message)) => {
            eprintln!("error: {message}");
            ExitCode::from(2)
        }
        Err(Error::Failed(message)) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// `vault=` > โฟลเดอร์ปัจจุบันที่เป็น vault (`.obsidian`) > vault ของแอป > โฟลเดอร์ปัจจุบัน
pub fn vault_root(vault: Option<&str>) -> Result<PathBuf> {
    let known = || state::vaults().map_err(Error::Failed);
    // `~/.bl1z` คือที่เก็บปลั๊กอิน ห้ามทำให้ทั้ง home กลายเป็น vault
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .and_then(|home| Path::new(&home).canonicalize().ok());
    let is_vault = |dir: &Path| {
        dir.join(".obsidian").is_dir()
            || (dir.join(".bl1z").is_dir() && dir.canonicalize().ok() != home)
    };
    let root = match vault {
        Some(value) => {
            let found = known()?
                .into_iter()
                .find(|p| p.file_name().is_some_and(|n| n == value) || state::vault_id(p) == value);
            found.unwrap_or_else(|| PathBuf::from(value))
        }
        None if is_vault(Path::new(".")) => PathBuf::from("."),
        None => bl1z_core::config::workspace_root()
            .map_err(Error::Failed)?
            .unwrap_or_else(|| PathBuf::from(".")),
    };
    let root = root
        .canonicalize()
        .map_err(|error| Error::Failed(format!("vault {}: {error}", root.display())))?;
    if !root.is_dir() {
        return Err(Error::Failed(format!(
            "vault is not a folder: {}",
            root.display()
        )));
    }
    state::remember_vault(&root).map_err(Error::Failed)?;
    Ok(root)
}

/// รันคำสั่ง (`args[0]` คือชื่อคำสั่ง) และคืนข้อความผลลัพธ์
pub fn execute(vault: Option<&str>, args: &[String]) -> Result {
    let name = args[0].as_str();
    if name == "help" {
        return help(args.get(1).map(String::as_str));
    }
    let command = find(name).ok_or_else(|| unknown(name))?;
    let mut values = BTreeMap::new();
    let mut flags = BTreeSet::new();
    let allowed = |wanted: &str| command.params.split(' ').any(|p| p == wanted);
    let mut copy = false;
    for arg in &args[1..] {
        if arg == "--copy" {
            copy = true;
            continue;
        }
        match arg.split_once('=') {
            Some((key, value)) if allowed(&format!("{key}=")) => {
                values.insert(key.to_owned(), value.to_owned());
            }
            None if allowed(arg) => {
                flags.insert(arg.clone());
            }
            _ => {
                return Err(Error::Usage(format!(
                    "unknown parameter `{arg}` for `{name}` (accepts: {})",
                    command.params
                )));
            }
        }
    }
    // ตรวจก่อนคำสั่งเขียนไฟล์: แอปมีแต่แท็บ ค่าอื่นต้องไม่ถูกรับไว้เงียบ ๆ
    match values.get("paneType").map(String::as_str) {
        None | Some("tab") => {}
        Some("split" | "window") => {
            return extras::unavailable("split and window panes (the app has tabs)");
        }
        Some(other) => return Err(Error::Usage(format!("unknown paneType `{other}`"))),
    }
    let root = vault_root(vault)?;
    let store = DocumentStore::new(root.clone());
    // คำสั่งแรกเปิดแอปให้ (ทำได้เมื่อมีจอ)
    live::launch_in_background();
    let output = (command.run)(&Args {
        root,
        store,
        values,
        flags,
    })?;
    if copy {
        arboard::Clipboard::new()
            .and_then(|mut clipboard| clipboard.set_text(output.clone()))
            .map_err(|error| Error::Failed(format!("cannot copy to the clipboard: {error}")))?;
    }
    Ok(output)
}

impl Args {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    pub fn need(&self, key: &str) -> Result<&str> {
        self.get(key)
            .ok_or_else(|| Error::Usage(format!("missing required parameter `{key}=`")))
    }

    pub fn flag(&self, name: &str) -> bool {
        self.flags.contains(name)
    }

    /// ข้อความจาก `content=` โดยแปลง `\n` `\t` `\\`
    fn content(&self) -> Option<String> {
        let mut chars = self.get("content")?.chars();
        let mut out = String::new();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                other => {
                    out.push('\\');
                    out.extend(other);
                }
            }
        }
        Some(out)
    }

    fn has_target(&self) -> bool {
        self.get("file").is_some() || self.get("path").is_some() || self.flag("active")
    }

    /// ไฟล์จาก `path=` (ตรงตัว) หรือ `file=` (ชื่อแบบ wikilink ต้องไม่กำกวม)
    pub fn target(&self) -> Result<PathBuf> {
        if let Some(path) = self.get("path") {
            return Ok(PathBuf::from(path));
        }
        let Some(name) = self.get("file") else {
            // ไม่ระบุ = ไฟล์ที่ใช้งานอยู่ในแอป
            return live::active_file(&self.root);
        };
        let files = self.markdown()?;
        let found = notes::resolve(&files, name);
        if found.is_empty() && Path::new(name).extension().is_some() {
            // ไฟล์แนบ: ลิงก์แบบ wikilink ต้องระบุนามสกุล
            let (mut all, mut dirs) = (Vec::new(), Vec::new());
            walk(&self.root, Path::new(""), &mut all, &mut dirs)?;
            let all: Vec<PathBuf> = all
                .into_iter()
                .map(PathBuf::from)
                .filter(|p| p == Path::new(name) || p.file_name().is_some_and(|n| n == name))
                .collect();
            return one(all.iter().collect(), name);
        }
        one(found, name)
    }

    pub fn markdown(&self) -> Result<Vec<PathBuf>> {
        self.store.markdown_files().map_err(failed)
    }

    /// เป้าหมายที่ระบุ หรือทุกโน้ตใน vault
    fn targets(&self) -> Result<Vec<PathBuf>> {
        if self.has_target() {
            Ok(vec![self.target()?])
        } else {
            self.markdown()
        }
    }

    fn texts(&self, files: Vec<PathBuf>) -> Result<Vec<(PathBuf, String)>> {
        files
            .into_iter()
            .map(|path| {
                let text = self.store.read_text(&path).map_err(failed)?;
                Ok((path, text))
            })
            .collect()
    }

    /// หนึ่งรายการต่อบรรทัด หรือจำนวนรายการเมื่อมีแฟล็ก `total`
    pub fn list(&self, items: impl IntoIterator<Item = impl std::fmt::Display>) -> String {
        let lines: Vec<String> = items.into_iter().map(line).collect();
        if self.flag("total") {
            line(lines.len())
        } else {
            lines.concat()
        }
    }
}

/// บอกทาง stderr ว่าโน้ตใดไม่อยู่ในผล เพราะส่วนหัวอ่านไม่ได้
fn warn_skipped(files: impl Iterator<Item = impl std::fmt::Display>) {
    for file in files {
        eprintln!("skipped (unreadable properties): {file}");
    }
}

pub fn line(value: impl std::fmt::Display) -> String {
    format!("{value}\n")
}

pub fn one(found: Vec<&PathBuf>, name: &str) -> Result<PathBuf> {
    match found.as_slice() {
        [path] => Ok((*path).clone()),
        [] => Err(Error::Failed(format!("file not found: {name}"))),
        many => Err(Error::Failed(format!(
            "`{name}` is ambiguous, use path=: {}",
            many.iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

/// พิมพ์ตารางตาม `format=` (ค่าเริ่มต้น `default`)
pub fn table(a: &Args, headers: &[&str], rows: Vec<Vec<String>>, default: &str) -> Result {
    if a.flag("total") {
        return Ok(line(rows.len()));
    }
    let format = a.get("format").unwrap_or(default);
    match format {
        "text" => Ok(rows.iter().map(|r| line(r.join("\t"))).collect()),
        "json" => {
            let rows: Vec<serde_json::Value> = rows
                .into_iter()
                .map(|row| {
                    let object: serde_json::Map<_, _> = headers
                        .iter()
                        .zip(row)
                        .map(|(h, v)| ((*h).to_owned(), v.into()))
                        .collect();
                    object.into()
                })
                .collect();
            Ok(line(serde_json::Value::from(rows)))
        }
        "csv" | "tsv" => {
            let mut writer = csv::WriterBuilder::new()
                .delimiter(if format == "csv" { b',' } else { b'\t' })
                .from_writer(Vec::new());
            if format == "csv" {
                writer.write_record(headers).map_err(failed)?;
            }
            for row in &rows {
                writer.write_record(row).map_err(failed)?;
            }
            let bytes = writer.into_inner().map_err(failed)?;
            String::from_utf8(bytes).map_err(failed)
        }
        other => Err(Error::Usage(format!("unknown format `{other}`"))),
    }
}

fn vault(a: &Args) -> Result {
    let (mut files, mut dirs) = (Vec::new(), Vec::new());
    walk(&a.root, Path::new(""), &mut files, &mut dirs)?;
    let size: u64 = files
        .iter()
        .filter_map(|f| std::fs::metadata(a.root.join(f)).ok())
        .map(|m| m.len())
        .sum();
    let all = [
        (
            "name",
            a.root
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        ),
        ("path", a.root.display().to_string()),
        ("files", files.len().to_string()),
        ("folders", dirs.len().to_string()),
        ("size", size.to_string()),
    ];
    info(a, &all)
}

fn info(a: &Args, all: &[(&str, String)]) -> Result {
    match a.get("info") {
        Some(key) => all
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| line(v))
            .ok_or_else(|| Error::Usage(format!("unknown info `{key}`"))),
        None => Ok(all
            .iter()
            .map(|(k, v)| line(format!("{k:<8} {v}")))
            .collect()),
    }
}

fn folder(a: &Args) -> Result {
    let path = a.need("path")?;
    let inside = a.root.join(path).canonicalize().map_err(failed)?;
    if !inside.starts_with(&a.root) || !inside.is_dir() {
        return Err(Error::Failed(format!("folder not found: {path}")));
    }
    let (mut files, mut dirs) = (Vec::new(), Vec::new());
    walk(&inside, Path::new(""), &mut files, &mut dirs)?;
    let size: u64 = files
        .iter()
        .filter_map(|f| std::fs::metadata(inside.join(f)).ok())
        .map(|m| m.len())
        .sum();
    info(
        a,
        &[
            ("path", path.to_owned()),
            ("files", files.len().to_string()),
            ("folders", dirs.len().to_string()),
            ("size", size.to_string()),
        ],
    )
}

/// ไฟล์และโฟลเดอร์ทั้งหมด (ข้ามชื่อที่ขึ้นต้นด้วย `.` และไม่ตาม symlink)
fn walk(root: &Path, dir: &Path, files: &mut Vec<String>, dirs: &mut Vec<String>) -> Result<()> {
    for entry in std::fs::read_dir(root.join(dir)).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let path = dir.join(name);
        let kind = entry.file_type().map_err(failed)?;
        if kind.is_dir() {
            dirs.push(path.to_string_lossy().into_owned());
            walk(root, &path, files, dirs)?;
        } else if kind.is_file() {
            files.push(path.to_string_lossy().into_owned());
        }
    }
    Ok(())
}

fn entries(a: &Args, want_dirs: bool) -> Result {
    let (mut files, mut dirs) = (Vec::new(), Vec::new());
    walk(&a.root, Path::new(""), &mut files, &mut dirs)?;
    let mut found = if want_dirs { dirs } else { files };
    if let Some(folder) = a.get("folder") {
        found.retain(|p| Path::new(p).starts_with(folder));
    }
    if let Some(ext) = a.get("ext") {
        found.retain(|p| Path::new(p).extension().is_some_and(|e| e == ext));
    }
    found.sort();
    Ok(a.list(found))
}

fn file_info(a: &Args) -> Result {
    let path = a.target()?;
    if !a.store.has_file(&path) {
        return Err(Error::Failed(format!("file not found: {}", path.display())));
    }
    let meta = std::fs::metadata(a.root.join(&path)).map_err(failed)?;
    let millis = |time: std::io::Result<std::time::SystemTime>| {
        time.ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or_else(|| "-".to_owned(), |d| d.as_millis().to_string())
    };
    let part = |s: Option<&std::ffi::OsStr>| s.unwrap_or_default().to_string_lossy().into_owned();
    Ok(format!(
        "path       {}\nname       {}\nextension  {}\nsize       {}\ncreated    {}\nmodified   {}\n",
        path.display(),
        part(path.file_stem()),
        part(path.extension()),
        meta.len(),
        millis(meta.created()),
        millis(meta.modified()),
    ))
}

// ชื่อโน้ตมีจุดได้ (`v1.2`) จึงดูที่ท้ายชื่อ ไม่ใช่ `Path::extension`
fn markdown_name(name: &str) -> PathBuf {
    if name.ends_with(".md") {
        PathBuf::from(name)
    } else {
        PathBuf::from(format!("{name}.md"))
    }
}

fn template_path(name: &str) -> PathBuf {
    Path::new(TEMPLATE_DIR).join(markdown_name(name))
}

fn create(a: &Args) -> Result {
    let path = match a.get("path").or_else(|| a.get("name")) {
        Some(name) => markdown_name(name),
        None => {
            let mut path = PathBuf::from("Untitled.md");
            let mut n = 1;
            while !a.flag("overwrite") && a.root.join(&path).exists() {
                path = PathBuf::from(format!("Untitled {n}.md"));
                n += 1;
            }
            path
        }
    };
    let mut text = a.content().unwrap_or_default();
    if let Some(template) = a.get("template") {
        let title = path.file_stem().unwrap_or_default().to_string_lossy();
        let body = a
            .store
            .read_text(&template_path(template))
            .map_err(failed)?;
        text = notes::render_template(&body, &title) + &text;
    }
    a.store
        .write_text(&path, &text, a.flag("overwrite"))
        .map_err(failed)?;
    open_if_asked(a, &path)?;
    Ok(line(path.display()))
}

/// แฟล็ก `open`/`newtab` = เปิดไฟล์ในแอปหลังทำเสร็จ
fn open_if_asked(a: &Args, path: &Path) -> Result<()> {
    if a.flag("open") || a.flag("newtab") {
        live::open(
            a,
            path,
            a.flag("newtab") || a.get("paneType") == Some("tab"),
        )?;
    }
    Ok(())
}

fn add(a: &Args, path: PathBuf, prepend: bool) -> Result {
    let content = a
        .content()
        .ok_or_else(|| Error::Usage("missing required parameter `content=`".into()))?;
    let text = a.store.read_text(&path).map_err(failed)?;
    let new = notes::insert(&text, &content, a.get("heading"), prepend, a.flag("inline"))
        .ok_or_else(|| Error::Failed("heading not found".into()))?;
    a.store.write_text(&path, &new, true).map_err(failed)?;
    Ok(line(path.display()))
}

pub fn daily(a: &Args) -> Result {
    let path = notes::daily_path();
    if !a.store.has_file(&path) {
        a.store.write_text(&path, "", false).map_err(failed)?;
    }
    Ok(line(path.display()))
}

fn add_daily(a: &Args, prepend: bool) -> Result {
    // ตรวจพารามิเตอร์ก่อนสร้างไฟล์ คำสั่งที่ผิดต้องไม่ทิ้งโน้ตเปล่า
    a.need("content")?;
    daily(a)?;
    let out = add(a, notes::daily_path(), prepend)?;
    open_if_asked(a, &notes::daily_path())?;
    Ok(out)
}

fn unique(a: &Args) -> Result {
    let stamp = jiff::ZonedDateTime::now()
        .strftime("%Y%m%d%H%M")
        .to_string();
    let base = match a.get("name") {
        Some(name) => format!("{stamp} {name}"),
        None => stamp,
    };
    let mut path = markdown_name(&base);
    let mut n = 1;
    while a.root.join(&path).exists() {
        path = markdown_name(&format!("{base} {n}"));
        n += 1;
    }
    a.store
        .write_text(&path, &a.content().unwrap_or_default(), false)
        .map_err(failed)?;
    open_if_asked(a, &path)?;
    Ok(line(path.display()))
}

pub fn random_note(a: &Args) -> Result<PathBuf> {
    let mut files = a.markdown()?;
    if let Some(folder) = a.get("folder") {
        files.retain(|p| p.starts_with(folder));
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as usize;
    if files.is_empty() {
        return Err(Error::Failed("no notes to pick from".into()));
    }
    Ok(files.swap_remove(nanos % files.len()))
}

fn random_read(a: &Args) -> Result {
    let path = random_note(a)?;
    let text = a.store.read_text(&path).map_err(failed)?;
    Ok(format!("{}\n\n{text}", path.display()))
}

fn relocate(a: &Args, from: &Path, to: PathBuf) -> Result {
    a.store.rename(from, &to).map_err(failed)?;
    Ok(line(to.display()))
}

fn move_file(a: &Args) -> Result {
    let from = a.target()?;
    let to = a.need("to")?;
    let mut to_path = PathBuf::from(to);
    // ปลายทางลงท้าย `/` หรือเป็นโฟลเดอร์ = ย้ายเข้าโดยใช้ชื่อเดิม
    if to.ends_with('/') || a.root.join(&to_path).is_dir() {
        to_path = to_path.join(from.file_name().unwrap_or_default());
    } else if let Some(ext) = from.extension().and_then(|e| e.to_str()) {
        // ไม่ใส่นามสกุล = คงของเดิม ไม่งั้นโน้ตหายจากรายการ
        if !to.ends_with(&format!(".{ext}")) {
            to_path = PathBuf::from(format!("{to}.{ext}"));
        }
    }
    relocate(a, &from, to_path)
}

fn rename(a: &Args) -> Result {
    let from = a.target()?;
    let name = a.need("name")?;
    if name.contains(['/', '\\']) {
        return Err(Error::Usage(
            "name= is a file name, use `move` for folders".into(),
        ));
    }
    let ext = from.extension().unwrap_or_default().to_string_lossy();
    let mut name = name.to_owned();
    if !ext.is_empty() && !name.ends_with(&format!(".{ext}")) {
        name = format!("{name}.{ext}");
    }
    relocate(a, &from, from.with_file_name(name))
}

fn delete(a: &Args) -> Result {
    let path = a.target()?;
    let entry = a.store.trash(&path).map_err(failed)?;
    if a.flag("permanent") {
        std::fs::remove_dir_all(&entry).map_err(failed)?;
        return Ok(line(format!("deleted {}", path.display())));
    }
    Ok(line(format!("moved to {}", entry.display())))
}

/// บรรทัดที่มีคำค้น: (path, เลขบรรทัด, ข้อความ)
fn matching_lines(a: &Args) -> Result<Vec<(PathBuf, usize, String)>> {
    let query = a.need("query")?;
    let fold = |s: &str| {
        if a.flag("case") {
            s.to_owned()
        } else {
            s.to_lowercase()
        }
    };
    let needle = fold(query);
    let mut files = a.markdown()?;
    if let Some(folder) = a.get("path") {
        files.retain(|p| p.starts_with(folder));
    }
    let mut found = Vec::new();
    for (path, text) in a.texts(files)? {
        for (index, text) in text.lines().enumerate() {
            if fold(text).contains(&needle) {
                found.push((path.clone(), index + 1, text.to_owned()));
            }
        }
    }
    Ok(found)
}

fn limit(a: &Args) -> Result<usize> {
    a.get("limit").map_or(Ok(usize::MAX), |n| {
        n.parse()
            .map_err(|_| Error::Usage(format!("limit= must be a number, got `{n}`")))
    })
}

fn search(a: &Args) -> Result {
    let query = a.need("query")?;
    let mut paths: Vec<String> = if a.flag("case") {
        let mut paths: Vec<_> = matching_lines(a)?
            .into_iter()
            .map(|(p, ..)| p.display().to_string())
            .collect();
        paths.dedup();
        paths
    } else {
        // ตัวค้นเดียวกับแอป (literal + fuzzy เรียงตามคะแนน)
        let dataset = a.store.list(&SourceSpec::Vault).map_err(failed)?;
        bl1z_core::search(&dataset, query, usize::MAX)
            .into_iter()
            .map(|hit| hit.document.path.clone())
            .filter(|p| a.get("path").is_none_or(|folder| p.starts_with(folder)))
            .map(|p| p.display().to_string())
            .collect()
    };
    paths.truncate(limit(a)?);
    match a.get("format") {
        Some("json") if !a.flag("total") => Ok(line(serde_json::json!(paths))),
        None | Some("text" | "json") => Ok(a.list(paths)),
        Some(other) => Err(Error::Usage(format!("unknown format `{other}`"))),
    }
}

fn search_context(a: &Args) -> Result {
    let max = limit(a)?;
    let mut files = BTreeSet::new();
    let mut found = Vec::new();
    for (path, number, text) in matching_lines(a)? {
        files.insert(path.clone());
        if files.len() > max {
            break;
        }
        found.push((path.display().to_string(), number, text));
    }
    match a.get("format") {
        None | Some("text") => Ok(found
            .iter()
            .map(|(path, number, text)| line(format!("{path}:{number}: {text}")))
            .collect()),
        Some("json") => Ok(line(serde_json::Value::from(
            found
                .into_iter()
                .map(|(path, number, text)| serde_json::json!({"path": path, "line": number, "text": text}))
                .collect::<Vec<_>>(),
        ))),
        Some(other) => Err(Error::Usage(format!("unknown format `{other}`"))),
    }
}

fn task_line(path: &Path, task: &notes::Task) -> String {
    format!(
        "{}:{}: [{}] {}",
        path.display(),
        task.line,
        task.status,
        task.text
    )
}

fn tasks(a: &Args) -> Result {
    let files = if a.flag("daily") {
        vec![notes::daily_path()]
    } else {
        a.targets()?
    };
    let mut found = Vec::new();
    for (path, text) in a.texts(files)? {
        for task in notes::tasks(&text) {
            let wanted = (!a.flag("done") || task.is_done())
                && (!a.flag("todo") || task.status == ' ')
                && a.get("status").is_none_or(|s| s.chars().eq([task.status]));
            if wanted {
                found.push((path.clone(), task));
            }
        }
    }
    if a.flag("total") {
        return Ok(line(found.len()));
    }
    if let Some(format) = a.get("format").filter(|f| *f != "text") {
        let rows = found
            .iter()
            .map(|(path, t)| {
                vec![
                    path.display().to_string(),
                    t.line.to_string(),
                    t.status.to_string(),
                    t.text.clone(),
                ]
            })
            .collect();
        return table(a, &["path", "line", "status", "text"], rows, format);
    }
    let mut out = String::new();
    let mut last = None;
    for (path, task) in &found {
        if a.flag("verbose") {
            if last != Some(path) {
                let _ = writeln!(out, "{}", path.display());
                last = Some(path);
            }
            let _ = writeln!(out, "  {}: [{}] {}", task.line, task.status, task.text);
        } else {
            let _ = writeln!(out, "{}", task_line(path, task));
        }
    }
    Ok(out)
}

fn task(a: &Args) -> Result {
    let (path, number) = if let Some(reference) = a.get("ref") {
        let (path, number) = reference
            .rsplit_once(':')
            .ok_or_else(|| Error::Usage("ref= must be <path>:<line>".into()))?;
        (PathBuf::from(path), number)
    } else {
        let path = if a.flag("daily") {
            notes::daily_path()
        } else {
            a.target()?
        };
        (path, a.need("line")?)
    };
    let number: usize = number
        .parse()
        .map_err(|_| Error::Usage(format!("line must be a number, got `{number}`")))?;
    let text = a.store.read_text(&path).map_err(failed)?;
    let missing = || Error::Failed(format!("no task at {}:{number}", path.display()));
    let found = |text: &str| {
        notes::tasks(text)
            .into_iter()
            .find(|t| t.line == number)
            .ok_or_else(missing)
    };
    let current = found(&text)?;
    let status = match a.get("status") {
        Some(s) => {
            let mut chars = s.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if !c.is_control() => Some(c),
                _ => return Err(Error::Usage("status= must be one character".into())),
            }
        }
        None if a.flag("done") => Some('x'),
        None if a.flag("todo") => Some(' '),
        None if a.flag("toggle") => Some(if current.is_done() { ' ' } else { 'x' }),
        None => None,
    };
    let text = match status {
        Some(status) => {
            let new = notes::set_task(&text, number, status).ok_or_else(missing)?;
            a.store.write_text(&path, &new, true).map_err(failed)?;
            new
        }
        None => text,
    };
    Ok(line(task_line(&path, &found(&text)?)))
}

/// แท็กของแต่ละไฟล์ (frontmatter เสีย = error ระบุไฟล์ ไม่ข้ามเงียบ)
fn tagged(a: &Args, files: Vec<PathBuf>) -> Result<Vec<(PathBuf, String)>> {
    let mut out = Vec::new();
    for path in files {
        let document = a.store.read(&path).map_err(failed)?;
        // เนื้อหาไม่มี frontmatter แล้ว เลขบรรทัดไม่ถูกใช้ตรงนี้
        for tag in notes::tags(&document.body, &document.frontmatter) {
            out.push((path.clone(), tag));
        }
    }
    Ok(out)
}

fn counted(items: impl IntoIterator<Item = String>) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for item in items {
        *counts.entry(item).or_default() += 1;
    }
    counts
}

/// ชื่อ (พร้อมจำนวนเมื่อมีแฟล็ก `counts`) ตาม `sort=` และ `format=`
fn counted_output(a: &Args, header: &str, counts: BTreeMap<String, usize>) -> Result {
    let mut counts: Vec<_> = counts.into_iter().collect();
    match a.get("sort") {
        Some("count") => counts.sort_by_key(|(_, n)| std::cmp::Reverse(*n)),
        None | Some("name") => {}
        Some(other) => return Err(Error::Usage(format!("unknown sort `{other}`"))),
    }
    let with_count = a.flag("counts");
    let rows = counts
        .into_iter()
        .map(|(name, n)| {
            let mut row = vec![name];
            if with_count {
                row.push(n.to_string());
            }
            row
        })
        .collect();
    let headers: &[&str] = if with_count {
        &[header, "count"]
    } else {
        &[header]
    };
    table(a, headers, rows, "tsv")
}

fn tags(a: &Args) -> Result {
    let tags = tagged(a, a.targets()?)?;
    counted_output(a, "tag", counted(tags.into_iter().map(|(_, t)| t)))
}

fn tag(a: &Args) -> Result {
    let wanted = a.need("name")?.trim_start_matches('#');
    let found = counted(
        tagged(a, a.markdown()?)?
            .into_iter()
            .filter(|(_, tag)| tag == wanted)
            .map(|(path, _)| path.display().to_string()),
    );
    if a.flag("total") {
        return Ok(line(found.values().sum::<usize>()));
    }
    Ok(found
        .into_iter()
        .map(|(path, n)| {
            if a.flag("verbose") {
                line(format!("{path}\t{n}"))
            } else {
                line(path)
            }
        })
        .collect())
}

fn outline(a: &Args) -> Result {
    let text = a.store.read_text(&a.target()?).map_err(failed)?;
    let headings = notes::headings(&text);
    if a.flag("total") {
        return Ok(line(headings.len()));
    }
    match a.get("format") {
        None | Some("tree") => Ok(headings
            .iter()
            .map(|h| line(format!("{}{}", "  ".repeat(h.level - 1), h.title)))
            .collect()),
        Some("md") => Ok(headings
            .iter()
            .map(|h| line(format!("{} {}", "#".repeat(h.level), h.title)))
            .collect()),
        Some("json") => Ok(line(serde_json::Value::from(
            headings
                .iter()
                .map(|h| serde_json::json!({"level": h.level, "line": h.line, "title": h.title}))
                .collect::<Vec<_>>(),
        ))),
        Some(other) => Err(Error::Usage(format!("unknown format `{other}`"))),
    }
}

/// ลิงก์ขาออกของทุกโน้ต: (ต้นทาง, ข้อความเป้าหมาย, ไฟล์ปลายทางถ้าพบ)
fn link_graph(a: &Args) -> Result<Vec<(PathBuf, String, Option<PathBuf>)>> {
    let files = a.markdown()?;
    let mut out = Vec::new();
    for source in &files {
        let document = a.store.read(source).map_err(failed)?;
        for link in document.links {
            let found = bl1z_core::overview::link_target(&a.store, &files, source, &link.target);
            if let Some(target) = found {
                out.push((source.clone(), link.target, target));
            }
        }
    }
    Ok(out)
}

fn links(a: &Args) -> Result {
    let document = a.store.read(&a.target()?).map_err(failed)?;
    Ok(a.list(document.links.into_iter().map(|l| l.target)))
}

fn backlinks(a: &Args) -> Result {
    let wanted = a.target()?;
    let found = counted(
        link_graph(a)?
            .into_iter()
            .filter(|(source, _, target)| target.as_ref() == Some(&wanted) && source != &wanted)
            .map(|(source, ..)| source.display().to_string()),
    );
    counted_output(a, "path", found)
}

fn unresolved(a: &Args) -> Result {
    let missing: Vec<_> = link_graph(a)?
        .into_iter()
        .filter(|(.., target)| target.is_none())
        .collect();
    let counts = counted(missing.iter().map(|(_, name, _)| name.clone()));
    if !a.flag("verbose") {
        return counted_output(a, "link", counts);
    }
    let rows: BTreeSet<Vec<String>> = missing
        .into_iter()
        .map(|(source, name, _)| vec![name, source.display().to_string()])
        .collect();
    table(a, &["link", "source"], rows.into_iter().collect(), "tsv")
}

/// `incoming` = โน้ตที่ไม่มีใครลิงก์มา, ไม่งั้นโน้ตที่ไม่ลิงก์ไปไหน
fn unlinked(a: &Args, incoming: bool) -> Result {
    let linked: BTreeSet<PathBuf> = link_graph(a)?
        .into_iter()
        .filter_map(|(source, _, target)| {
            let target = target?;
            (target != source).then_some(if incoming { target } else { source })
        })
        .collect();
    Ok(a.list(
        a.markdown()?
            .into_iter()
            .filter(|p| !linked.contains(p))
            .map(|p| p.display().to_string()),
    ))
}

fn properties(a: &Args) -> Result {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    if a.has_target() {
        let document = a.store.read(&a.target()?).map_err(failed)?;
        if a.flag("total") {
            return Ok(line(document.frontmatter.len()));
        }
        return match a.get("format") {
            _ if document.frontmatter.is_empty() => Ok(String::new()),
            None | Some("yaml") => serde_yaml::to_string(&document.frontmatter).map_err(failed),
            Some("json") => Ok(line(
                serde_json::to_string(&document.frontmatter).map_err(failed)?,
            )),
            Some("tsv") => document
                .frontmatter
                .iter()
                .map(|(k, v)| Ok(line(format!("{k}\t{}", value_text(v)?))))
                .collect(),
            Some(other) => Err(Error::Usage(format!("unknown format `{other}`"))),
        };
    }
    for path in a.markdown()? {
        for key in a.store.read(&path).map_err(failed)?.frontmatter.into_keys() {
            *counts.entry(key).or_default() += 1;
        }
    }
    if let Some(name) = a.get("name") {
        return Ok(line(counts.get(name).copied().unwrap_or(0)));
    }
    let format = match a.get("format") {
        None | Some("yaml") => "text",
        Some(other) => other,
    };
    let with_count = a.flag("counts");
    let mut rows: Vec<_> = counts.into_iter().collect();
    match a.get("sort") {
        Some("count") => rows.sort_by_key(|(_, n)| std::cmp::Reverse(*n)),
        None | Some("name") => {}
        Some(other) => return Err(Error::Usage(format!("unknown sort `{other}`"))),
    }
    let headers: &[&str] = if with_count {
        &["name", "count"]
    } else {
        &["name"]
    };
    let rows = rows
        .into_iter()
        .map(|(k, n)| {
            let mut row = vec![k];
            if with_count {
                row.push(n.to_string());
            }
            row
        })
        .collect();
    if a.flag("total") || format != "text" {
        return table(a, headers, rows, format);
    }
    Ok(rows.iter().map(|r| line(r.join(": "))).collect())
}

fn aliases(a: &Args) -> Result {
    let mut rows = Vec::new();
    for path in a.targets()? {
        let document = a.store.read(&path).map_err(failed)?;
        let values = ["aliases", "alias"]
            .iter()
            .filter_map(|key| document.frontmatter.get(*key));
        for value in values {
            let items = match value {
                PropertyValue::Sequence(items) => items.clone(),
                other => vec![other.clone()],
            };
            for item in items.iter().filter_map(PropertyValue::as_str) {
                rows.push(if a.flag("verbose") {
                    format!("{item}\t{}", path.display())
                } else {
                    item.to_owned()
                });
            }
        }
    }
    Ok(a.list(rows))
}

fn value_text(value: &PropertyValue) -> Result {
    Ok(match value {
        PropertyValue::String(text) => text.clone(),
        other => serde_yaml::to_string(other)
            .map_err(failed)?
            .trim_end()
            .to_owned(),
    })
}

fn property_read(a: &Args) -> Result {
    let name = a.need("name")?;
    let document = a.store.read(&a.target()?).map_err(failed)?;
    let value = document
        .frontmatter
        .get(name)
        .ok_or_else(|| Error::Failed(format!("property not found: {name}")))?;
    value_text(value).map(line)
}

fn typed_value(value: &str, kind: &str) -> Result<PropertyValue> {
    let bad = || Error::Usage(format!("`{value}` is not a valid {kind}"));
    Ok(match kind {
        "text" => PropertyValue::String(value.to_owned()),
        "number" => match value.parse::<i64>() {
            Ok(n) => n.into(),
            Err(_) => value
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .ok_or_else(bad)?
                .into(),
        },
        "checkbox" => value.parse::<bool>().map_err(|_| bad())?.into(),
        "list" => PropertyValue::Sequence(
            value
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(|v| PropertyValue::String(v.to_owned()))
                .collect(),
        ),
        "date" | "datetime" => {
            let valid = if kind == "date" {
                value.len() == 10 && value.parse::<jiff::civil::Date>().is_ok()
            } else {
                value.parse::<jiff::civil::DateTime>().is_ok()
            };
            if !valid {
                return Err(bad());
            }
            PropertyValue::String(value.to_owned())
        }
        other => return Err(Error::Usage(format!("unknown type `{other}`"))),
    })
}

fn property_set(a: &Args) -> Result {
    let name = a.need("name")?;
    let value = typed_value(a.need("value")?, a.get("type").unwrap_or("text"))?;
    let mut document = a.store.read(&a.target()?).map_err(failed)?;
    document.frontmatter.insert(name.to_owned(), value);
    a.store.write(&document).map_err(failed)?;
    Ok(line(document.path.display()))
}

fn property_remove(a: &Args) -> Result {
    let name = a.need("name")?;
    let mut document = a.store.read(&a.target()?).map_err(failed)?;
    if document.frontmatter.remove(name).is_none() {
        return Err(Error::Failed(format!("property not found: {name}")));
    }
    a.store.write(&document).map_err(failed)?;
    Ok(line(document.path.display()))
}

fn templates(a: &Args) -> Result {
    Ok(a.list(
        a.markdown()?
            .into_iter()
            .filter(|p| p.starts_with(TEMPLATE_DIR))
            .map(|p| {
                p.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            }),
    ))
}

fn template_read(a: &Args) -> Result {
    let name = a.need("name")?;
    let body = a.store.read_text(&template_path(name)).map_err(failed)?;
    Ok(if a.flag("resolve") {
        notes::render_template(&body, a.get("title").unwrap_or(name))
    } else {
        body
    })
}

fn wordcount(a: &Args) -> Result {
    let text = a.store.read_text(&a.target()?).map_err(failed)?;
    // shortcut: นับคำด้วยช่องว่าง ภาษาไทยจะได้น้อยกว่าจริง ต้องมีตัวตัดคำเมื่อผู้ใช้ต้องการ
    let words = text.split_whitespace().count();
    let characters = text.chars().count();
    Ok(match (a.flag("words"), a.flag("characters")) {
        (true, false) => line(words),
        (false, true) => line(characters),
        _ => format!("words      {words}\ncharacters {characters}\n"),
    })
}

fn base_paths(a: &Args) -> Result<Vec<PathBuf>> {
    base_view::query::base_files(&a.root).map_err(failed)
}

fn bases(a: &Args) -> Result {
    Ok(a.list(base_paths(a)?.iter().map(|p| p.display().to_string())))
}

fn load_base(a: &Args) -> Result<BaseFile> {
    let path = if let Some(path) = a.get("path") {
        PathBuf::from(path)
    } else {
        let Some(name) = a.get("file") else {
            return read_base(a, &live::active_file(&a.root)?);
        };
        let all = base_paths(a)?;
        let stem = name.trim_end_matches(".base");
        let found = all
            .iter()
            .filter(|p| p.file_stem().is_some_and(|s| s == stem))
            .collect();
        one(found, name)?
    };
    read_base(a, &path)
}

fn read_base(a: &Args, path: &Path) -> Result<BaseFile> {
    let source = a.store.read_text(path).map_err(failed)?;
    BaseFile::parse(&source).map_err(|error| Error::Failed(format!("{}: {error}", path.display())))
}

fn base_create(a: &Args) -> Result {
    // ตรวจว่า base และวิวมีจริงก่อนสร้างโน้ต
    let base = load_base(a)?;
    if let Some(name) = a.get("view")
        && !base.views.iter().any(|v| v.name == name)
    {
        return Err(Error::Failed("view not found".into()));
    }
    // shortcut: สร้างที่รากของ vault ยังไม่อนุมานโฟลเดอร์/property จากตัวกรองของวิว
    let mut name = a.get("name").unwrap_or("Untitled").to_owned();
    let mut n = 1;
    while a.get("name").is_none() && a.root.join(markdown_name(&name)).exists() {
        name = format!("Untitled {n}");
        n += 1;
    }
    let path = markdown_name(&name);
    a.store
        .write_text(&path, &a.content().unwrap_or_default(), false)
        .map_err(failed)?;
    open_if_asked(a, &path)?;
    Ok(line(path.display()))
}

fn base_views(a: &Args) -> Result {
    let base = load_base(a)?;
    Ok(a.list(base.views.iter().map(|v| format!("{}\t{}", v.name, v.kind))))
}

fn base_query(a: &Args) -> Result {
    let base = load_base(a)?;
    let view = match a.get("view") {
        Some(name) => base.views.iter().find(|v| v.name == name),
        None => base.views.first(),
    }
    .ok_or_else(|| Error::Failed("view not found".into()))?;
    let budget = TableBudget::new(TABLE_EVAL_LIMIT);
    let (table, report) = base_view::query::run(&a.root, &base, view, &budget).map_err(failed)?;
    warn_skipped(report.skipped.iter());
    if !report.cell_errors.is_empty() {
        eprintln!("warning: {} formula cells failed", report.cell_errors.len());
    }
    let columns: Vec<String> = if view.order.is_empty() {
        table.columns.clone()
    } else {
        base.columns(view).into_iter().map(|(key, _)| key).collect()
    };
    render(&table, &columns, a.get("format").unwrap_or("json"))
}

fn render(table: &Table, columns: &[String], format: &str) -> Result {
    let cells = |row: &base_view::Row| -> Vec<String> {
        columns
            .iter()
            .map(|c| row.cells.get(c).cloned().unwrap_or_default())
            .collect()
    };
    match format {
        "json" => {
            let rows: Vec<serde_json::Value> = table
                .rows
                .iter()
                .map(|row| {
                    let mut object = serde_json::Map::new();
                    object.insert("path".into(), row.path.clone().into());
                    for (column, cell) in columns.iter().zip(cells(row)) {
                        object.insert(column.clone(), cell.into());
                    }
                    object.into()
                })
                .collect();
            Ok(line(serde_json::Value::from(rows)))
        }
        "csv" | "tsv" => {
            let mut writer = csv::WriterBuilder::new()
                .delimiter(if format == "csv" { b',' } else { b'\t' })
                .from_writer(Vec::new());
            writer.write_record(columns).map_err(failed)?;
            for row in &table.rows {
                writer.write_record(cells(row)).map_err(failed)?;
            }
            let bytes = writer.into_inner().map_err(failed)?;
            String::from_utf8(bytes).map_err(failed)
        }
        "md" => {
            let row = |values: &[String]| {
                let escaped: Vec<String> = values
                    .iter()
                    .map(|v| v.replace('|', "\\|").replace('\n', " "))
                    .collect();
                format!("| {} |\n", escaped.join(" | "))
            };
            let mut out = row(columns);
            out.push_str(&row(&vec!["---".to_owned(); columns.len()]));
            for r in &table.rows {
                out.push_str(&row(&cells(r)));
            }
            Ok(out)
        }
        "paths" => Ok(table.rows.iter().map(|r| line(&r.path)).collect()),
        other => Err(Error::Usage(format!("unknown format `{other}`"))),
    }
}
