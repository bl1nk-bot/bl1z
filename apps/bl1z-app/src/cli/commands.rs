//! คำสั่งที่ทำงานกับ vault: ตารางคำสั่งเดียวใช้ทั้งตรวจพารามิเตอร์ help และ autocomplete

use base_view::formula::{TableBudget, TABLE_EVAL_LIMIT};
use base_view::{BaseFile, Table};
use bl1z_core::notes::{self, TEMPLATE_DIR};
use bl1z_core::{DocumentStore, MarkerFile, PropertyValue, SourceSpec};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub enum Error {
    /// ใช้คำสั่งผิด
    Usage(String),
    /// คำสั่งถูกแต่ทำไม่สำเร็จ
    Failed(String),
}

type Result<T = String> = std::result::Result<T, Error>;

fn failed(error: impl std::fmt::Display) -> Error {
    Error::Failed(error.to_string())
}

pub struct Command {
    pub name: &'static str,
    /// พารามิเตอร์ลงท้ายด้วย `=`, ที่เหลือคือแฟล็ก
    pub params: &'static str,
    pub summary: &'static str,
    run: fn(&Args) -> Result,
}

macro_rules! commands {
    ($($name:literal, $params:literal, $summary:literal, $run:expr;)*) => {
        pub const COMMANDS: &[Command] = &[$(Command {
            name: $name, params: $params, summary: $summary, run: $run,
        }),*];
    };
}

commands! {
    "vault", "", "Show the vault in use", vault;
    "files", "folder= ext= total", "List files", |a| entries(a, false);
    "folders", "folder= total", "List folders", |a| entries(a, true);
    "file", "file= path=", "Show file info", file_info;
    "read", "file= path=", "Print a file", |a| a.store.read_text(&a.target()?).map_err(failed);
    "create", "name= path= content= template= overwrite", "Create a note", create;
    "append", "file= path= content= heading= inline", "Append to a file", |a| add(a, a.target()?, false);
    "prepend", "file= path= content= heading= inline", "Insert after frontmatter", |a| add(a, a.target()?, true);
    "move", "file= path= to=", "Move a file and update links", move_file;
    "rename", "file= path= name=", "Rename a file and update links", rename;
    "delete", "file= path=", "Move a file to .trash", delete;
    "daily", "", "Create today's daily note if missing and print its path", daily;
    "daily:path", "", "Print today's daily note path", |_| Ok(line(notes::daily_path().display()));
    "daily:read", "", "Print today's daily note", |a| a.store.read_text(&notes::daily_path()).map_err(failed);
    "daily:append", "content= heading= inline", "Append to the daily note", |a| add_daily(a, false);
    "daily:prepend", "content= heading= inline", "Prepend to the daily note", |a| add_daily(a, true);
    "search", "query= path= limit= format= total case", "Find matching files", search;
    "search:context", "query= path= limit= case", "Find matching lines (path:line: text)", search_context;
    "tasks", "file= path= status= done todo total daily", "List tasks (path:line: task)", tasks;
    "task", "file= path= line= ref= status= toggle done todo daily", "Show or update one task", task;
    "tags", "file= path= sort= counts total", "List tags", tags;
    "tag", "name= total", "Files that use a tag", tag;
    "outline", "file= path= total", "Show headings", outline;
    "links", "file= path= total", "Outgoing links", links;
    "backlinks", "file= path= total", "Files that link here", backlinks;
    "unresolved", "total", "Links with no target", unresolved;
    "orphans", "total", "Files with no incoming link", |a| unlinked(a, true);
    "deadends", "total", "Files with no outgoing link", |a| unlinked(a, false);
    "properties", "file= path= total", "List property names, or one file's properties", properties;
    "property:read", "file= path= name=", "Read a property", property_read;
    "property:set", "file= path= name= value= type=", "Set a property", property_set;
    "property:remove", "file= path= name=", "Remove a property", property_remove;
    "templates", "total", "List templates", templates;
    "template:read", "name= title= resolve", "Print a template", template_read;
    "bookmarks", "total", "Starred files of the app's vault", bookmarks;
    "wordcount", "file= path= words characters", "Count words and characters", wordcount;
    "bases", "total", "List .base files", bases;
    "base:views", "file= path=", "List views of a base", base_views;
    "base:query", "file= path= view= format=", "Run a view (json|csv|tsv|md|paths)", base_query;
}

pub fn find(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.name == name)
}

struct Args {
    root: PathBuf,
    store: DocumentStore,
    values: BTreeMap<String, String>,
    flags: BTreeSet<String>,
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
    for command in COMMANDS {
        let _ = writeln!(out, "    {:<16} {}", command.name, command.summary);
    }
    out.push_str(
        "    eval             Evaluate a formula\n    repl             Formula calculator\n    functions        List formula functions\n    version          Print version\n    help [command]   Show help\n",
    );
    Ok(out)
}

fn unknown(name: &str) -> Error {
    let mut names: Vec<&str> = COMMANDS.iter().map(|c| c.name).collect();
    names.extend(["eval", "repl", "functions", "version", "help"]);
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
    let root = match vault {
        Some(path) => PathBuf::from(path),
        None if Path::new(".obsidian").is_dir() => PathBuf::from("."),
        None => bl1z_core::config::workspace_root()
            .map_err(Error::Failed)?
            .unwrap_or_else(|| PathBuf::from(".")),
    };
    root.canonicalize()
        .map_err(|error| Error::Failed(format!("vault {}: {error}", root.display())))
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
    for arg in &args[1..] {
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
    let root = vault_root(vault)?;
    let store = DocumentStore::new(root.clone());
    (command.run)(&Args {
        root,
        store,
        values,
        flags,
    })
}

impl Args {
    fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    fn need(&self, key: &str) -> Result<&str> {
        self.get(key)
            .ok_or_else(|| Error::Usage(format!("missing required parameter `{key}=`")))
    }

    fn flag(&self, name: &str) -> bool {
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
        self.get("file").is_some() || self.get("path").is_some()
    }

    /// ไฟล์จาก `path=` (ตรงตัว) หรือ `file=` (ชื่อแบบ wikilink ต้องไม่กำกวม)
    fn target(&self) -> Result<PathBuf> {
        if let Some(path) = self.get("path") {
            return Ok(PathBuf::from(path));
        }
        let name = self
            .get("file")
            .ok_or_else(|| Error::Usage("specify `file=<name>` or `path=<path>`".into()))?;
        let files = self.markdown()?;
        one(notes::resolve(&files, name), name)
    }

    fn markdown(&self) -> Result<Vec<PathBuf>> {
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
    fn list(&self, items: impl IntoIterator<Item = impl std::fmt::Display>) -> String {
        let lines: Vec<String> = items.into_iter().map(line).collect();
        if self.flag("total") {
            line(lines.len())
        } else {
            lines.concat()
        }
    }
}

fn line(value: impl std::fmt::Display) -> String {
    format!("{value}\n")
}

fn one(found: Vec<&PathBuf>, name: &str) -> Result<PathBuf> {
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

fn vault(a: &Args) -> Result {
    Ok(line(a.root.display()))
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
    Ok(line(path.display()))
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

fn daily(a: &Args) -> Result {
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
    add(a, notes::daily_path(), prepend)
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
    let entry = a.store.trash(&a.target()?).map_err(failed)?;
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
    let mut out = String::new();
    for (path, number, text) in matching_lines(a)? {
        files.insert(path.clone());
        if files.len() > max {
            break;
        }
        let _ = writeln!(out, "{}:{number}: {text}", path.display());
    }
    Ok(out)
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
    let mut out = Vec::new();
    for (path, text) in a.texts(files)? {
        for task in notes::tasks(&text) {
            let wanted = (!a.flag("done") || task.is_done())
                && (!a.flag("todo") || task.status == ' ')
                && a.get("status").is_none_or(|s| s.chars().eq([task.status]));
            if wanted {
                out.push(task_line(&path, &task));
            }
        }
    }
    Ok(a.list(out))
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

fn tags(a: &Args) -> Result {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (_, tag) in tagged(a, a.targets()?)? {
        *counts.entry(tag).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    match a.get("sort") {
        Some("count") => counts.sort_by_key(|(_, n)| std::cmp::Reverse(*n)),
        None | Some("name") => {}
        Some(other) => return Err(Error::Usage(format!("unknown sort `{other}`"))),
    }
    Ok(a.list(counts.into_iter().map(|(tag, n)| {
        if a.flag("counts") {
            format!("{tag}\t{n}")
        } else {
            tag
        }
    })))
}

fn tag(a: &Args) -> Result {
    let wanted = a.need("name")?.trim_start_matches('#');
    let mut found: Vec<String> = tagged(a, a.markdown()?)?
        .into_iter()
        .filter(|(_, tag)| tag == wanted)
        .map(|(path, _)| path.display().to_string())
        .collect();
    // total = จำนวนครั้งที่พบ, รายการ = ไฟล์ไม่ซ้ำ
    if !a.flag("total") {
        found.dedup();
    }
    Ok(a.list(found))
}

fn outline(a: &Args) -> Result {
    let text = a.store.read_text(&a.target()?).map_err(failed)?;
    Ok(a.list(
        notes::headings(&text)
            .into_iter()
            .map(|h| format!("{}{}", "  ".repeat(h.level - 1), h.title)),
    ))
}

/// ลิงก์ขาออกของทุกโน้ต: (ต้นทาง, ข้อความเป้าหมาย, ไฟล์ปลายทางถ้าพบ)
fn link_graph(a: &Args) -> Result<Vec<(PathBuf, String, Option<PathBuf>)>> {
    let files = a.markdown()?;
    let mut out = Vec::new();
    for source in &files {
        let document = a.store.read(source).map_err(failed)?;
        for link in document.links {
            let name = link.target.split('#').next().unwrap_or_default();
            if name.contains("://") || name.starts_with("mailto:") {
                continue;
            }
            let target = if name.is_empty() {
                Some(source.clone())
            } else if let Some(found) = notes::resolve(&files, name).first() {
                Some((*found).clone())
            } else {
                // ไฟล์แนบที่ไม่ใช่โน้ต (รูป ฯลฯ) อ้างด้วย path
                let path = PathBuf::from(name);
                a.store.has_file(&path).then_some(path)
            };
            out.push((source.clone(), link.target, target));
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
    let found: BTreeSet<_> = link_graph(a)?
        .into_iter()
        .filter(|(source, _, target)| target.as_ref() == Some(&wanted) && source != &wanted)
        .map(|(source, ..)| source.display().to_string())
        .collect();
    Ok(a.list(found))
}

fn unresolved(a: &Args) -> Result {
    let found: BTreeSet<_> = link_graph(a)?
        .into_iter()
        .filter(|(.., target)| target.is_none())
        .map(|(_, name, _)| name)
        .collect();
    Ok(a.list(found))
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
    if a.has_target() {
        let document = a.store.read(&a.target()?).map_err(failed)?;
        if a.flag("total") {
            return Ok(line(document.frontmatter.len()));
        }
        if document.frontmatter.is_empty() {
            return Ok(String::new());
        }
        return serde_yaml::to_string(&document.frontmatter).map_err(failed);
    }
    let mut names = BTreeSet::new();
    for path in a.markdown()? {
        names.extend(a.store.read(&path).map_err(failed)?.frontmatter.into_keys());
    }
    Ok(a.list(names))
}

fn property_read(a: &Args) -> Result {
    let name = a.need("name")?;
    let document = a.store.read(&a.target()?).map_err(failed)?;
    let value = document
        .frontmatter
        .get(name)
        .ok_or_else(|| Error::Failed(format!("property not found: {name}")))?;
    Ok(line(match value {
        PropertyValue::String(text) => text.clone(),
        other => serde_yaml::to_string(other)
            .map_err(failed)?
            .trim_end()
            .to_owned(),
    }))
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

// อ่านอย่างเดียว: แอปถือ markers ในหน่วยความจำและจะเขียนทับสิ่งที่ CLI เพิ่ม
fn bookmarks(a: &Args) -> Result {
    let app_vault = bl1z_core::config::workspace_root()
        .map_err(Error::Failed)?
        .and_then(|root| root.canonicalize().ok());
    if app_vault.as_ref() != Some(&a.root) {
        return Err(Error::Failed(
            "bookmarks belong to the app's vault (settings.json workspace.root)".into(),
        ));
    }
    let markers = MarkerFile::open(bl1z_core::config::config_dir().join("markers.json"));
    if let Some(error) = markers.load_error() {
        return Err(Error::Failed(error.to_owned()));
    }
    Ok(a.list(
        markers
            .store()
            .starred_paths()
            .into_iter()
            .filter(|p| a.store.has_file(Path::new(p))),
    ))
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
        let name = a
            .get("file")
            .ok_or_else(|| Error::Usage("specify `file=<name>` or `path=<path>`".into()))?;
        let all = base_paths(a)?;
        let stem = name.trim_end_matches(".base");
        let found = all
            .iter()
            .filter(|p| p.file_stem().is_some_and(|s| s == stem))
            .collect();
        one(found, name)?
    };
    let source = a.store.read_text(&path).map_err(failed)?;
    BaseFile::parse(&source).map_err(|error| Error::Failed(format!("{}: {error}", path.display())))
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
