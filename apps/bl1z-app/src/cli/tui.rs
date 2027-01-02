//! TUI: พิมพ์คำสั่งได้โดยไม่ต้องมี `bl1z` นำหน้า; บรรทัดที่ไม่ใช่คำสั่งคือสูตร
//!
//! คีย์ลัด (Emacs), ประวัติ และ Ctrl+R มาจาก rustyline

use super::commands;
use rustyline::completion::Completer;
use rustyline::error::ReadlineError;
use rustyline::highlight::Highlighter;
use rustyline::hint::HistoryHinter;
use rustyline::history::DefaultHistory;
use rustyline::validate::Validator;
use rustyline::{CompletionType, Config, Context, Editor, Helper, Hinter};
use std::io::{BufRead, IsTerminal};
use std::process::ExitCode;

const EXTRA: &[&str] = &["functions", "help", "repl", "plugin", "exit", "quit"];

#[derive(Helper, Hinter)]
struct Commands {
    #[rustyline(Hinter)]
    hinter: HistoryHinter,
}

impl Highlighter for Commands {}
impl Validator for Commands {}

impl Completer for Commands {
    type Candidate = String;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<String>)> {
        Ok(complete(&line[..pos]))
    }
}

/// คำแรก = ชื่อคำสั่ง, คำถัดไป = พารามิเตอร์ของคำสั่งนั้น
fn complete(head: &str) -> (usize, Vec<String>) {
    let start = head.rfind(' ').map_or(0, |i| i + 1);
    let word = &head[start..];
    let candidates: Vec<&str> = if start == 0 {
        commands::all()
            .map(|c| c.name)
            .chain(EXTRA.iter().copied())
            .collect()
    } else {
        head.split(' ')
            .next()
            .and_then(commands::find)
            .map_or_else(Vec::new, |c| c.params.split(' ').collect())
    };
    let found = candidates
        .into_iter()
        .filter(|c| !c.is_empty() && c.starts_with(word))
        .map(str::to_owned)
        .collect();
    (start, found)
}

/// แยกคำแบบ shell: `"..."` และ `'...'` เก็บช่องว่างไว้
fn split(line: &str) -> Result<Vec<String>, &'static str> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    for c in line.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.get_or_insert_default().push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            None if c.is_whitespace() => words.extend(word.take()),
            None => word.get_or_insert_default().push(c),
        }
    }
    if quote.is_some() {
        return Err("missing closing quote");
    }
    words.extend(word);
    Ok(words)
}

fn formula(input: &str) -> bool {
    let value = super::build_registry(&[]).and_then(|registry| {
        super::evaluate_line(input, &registry, &bl1z::context::Context::new())
    });
    match value {
        Ok(value) => {
            println!("{value}");
            true
        }
        Err(error) => {
            eprintln!("error: {error}");
            false
        }
    }
}

/// `vault:open <dir>` สลับ vault ของ session
fn open_vault(vault: &mut Option<String>, name: Option<&String>) -> bool {
    let Some(name) = name.map(|n| n.trim_start_matches("name=")) else {
        eprintln!("error: usage: vault:open <dir>");
        return false;
    };
    match commands::vault_root(Some(name)) {
        Ok(root) => {
            println!("{}", root.display());
            // เก็บ path เต็ม ไม่ให้ความหมายเปลี่ยนตามโฟลเดอร์ปัจจุบัน
            *vault = Some(root.to_string_lossy().into_owned());
            true
        }
        Err(commands::Error::Failed(message) | commands::Error::Usage(message)) => {
            eprintln!("error: {message}");
            false
        }
    }
}

/// รันหนึ่งบรรทัด คืน `false` เมื่อผิดพลาด
fn run_line(vault: &mut Option<String>, input: &str) -> bool {
    let mut input = input;
    // `vault=` หน้าคำสั่งมีผลเฉพาะบรรทัดนั้น
    let mut line_vault = vault.clone();
    if input.starts_with("vault=") {
        let Ok(words) = split(input) else {
            eprintln!("error: missing closing quote");
            return false;
        };
        line_vault = Some(words[0]["vault=".len()..].to_owned());
        return run_words(line_vault.as_deref(), &words[1..]);
    }
    input = input.trim();
    let first = input.split_whitespace().next().unwrap_or_default();
    if commands::find(first).is_none() && !EXTRA.contains(&first) {
        // ไม่ใช่คำสั่ง = สูตร (เครื่องคิดเลขเดิมของ `bl1z`)
        return formula(input);
    }
    // สูตรของ eval ต้องคงเครื่องหมายคำพูดไว้ จึงไม่แยกคำแบบ shell
    if first == "eval" && !input.contains("code=") {
        return formula(input[first.len()..].trim());
    }
    match split(input) {
        Ok(words) if first == "vault:open" => open_vault(vault, words.get(1)),
        Ok(words) => run_words(line_vault.as_deref(), &words),
        Err(error) => {
            eprintln!("error: {error}");
            false
        }
    }
}

fn run_words(vault: Option<&str>, words: &[String]) -> bool {
    !words.is_empty() && super::dispatch(vault, words) == ExitCode::SUCCESS
}

/// เปิด TUI; stdin ที่ไม่ใช่เทอร์มินัล = รันทีละบรรทัดโดยไม่มี prompt
pub fn run(vault: Option<String>) -> ExitCode {
    let result = if std::io::stdin().is_terminal() {
        interactive(vault)
    } else {
        piped(vault)
    };
    result.unwrap_or_else(|error| {
        eprintln!("error: {error}");
        ExitCode::FAILURE
    })
}

fn piped(mut vault: Option<String>) -> rustyline::Result<ExitCode> {
    let mut exit = ExitCode::SUCCESS;
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if !line.trim().is_empty() && !run_line(&mut vault, line.trim()) {
            exit = ExitCode::FAILURE;
        }
    }
    Ok(exit)
}

fn interactive(mut vault: Option<String>) -> rustyline::Result<ExitCode> {
    let config = Config::builder()
        .completion_type(CompletionType::List)
        .auto_add_history(true)
        .build();
    let mut editor: Editor<Commands, DefaultHistory> = Editor::with_config(config)?;
    editor.set_helper(Some(Commands {
        hinter: HistoryHinter::new(),
    }));
    let history = bl1z_core::config::config_dir().join("cli_history");
    if history.exists() {
        if let Err(error) = editor.load_history(&history) {
            eprintln!("warning: cannot load history: {error}");
        }
    }
    println!(
        "bl1z {} — `help` for commands, Ctrl-D to quit",
        super::VERSION
    );
    loop {
        match editor.readline("bl1z> ") {
            Ok(line) => match line.trim() {
                "" => {}
                "exit" | "quit" | ":q" => break,
                input => {
                    run_line(&mut vault, input);
                }
            },
            Err(ReadlineError::Interrupted | ReadlineError::Eof) => break,
            Err(error) => return Err(error),
        }
    }
    if let Err(error) = std::fs::create_dir_all(bl1z_core::config::config_dir())
        .map_err(ReadlineError::from)
        .and_then(|()| editor.save_history(&history))
    {
        eprintln!("warning: cannot save history: {error}");
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::{complete, split};

    #[test]
    fn split_keeps_quoted_spaces() {
        assert_eq!(
            split(r#"create name="My Note" content='a "b"' x="""#).unwrap(),
            ["create", "name=My Note", "content=a \"b\"", "x="]
        );
        assert!(split("a \"b").is_err());
    }

    #[test]
    fn completes_commands_then_their_parameters() {
        assert!(complete("daily:").1.contains(&"daily:append".to_owned()));
        assert_eq!(complete("tasks do"), (6, vec!["done".to_owned()]));
        assert!(complete("vault:").1.contains(&"vault:open".to_owned()));
    }
}
