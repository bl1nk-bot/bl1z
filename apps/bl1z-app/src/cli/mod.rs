//! คำสั่ง CLI ของแอป bl1z (ประมวลสูตรผ่านเอนจิน `bl1z`)
//!
//! รูปแบบตามแบบ cargo: คำสั่งย่อยมี `-h/--help` และ `-V/--version`
//! รหัสออก 0 = สำเร็จ, 1 = สูตรผิด, 2 = ใช้คำสั่งผิด

use bl1z::builtins;
use bl1z::context::Context;
use bl1z::functions::FunctionRegistry;
use bl1z::value::Value;
use bl1z::{evaluate, parse, tokenize};
use std::io::{BufRead, IsTerminal};

mod commands;
mod extras;
mod line;
mod live;
pub mod plugin;
mod tui;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const EVAL_HELP: &str = "\
Evaluate a formula and print the result

USAGE:
    bl1z eval [OPTIONS] <FORMULA>

ARGS:
    <FORMULA>    The formula to evaluate

OPTIONS:
    -v, --var <NAME=VALUE>    Set a context variable (can be repeated)
    -p, --plugin <PATH>       Load a JSON plugin manifest (can be repeated)
    -h, --help                Print help

EXAMPLES:
    bl1z eval 'sum([1, 2, 3]) > 5'
    bl1z eval -v rate=0.2 '1000 * (1 - rate)'
    bl1z eval -p examples/plugins/math_extra.json 'mod(10, 3)'
";

const REPL_HELP: &str = "\
Interactive calculator — type a formula, get the answer.

USAGE:
    bl1z repl [OPTIONS]

OPTIONS:
    -v, --var <NAME=VALUE>    Set a context variable (can be repeated)
    -p, --plugin <PATH>       Load a JSON plugin manifest (can be repeated)
    -h, --help                Print help

EXAMPLES:
    bl1z repl               open the calculator
    echo '1 + 2' | bl1z repl  evaluate piped lines (no prompt)
    printf 'sqrt(144)\\n' | bl1z repl -v x=10
";

const FUNCTIONS_HELP: &str = "\
List all available built-in functions

USAGE:
    bl1z functions [OPTIONS]

OPTIONS:
    -h, --help    Print help
";

/// เปิด TUI (ไม่มีคำสั่ง)
pub fn terminal_ui(vault: Option<String>) -> std::process::ExitCode {
    tui::run(vault)
}

pub fn run(args: &[String]) -> std::process::ExitCode {
    // `vault=` ต้องมาก่อนคำสั่ง
    let vault = args.first().and_then(|a| a.strip_prefix("vault="));
    let args = &args[usize::from(vault.is_some())..];
    match args.first() {
        Some(_) => dispatch(vault, args),
        None => tui::run(vault.map(str::to_owned)),
    }
}

/// รันคำสั่งเดี่ยวหนึ่งคำสั่ง
fn dispatch(vault: Option<&str>, args: &[String]) -> std::process::ExitCode {
    let cmd = &args[0];
    match cmd.as_str() {
        "-h" | "--help" => dispatch(vault, &["help".to_owned()]),
        "-V" | "--version" => {
            println!("bl1z {VERSION}");
            std::process::ExitCode::SUCCESS
        }
        // `eval code=...` ตามเอกสาร; รูปแบบเดิม `eval <formula>` ยังใช้ได้
        "eval" if !args.iter().any(|a| a.starts_with("code=")) => cmd_eval(&args[1..]),
        "repl" => cmd_repl(&args[1..]),
        "functions" => cmd_functions(&args[1..]),
        // `plugin id=...` ตามเอกสาร; คำสั่งย่อยเดิมยังใช้ได้
        "plugin" if !args.iter().any(|a| a.starts_with("id=")) => plugin::run(&args[1..]),
        _ => commands::run(vault, args),
    }
}

/// ผลการอ่านตัวเลือก: (ตัวแปร, path ของปลั๊กอิน, สูตรที่ส่งมาเป็นตำแหน่ง, ขอความช่วยเหลือหรือไม่)
type ParseOutcome = (Vec<(String, Value)>, Vec<String>, Option<String>, bool);

/// อ่านตัวเลือกที่ใช้ร่วมกันทุกคำสั่ง
fn parse_args(args: &[String], allow_formula: bool) -> Result<ParseOutcome, String> {
    let mut vars = Vec::new();
    let mut plugins = Vec::new();
    let mut formula = None;
    let mut help = false;
    let mut positional_only = false;

    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => help = true,
            "-v" | "--var" => {
                let Some(spec) = it.next() else {
                    return Err(format!("option `{a}` requires a value"));
                };
                let (name, val) = spec
                    .split_once('=')
                    .ok_or_else(|| format!("`{spec}` ต้องเป็น NAME=VALUE"))?;
                vars.push((name.to_string(), parse_value(val)));
            }
            "-p" | "--plugin" => {
                let Some(path) = it.next() else {
                    return Err(format!("option `{a}` requires a value"));
                };
                plugins.push(path.clone());
            }
            "--" => positional_only = true,
            s if positional_only
                || (!s.starts_with('-') || s.len() == 1 || s.parse::<f64>().is_ok()) =>
            {
                if formula.is_some() {
                    return Err(format!("unexpected argument `{s}`"));
                }
                formula = Some(s.to_string());
            }
            s => return Err(format!("unknown option `{s}`")),
        }
    }
    if allow_formula && formula.is_none() && !help {
        return Err("missing required argument `<FORMULA>`".to_string());
    }
    if let Some(f) = formula.as_ref().filter(|_| !allow_formula && !help) {
        return Err(format!(
            "unexpected positional argument `{f}` — use `bl1z eval` for formulas"
        ));
    }
    Ok((vars, plugins, formula, help))
}

/// แปลง NAME=VALUE ค่าเป็น true/false/null, ตัวเลข หรือข้อความ
fn parse_value(s: &str) -> Value {
    match s {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        "null" => Value::Null,
        _ => match s.parse::<f64>() {
            Ok(n) => Value::Number(n),
            Err(_) => Value::String(s.to_string()),
        },
    }
}

/// สร้าง registry จากฟังก์ชันในตัวบวกกับปลั๊กอินที่ส่งมาด้วย `-p` (ปลั๊กอินที่ติดตั้งไว้จัดการด้วยคำสั่ง plugin)
fn build_registry(plugins: &[String]) -> Result<FunctionRegistry, bl1z::FormulaError> {
    let mut registry = FunctionRegistry::new();
    builtins::register_all(&mut registry);
    for path in plugins {
        let plugin = bl1z::load_json_plugin(path)?;
        plugin.register_into(&mut registry)?;
    }
    Ok(registry)
}

/// ประมวลสูตรหนึ่งบรรทัดด้วย registry และ context ที่ใช้ร่วมกัน
fn evaluate_line(
    line: &str,
    registry: &FunctionRegistry,
    ctx: &Context,
) -> Result<Value, bl1z::FormulaError> {
    let tokens = tokenize(line)?;
    let ast = parse(&tokens)?;
    evaluate(&ast, ctx, registry)
}

fn cmd_eval(args: &[String]) -> std::process::ExitCode {
    match parse_args(args, true) {
        Err(msg) => {
            eprintln!("error: {msg}\n\n{EVAL_HELP}");
            std::process::ExitCode::from(2)
        }
        Ok((vars, plugins, formula, help)) => {
            if help {
                print!("{EVAL_HELP}");
                return std::process::ExitCode::SUCCESS;
            }
            let formula = formula.expect("checked by parse_args");
            let mut ctx = Context::new();
            for (name, val) in &vars {
                ctx.set(name, val.clone());
            }
            match build_registry(&plugins).and_then(|reg| evaluate_line(&formula, &reg, &ctx)) {
                Ok(v) => {
                    println!("{v}");
                    std::process::ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::ExitCode::from(1)
                }
            }
        }
    }
}

fn cmd_repl(args: &[String]) -> std::process::ExitCode {
    match parse_args(args, false) {
        Err(msg) => {
            eprintln!("error: {msg}\n\n{REPL_HELP}");
            std::process::ExitCode::from(2)
        }
        Ok((vars, plugins, _, help)) => {
            if help {
                print!("{REPL_HELP}");
                return std::process::ExitCode::SUCCESS;
            }
            let mut ctx = Context::new();
            for (name, val) in &vars {
                ctx.set(name, val.clone());
            }
            let registry = match build_registry(&plugins) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("error: {e}");
                    return std::process::ExitCode::from(1);
                }
            };
            // โหมดโต้ตอบ = stdin มี prompt; โหมด pipe = เงียบ
            // stdout redirect ไม่เปลี่ยนโหมด — แค่ข้าม prompt/banner
            let interactive = std::io::stdin().is_terminal();
            let show_ui = interactive && std::io::stdout().is_terminal();
            if show_ui {
                println!("bl1z {VERSION} — พิมพ์สูตรแล้วกด Enter (Ctrl-D หรือ `exit` เพื่อออก)");
            }
            let mut stdin = std::io::stdin().lock();
            let mut buf = String::new();
            let mut exit = std::process::ExitCode::SUCCESS;
            loop {
                if show_ui {
                    use std::io::Write;
                    print!("bl1z> ");
                    let _ = std::io::stdout().flush();
                }
                buf.clear();
                match stdin.read_line(&mut buf) {
                    Ok(0) => break, // Ctrl-D / EOF
                    Ok(_) => {}
                    Err(_) => break,
                }
                let trimmed = buf.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if interactive && matches!(trimmed, "exit" | "quit" | ":q") {
                    break;
                }
                match evaluate_line(trimmed, &registry, &ctx) {
                    Ok(v) => {
                        if show_ui {
                            println!("= {v}");
                        } else {
                            println!("{v}");
                        }
                    }
                    Err(e) => {
                        if show_ui {
                            println!("error: {e}");
                            exit = std::process::ExitCode::from(1);
                        } else {
                            eprintln!("error: {e}");
                            exit = std::process::ExitCode::from(1);
                        }
                    }
                }
            }
            exit
        }
    }
}

fn cmd_functions(args: &[String]) -> std::process::ExitCode {
    if args.is_empty() {
        let mut registry = FunctionRegistry::new();
        builtins::register_all(&mut registry);
        for name in registry.names() {
            println!("{name}");
        }
        return std::process::ExitCode::SUCCESS;
    }
    if args.len() == 1 && matches!(args[0].as_str(), "-h" | "--help") {
        print!("{FUNCTIONS_HELP}");
        return std::process::ExitCode::SUCCESS;
    }
    let a = &args[0];
    if a.starts_with('-') {
        eprintln!("error: unknown option `{a}`\n\n{FUNCTIONS_HELP}");
    } else {
        eprintln!("error: unexpected argument `{a}`\n\n{FUNCTIONS_HELP}");
    }
    std::process::ExitCode::from(2)
}

/// ประมวลสูตรของ `eval code=`
fn eval_code(code: &str) -> Result<String, String> {
    build_registry(&[])
        .and_then(|registry| evaluate_line(code, &registry, &Context::new()))
        .map(|value| value.to_string())
        .map_err(|error| error.to_string())
}

/// ระยะแก้ไขแบบ Levenshtein ใช้แค่แนะนำชื่อคำสั่งที่พิมพ์ผิด
pub(crate) fn edit_distance(a: &str, b: &str) -> usize {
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

/// หาคำสั่งที่ใกล้ที่สุดที่ระยะแก้ไขไม่เกิน 2 เพื่อแนะนำว่าคุณหมายถึงอะไร
pub(crate) fn suggest(cmd: &str, known: &[&'static str]) -> Option<&'static str> {
    let mut best: Option<(&str, usize)> = None;
    for k in known {
        let d = edit_distance(cmd, k);
        if d <= 2 && best.is_none_or(|(_, bd)| d < bd) {
            best = Some((k, d));
        }
    }
    best.map(|(k, _)| k)
}
