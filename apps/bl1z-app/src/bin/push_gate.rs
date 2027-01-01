//! ตัวจับ `git push` ของ hook PreToolUse (แทนส่วน Python ที่เคยอยู่ใน scripts/claude-pre-push-gate.sh)
//! อ่าน payload ของ hook จาก stdin แล้วพิมพ์โฟลเดอร์ที่คำสั่งรันอยู่ ถ้าคำสั่งนั้นมี git push
//! ไม่ใช่ push พิมพ์ว่าง; payload ที่อ่านไม่ได้ออกด้วยรหัส 1 (hook จะบล็อก)

use std::io::Read;
use std::process::{Command, ExitCode};

const TAKES_VALUE: &[&str] = &["-C", "-c", "--git-dir", "--work-tree", "--namespace"];
/// คำสั่งหน้าที่รันคำสั่งอื่นต่อ (มี option ของตัวเองได้)
const PREFIX: &[&str] = &[
    "sudo", "env", "command", "time", "nohup", "exec", "xargs", "nice", "eval", "timeout",
];
const KEYWORDS: &[&str] = &[
    "if", "then", "do", "else", "elif", "while", "until", "!", "{",
];
const SHELL_C: &[&str] = &[
    "bash", "sh", "zsh", "dash", "ksh", "ksh93", "mksh", "ash", "fish", "su", "runuser", "sg",
    "flock", "script",
];
/// ตัวคั่นคำสั่งของ shell (ไม่รวม <>)
const SEPARATORS: &str = ";&|()";
/// อักขระเครื่องหมายที่ lexer แยกเป็น token ของมันเอง (punctuation_chars ของ shlex)
const PUNCT: &str = "();<>|&";

fn main() -> ExitCode {
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return ExitCode::from(1);
    }
    let Ok(payload) = serde_json::from_str::<serde_json::Value>(&input) else {
        return ExitCode::from(1);
    };
    let cwd = payload
        .get("cwd")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| std::env::var("CLAUDE_PROJECT_DIR").ok())
        .unwrap_or_else(|| ".".to_string());
    let Some(command) = payload
        .get("tool_input")
        .and_then(|t| t.get("command"))
        .and_then(serde_json::Value::as_str)
    else {
        return ExitCode::from(1);
    };
    let gate = Gate { cwd: cwd.clone() };
    if gate.pushes(command, 0) {
        println!("{cwd}");
    }
    ExitCode::SUCCESS
}

struct Gate {
    cwd: String,
}

impl Gate {
    /// คำสั่งนี้ push จริงหรือไม่ (รวมกรณีซ้อนใน shell, eval, $(...), alias ของ git)
    fn pushes(&self, cmd: &str, depth: usize) -> bool {
        let cmd = cmd.replace("\\\n", "");
        let chars: Vec<char> = cmd.chars().collect();
        let masked: Vec<char> = mask_quotes_and_comments(&chars).chars().collect();
        // ในคำพูดคู่ $(...) และ `...` ถูกรันทันที แม้อยู่ในคำพูดเดี่ยวครอบ
        for quoted in double_quoted_contents(&masked) {
            let quoted: Vec<char> = quoted.chars().collect();
            for sub in dollar_or_backtick_contents(&quoted) {
                if depth < 5 && self.pushes(&sub, depth + 1) {
                    return true;
                }
            }
        }
        let cmd = backticks_to_dollar_paren(&masked);
        let Ok(tokens) = lex(&cmd) else {
            // เครื่องหมายคำพูดไม่ปิด: แยกไม่ออก จึงเดาแบบกันไว้ก่อน
            return regex_fallback(&cmd);
        };
        for i in 0..tokens.len() {
            let tok = &tokens[i];
            // ข้อความที่ซ้อนคำสั่ง เช่น bash -c 'git push'
            if depth < 5 && tok.chars().any(char::is_whitespace) && runs_as_command(&tokens, i) {
                let inner = tok.replace('\u{1}', "$").replace('\u{2}', "`");
                if self.pushes(&inner, depth + 1) {
                    return true;
                }
            }
            if basename(tok) != "git" || !at_command_position(&tokens, i) {
                continue;
            }
            let mut j = i + 1;
            while j < tokens.len() && tokens[j].starts_with('-') {
                j += if TAKES_VALUE.contains(&tokens[j].as_str()) {
                    2
                } else {
                    1
                };
            }
            if j < tokens.len() && self.alias_pushes(&tokens[j], depth) {
                return true;
            }
        }
        false
    }

    /// ชื่อที่ตามหลัง git เป็น alias ที่สุดท้ายไปถึง push หรือไม่
    fn alias_pushes(&self, sub: &str, depth: usize) -> bool {
        if sub == "push" {
            return true;
        }
        if depth > 5 {
            return false;
        }
        let output = Command::new("git")
            .args(["-C", &self.cwd, "config", "--get", &format!("alias.{sub}")])
            .output();
        let value = match output {
            Ok(out) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
            Err(_) => return false,
        };
        if value.is_empty() {
            return false;
        }
        if let Some(shell) = value.strip_prefix('!') {
            return self.pushes(shell, depth + 1);
        }
        let first = value.split_whitespace().next().unwrap_or("");
        self.alias_pushes(first, depth + 1)
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `\bgit\b.*\bpush\b` (ใช้เมื่อแยกคำไม่ได้)
fn regex_fallback(cmd: &str) -> bool {
    let c: Vec<char> = cmd.chars().collect();
    let word_at = |word: &str, p: usize| -> bool {
        let w: Vec<char> = word.chars().collect();
        p + w.len() <= c.len()
            && c[p..p + w.len()] == w[..]
            && (p == 0 || !is_word(c[p - 1]))
            && (p + w.len() == c.len() || !is_word(c[p + w.len()]))
    };
    (0..c.len()).any(|p| word_at("git", p) && (p + 3..c.len()).any(|q| word_at("push", q)))
}

fn basename(s: &str) -> &str {
    s.rsplit('/').next().unwrap_or(s)
}

fn is_separator_run(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| SEPARATORS.contains(c))
}

/// `[;&|()]*[;&|][;&|()]*` ทั้งคำ (ต้องมีตัวคั่นที่ทำงานจริงอย่างน้อยหนึ่งตัว)
fn is_separator_token(s: &str) -> bool {
    is_separator_run(s) && s.chars().any(|c| ";&|".contains(c))
}

fn has_redirect(s: &str) -> bool {
    s.contains('<') || s.contains('>')
}

/// `\w+=.*`: ตัวแปรสภาพแวดล้อมนำหน้าคำสั่ง เช่น A=1
fn is_assignment(s: &str) -> bool {
    match s.split_once('=') {
        Some((name, _)) => !name.is_empty() && name.chars().all(is_word),
        None => false,
    }
}

/// `-[A-Za-z]*c` ทั้งคำ
fn is_short_c_flag(s: &str) -> bool {
    s.len() >= 2
        && s.starts_with('-')
        && s.ends_with('c')
        && s[1..s.len() - 1].chars().all(|c| c.is_ascii_alphabetic())
}

/// `-[A-Za-z]*c[A-Za-z]*` ทั้งคำ
fn is_c_flag(s: &str) -> bool {
    s.starts_with('-')
        && s.len() >= 2
        && s[1..].chars().all(|c| c.is_ascii_alphabetic())
        && s.contains('c')
}

/// token ที่ตำแหน่ง i อยู่ในตำแหน่งที่เป็นชื่อคำสั่ง (หลังตัวคั่น คำนำหน้า หรือ redirect)
fn at_command_position(t: &[String], i: usize) -> bool {
    let mut start = i;
    while start > 0 && !is_separator_run(&t[start - 1]) {
        start -= 1;
    }
    let mut k = start;
    while k < i {
        if !t[k].is_empty() && t[k].chars().all(|c| c.is_ascii_digit()) && has_redirect(&t[k + 1]) {
            k += 1; // เลข fd เช่น 2>&1
        } else if has_redirect(&t[k]) {
            k += 2; // redirect กับปลายทางของมัน
        } else if KEYWORDS.contains(&t[k].as_str()) || is_assignment(&t[k]) {
            k += 1;
        } else {
            return PREFIX.contains(&basename(&t[k]));
        }
    }
    k == i
}

/// ข้อความที่ตำแหน่ง i ถูกรันเป็นคำสั่งเมื่อส่งให้ shell -c, eval หรือมี $(...)
fn runs_as_command(t: &[String], i: usize) -> bool {
    let mut seg: Vec<(usize, String)> = Vec::new();
    let mut k = i as isize - 1;
    while k >= 0 && !is_separator_token(&t[k as usize]) {
        let tk = &t[k as usize];
        if tk.contains(')') {
            // $(...) นับเฉพาะเมื่อมันคือตัวคำสั่งเอง
            let mut j = k - 1;
            let mut open: i64 = 1;
            while j >= 0 && open != 0 {
                let token = &t[j as usize];
                open += token.matches(')').count() as i64 - token.matches('(').count() as i64;
                j -= 1;
            }
            if j >= 0 && t[j as usize] == "$" && !at_command_position(t, j as usize) {
                for (n, flag) in t.iter().enumerate().take(k as usize).skip(j as usize + 1) {
                    if is_short_c_flag(flag) {
                        seg.push((n, flag.clone()));
                    }
                }
                k = j;
                continue;
            }
        }
        seg.push((k as usize, tk.clone()));
        k -= 1;
    }
    let shell_c = seg.iter().any(|(n, x)| {
        SHELL_C.contains(&basename(x))
            || (x.len() > 1 && x.starts_with('$') && at_command_position(t, *n))
            || (x == "$" && at_command_position(t, *n))
    }) && seg.iter().any(|(_, x)| is_c_flag(x));
    shell_c || seg.first().is_some_and(|(_, x)| x == "eval") || t[i].contains("$(")
}

/// แยกคำแบบเดียวกับ shlex(posix=True, punctuation_chars=True, whitespace_split=True) ของ Python
/// `Err` เมื่อคำพูดไม่ปิดหรือ escape ค้าง
fn lex(cmd: &str) -> Result<Vec<String>, ()> {
    let mut lexer = Lexer {
        chars: cmd.chars().collect(),
        pos: 0,
        pushback: Vec::new(),
        state: ' ',
        token: String::new(),
    };
    let mut out = Vec::new();
    while let Some(tok) = lexer.read_token()? {
        out.push(tok);
    }
    Ok(out)
}

struct Lexer {
    chars: Vec<char>,
    pos: usize,
    pushback: Vec<char>,
    /// ' ' ว่าง, 'a' คำ, 'c' เครื่องหมาย, '\'' '"' ในคำพูด, '\\' escape, '\0' จบข้อมูล
    state: char,
    token: String,
}

impl Lexer {
    fn next_char(&mut self) -> Option<char> {
        if let Some(c) = self.pushback.pop() {
            return Some(c);
        }
        let c = self.chars.get(self.pos).copied();
        self.pos += 1;
        c
    }

    /// อ่านหนึ่งคำตามสถานะ (ตรงกับ shlex.read_token); `None` เมื่อจบ
    fn read_token(&mut self) -> Result<Option<String>, ()> {
        let mut quoted = false;
        let mut escaped_state = ' ';
        loop {
            let next = self.next_char();
            match self.state {
                '\0' => {
                    self.token.clear();
                    break;
                }
                ' ' => match next {
                    None => {
                        self.state = '\0';
                        break;
                    }
                    Some(c) if is_ws(c) => {
                        if !self.token.is_empty() || quoted {
                            break;
                        }
                    }
                    Some('\\') => {
                        escaped_state = 'a';
                        self.state = '\\';
                    }
                    Some(c) if PUNCT.contains(c) => {
                        self.token.push(c);
                        self.state = 'c';
                    }
                    Some(c @ ('\'' | '"')) => {
                        self.state = c;
                    }
                    Some(c) => {
                        self.token.push(c);
                        self.state = 'a';
                    }
                },
                q @ ('\'' | '"') => {
                    quoted = true;
                    let Some(c) = next else {
                        return Err(());
                    };
                    if c == q {
                        self.state = 'a';
                    } else if c == '\\' && q == '"' {
                        escaped_state = q;
                        self.state = '\\';
                    } else {
                        self.token.push(c);
                    }
                }
                '\\' => {
                    let Some(c) = next else {
                        return Err(());
                    };
                    let in_quotes = escaped_state == '\'' || escaped_state == '"';
                    if in_quotes && c != '\\' && c != escaped_state {
                        self.token.push('\\');
                    }
                    self.token.push(c);
                    self.state = escaped_state;
                }
                _ => {
                    // 'a' และ 'c'
                    let Some(c) = next else {
                        self.state = '\0';
                        break;
                    };
                    if is_ws(c) {
                        self.state = ' ';
                        if !self.token.is_empty() || quoted {
                            break;
                        }
                        continue;
                    }
                    if self.state == 'c' {
                        if PUNCT.contains(c) {
                            self.token.push(c);
                        } else {
                            self.pushback.push(c);
                            self.state = ' ';
                            break;
                        }
                    } else if c == '\'' || c == '"' {
                        self.state = c;
                    } else if c == '\\' {
                        escaped_state = 'a';
                        self.state = '\\';
                    } else if !PUNCT.contains(c) {
                        self.token.push(c);
                    } else {
                        self.pushback.push(c);
                        self.state = ' ';
                        if !self.token.is_empty() || quoted {
                            break;
                        }
                    }
                }
            }
        }
        let result = std::mem::take(&mut self.token);
        if !quoted && result.is_empty() {
            return Ok(None);
        }
        Ok(Some(result))
    }
}

fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

/// ตรงกับ `"(?:\\.|[^"\\])*"` ที่ตำแหน่ง start: คืนเนื้อในและตำแหน่งหลังเครื่องหมายคำพูดปิด
fn scan_double_quoted(s: &[char], start: usize) -> Option<(usize, usize)> {
    let mut j = start + 1;
    while j < s.len() {
        match s[j] {
            '\\' => {
                if j + 1 < s.len() && s[j + 1] != '\n' {
                    j += 2;
                } else {
                    return None;
                }
            }
            '"' => return Some((start + 1, j)),
            _ => j += 1,
        }
    }
    None
}

/// แทนคอมเมนต์/ในคำพูดเดี่ยวตามกติกาเดิม: คอมเมนต์หายไป, `$(` และ `` ` `` ในคำพูดเดี่ยวถูกซ่อน
fn mask_quotes_and_comments(s: &[char]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c == '"' {
            if let Some((_, close)) = scan_double_quoted(s, i) {
                // ต้องกินเครื่องหมายปิดด้วย ไม่งั้นคำพูดถัดไปจะถูกจับคู่ผิด
                out.extend(&s[i..=close]);
                i = close + 1;
                continue;
            }
        }
        if c == '\\' && i + 1 < s.len() && s[i + 1] != '\n' {
            let mut end = i + 2;
            if end < s.len() && s[end] == '#' {
                end += 1;
            }
            out.extend(&s[i..end]);
            i = end;
            continue;
        }
        if c == '\'' {
            if let Some(close) = s[i + 1..].iter().position(|&x| x == '\'') {
                let end = i + 1 + close + 1;
                let piece: String = s[i..end].iter().collect();
                out.push_str(&piece.replace("$(", "\u{1}(").replace('`', "\u{2}"));
                i = end;
                continue;
            }
        }
        if c == '#' && (i == 0 || is_comment_lead(s[i - 1])) {
            i = s[i..]
                .iter()
                .position(|&x| x == '\n')
                .map_or(s.len(), |p| i + p);
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// ตัวอักษรก่อน # ที่ทำให้ # เป็นคอมเมนต์ได้ (ช่องว่างหรือตัวคั่น)
fn is_comment_lead(c: char) -> bool {
    c.is_whitespace() || SEPARATORS.contains(c)
}

fn double_quoted_contents(s: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        if s[i] == '"' {
            if let Some((start, end)) = scan_double_quoted(s, i) {
                out.push(s[start..end].iter().collect());
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// เนื้อใน `$(...)` (ไม่มีวงเล็บซ้อน) หรือ `` `...` `` ที่พบในข้อความ
fn dollar_or_backtick_contents(s: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        if s[i] == '$' && s.get(i + 1) == Some(&'(') {
            let mut j = i + 2;
            while j < s.len() && s[j] != '(' && s[j] != ')' {
                j += 1;
            }
            if j < s.len() && s[j] == ')' {
                out.push(s[i + 2..j].iter().collect());
                i = j + 1;
                continue;
            }
        } else if s[i] == '`' {
            if let Some(close) = s[i + 1..].iter().position(|&x| x == '`') {
                out.push(s[i + 1..i + 1 + close].iter().collect());
                i = i + 1 + close + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// `` `...` `` เป็น `$(...)` และเปลี่ยนขึ้นบรรทัดใหม่เป็นตัวคั่น
fn backticks_to_dollar_paren(s: &[char]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < s.len() {
        if s[i] == '`' {
            if let Some(close) = s[i + 1..].iter().position(|&x| x == '`') {
                out.push_str("$(");
                out.extend(&s[i + 1..i + 1 + close]);
                out.push(')');
                i = i + 1 + close + 1;
                continue;
            }
        }
        out.push(s[i]);
        i += 1;
    }
    out.replace('\n', " ; ")
}

#[cfg(test)]
mod tests {
    use super::Gate;
    use std::path::Path;
    use std::process::Command;

    fn gate() -> Gate {
        Gate {
            cwd: ".".to_string(),
        }
    }

    const PUSH: &[&str] = &[
        "git push",
        "git -C x push",
        "bash -c 'git push'",
        "bash -lc 'git push'",
        "git \\\npush",
        "git push \\\n  origin x",
        "{ git push; }",
        "if false; then :; elif git push; then :; fi",
        "eval git push",
        "eval 'git push'",
        "bash -cx 'git push'",
        "bash -ce 'git push'",
        "sh -c -x 'git push'",
        "bash -c 'echo $(git push)'",
        "bash -c 'echo `git push`'",
        "bash 2>&1 -c 'git push'",
        "bash &>/tmp/o -c 'git push'",
        "env X=1 $SHELL -c 'git push'",
        "bash $(echo -c) 'git push'",
        "echo a\\ #; git push",
        "fish -c 'git push'",
        "ash -c 'git push'",
        "mksh -c 'git push'",
        "ksh93 -c 'git push'",
        "flock /tmp/l -c 'git push'",
        "script -c 'git push'",
        "sg wheel -c 'git push'",
        "runuser -c 'git push'",
        "$SHELL -c 'git push'",
        "${SHELL} -c 'git push'",
        "$(command -v bash) -c 'git push'",
        "bash -c \"echo '$(git push)'\"",
        "echo \"'`git push`'\"",
        "sudo -E git push",
        "env -i git push",
        "nice -n 5 git push",
        "timeout 60 git push",
        "/usr/bin/env git push",
        ">log git push",
        "2>&1 git push",
        "A=1 git push",
        r#"echo "$(git push)""#,
        r#"echo "`git push`""#,
        "echo `git push`",
        "a; git push",
    ];

    const NOT_PUSH: &[&str] = &[
        r#"echo "git push""#,
        r#"git commit -m "git push""#,
        "grep -r 'git push' .",
        "echo git push",
        "git status",
        "a; echo git push",
        "grep -rc 'git push' .",
        "echo $(which bash) -c 'git push'",
        r#"git -c "$cfg" commit -m "git push later""#,
        "echo ok # \"$(git push)\"",
        "echo ok # `git push`",
        "echo '`git push`'",
        "echo '$(git push)'",
        "echo '\"$(git push)\"'",
    ];

    #[test]
    fn commands_that_push_are_caught() {
        let bad: Vec<&str> = PUSH
            .iter()
            .copied()
            .filter(|c| !gate().pushes(c, 0))
            .collect();
        assert!(bad.is_empty(), "ควรจับ: {bad:#?}");
    }

    #[test]
    fn commands_that_do_not_push_pass() {
        let bad: Vec<&str> = NOT_PUSH
            .iter()
            .copied()
            .filter(|c| gate().pushes(c, 0))
            .collect();
        assert!(bad.is_empty(), "ไม่ควรจับ: {bad:#?}");
    }

    #[test]
    fn git_aliases_that_reach_push_are_caught() {
        let repo = std::env::temp_dir().join(format!("bl1z-push-gate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        let ok = Command::new("git")
            .arg("init")
            .arg("-q")
            .arg(&repo)
            .status()
            .unwrap();
        assert!(ok.success());
        for (name, value) in [
            ("zz-p", "push"),
            ("zz-pp", "zz-p -f"),
            ("zz-sh", "!git push"),
            ("zz-st", "status"),
        ] {
            let ok = Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["config", &format!("alias.{name}"), value])
                .status()
                .unwrap();
            assert!(ok.success());
        }
        let gate = Gate {
            cwd: repo.to_string_lossy().into_owned(),
        };
        for alias in ["zz-p", "zz-pp", "zz-sh"] {
            assert!(
                gate.pushes(&format!("git {alias}"), 0),
                "ควรจับ alias: {alias}"
            );
        }
        assert!(!gate.pushes("git zz-st", 0), "ไม่ควรจับ alias: zz-st");
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn push_gate_is_registered_on_bash_hook() {
        let settings_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.claude/settings.json");
        let text = std::fs::read_to_string(settings_path).expect("read settings");
        let settings: serde_json::Value = serde_json::from_str(&text).expect("parse settings");
        let registered = settings["hooks"]["PreToolUse"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["matcher"] == "Bash")
            .flat_map(|e| e["hooks"].as_array().cloned().unwrap_or_default())
            .any(|h| {
                h["command"]
                    .as_str()
                    .is_some_and(|c| c.contains("claude-pre-push-gate.sh"))
            });
        assert!(registered, "ยังไม่ได้ลงทะเบียน hook ใน .claude/settings.json");
    }
}
