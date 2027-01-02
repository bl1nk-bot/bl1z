//! ตรวจระดับรีโพ (เดิมเป็นสคริปต์ Python ใน scripts/ และ tools/ รันโดย verify.sh)
//! - ไม่มี `#![allow(...)]` ระดับ crate ในโค้ด (clippy::allow_attributes มองไม่เห็นแบบ inner)
//! - ของที่ต้องตรึงจริง (gpui และ toolchain) ต้องเป็นเวอร์ชันแน่นอน
//!
//! ตั้ง `BL1Z_PINNING_STRICT=1` เพื่อให้ตรึง GitHub Actions กับ docker image ด้วย (ไม่บังคับปกติ)

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

// ---------- #![allow] ระดับ crate ----------

/// แทนคอมเมนต์/สตริง/อักขระด้วยช่องว่าง (คงบรรทัดใหม่) เพื่อไม่ให้ข้อความข้างในถูกนับเป็นโค้ด
fn blank_comments_and_strings(src: &str) -> Vec<char> {
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let starts = |i: usize, p: &str| {
        p.chars()
            .enumerate()
            .all(|(k, c)| chars.get(i + k) == Some(&c))
    };
    let mut out: Vec<char> = Vec::with_capacity(n);
    let blank = |out: &mut Vec<char>, a: usize, b: usize| {
        for &c in &chars[a..b] {
            out.push(if c == '\n' { '\n' } else { ' ' });
        }
    };
    let mut i = 0;
    while i < n {
        if starts(i, "//") {
            let j = chars[i..]
                .iter()
                .position(|&c| c == '\n')
                .map_or(n, |p| i + p);
            blank(&mut out, i, j);
            i = j;
        } else if starts(i, "/*") {
            let (mut depth, mut j) = (1, i + 2);
            while j < n && depth > 0 {
                if starts(j, "/*") {
                    depth += 1;
                    j += 2;
                } else if starts(j, "*/") {
                    depth -= 1;
                    j += 2;
                } else {
                    j += 1;
                }
            }
            blank(&mut out, i, j);
            i = j;
        } else if let Some((hashes, after_quote)) = raw_string_open(&chars, i) {
            let close: Vec<char> = std::iter::once('"')
                .chain(std::iter::repeat_n('#', hashes))
                .collect();
            let end = (after_quote..n.saturating_sub(close.len() - 1))
                .find(|&p| chars[p..p + close.len()] == close[..]);
            let j = end.map_or(n, |p| (p + close.len()).min(n));
            blank(&mut out, i, j);
            i = j;
        } else if chars[i] == '"' || starts(i, "b\"") {
            let mut j = i + if chars[i] == 'b' { 2 } else { 1 };
            while j < n && chars[j] != '"' {
                j += if chars[j] == '\\' { 2 } else { 1 };
            }
            let j = (j + 1).min(n);
            blank(&mut out, i, j);
            i = j;
        } else if let Some(end) = char_literal_end(&chars, i) {
            blank(&mut out, i, end);
            i = end;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// `b?r(#*)"` ที่ตำแหน่ง i: คืนจำนวน # และตำแหน่งหลังเครื่องหมายคำพูดเปิด
fn raw_string_open(chars: &[char], i: usize) -> Option<(usize, usize)> {
    let mut p = i;
    if chars.get(p) == Some(&'b') {
        p += 1;
    }
    if chars.get(p) != Some(&'r') {
        return None;
    }
    p += 1;
    let hash_start = p;
    while chars.get(p) == Some(&'#') {
        p += 1;
    }
    (chars.get(p) == Some(&'"')).then(|| (p - hash_start, p + 1))
}

/// `b?'(?:\\.[^']*|[^\\'])'` ที่ตำแหน่ง i: คืนตำแหน่งหลังอักขระ หรือ None
fn char_literal_end(chars: &[char], i: usize) -> Option<usize> {
    let mut p = i;
    if chars.get(p) == Some(&'b') {
        p += 1;
    }
    if chars.get(p) != Some(&'\'') {
        return None;
    }
    let first = *chars.get(p + 1)?;
    if first == '\\' {
        let escaped = *chars.get(p + 2)?;
        if escaped == '\n' {
            return None;
        }
        let close = (p + 3..chars.len()).find(|&q| chars[q] == '\'')?;
        return Some(close + 1);
    }
    if first != '\'' && chars.get(p + 2) == Some(&'\'') {
        return Some(p + 3);
    }
    None
}

/// `allow(...)` โดยตรง หรือเป็นรายการชั้นบนสุดใน cfg_attr (ไม่นับ token ที่ซ้อนในค่าอื่น)
fn is_allow(attr: &str) -> bool {
    let trimmed = attr.trim_start();
    if let Some(rest) = trimmed.strip_prefix("allow") {
        if rest.trim_start().starts_with('(') {
            return true;
        }
    }
    let Some(rest) = trimmed.strip_prefix("cfg_attr") else {
        return false;
    };
    let Some(args) = rest.trim_start().strip_prefix('(') else {
        return false;
    };
    let chars: Vec<char> = args.chars().collect();
    let mut parts: Vec<String> = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for &c in &chars {
        match c {
            '(' | '[' | '{' => {
                depth += 1;
                current.push(c);
            }
            ')' | ']' | '}' if depth > 0 => {
                depth -= 1;
                current.push(c);
            }
            ',' | ')' if depth == 0 => parts.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    parts.iter().skip(1).any(|p| is_allow(p))
}

/// บรรทัดของ `#![...]` ที่มี allow(...) อยู่ข้างใน
fn find_crate_allow(src: &str) -> Vec<usize> {
    let code = blank_comments_and_strings(src);
    let n = code.len();
    let mut hits = Vec::new();
    let mut i = 0;
    while i < n {
        let Some(after) = crate_attr_open(&code, i) else {
            i += 1;
            continue;
        };
        let (mut depth, mut j) = (1usize, after);
        while j < n && depth > 0 {
            match code[j] {
                '[' => depth += 1,
                ']' => depth -= 1,
                _ => {}
            }
            j += 1;
        }
        let body: String = code[after..j.saturating_sub(1).max(after)].iter().collect();
        if is_allow(&body) {
            hits.push(code[..i].iter().filter(|&&c| c == '\n').count() + 1);
        }
        i = after;
    }
    hits
}

/// `#\s*!\s*\[` ที่ตำแหน่ง i: คืนตำแหน่งหลัง `[`
fn crate_attr_open(code: &[char], i: usize) -> Option<usize> {
    if code.get(i) != Some(&'#') {
        return None;
    }
    let mut p = i + 1;
    while code.get(p).is_some_and(|c| c.is_whitespace()) {
        p += 1;
    }
    if code.get(p) != Some(&'!') {
        return None;
    }
    p += 1;
    while code.get(p).is_some_and(|c| c.is_whitespace()) {
        p += 1;
    }
    (code.get(p) == Some(&'[')).then_some(p + 1)
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_crate_level_allow_attributes() {
    let root = repo_root();
    let mut files = Vec::new();
    rust_files(&root.join("crates"), &mut files);
    rust_files(&root.join("apps"), &mut files);
    let mut found = Vec::new();
    for path in files {
        let text = fs::read_to_string(&path).expect("read rust source");
        for line in find_crate_allow(&text) {
            found.push(format!("{}:{line}", path.display()));
        }
    }
    assert!(
        found.is_empty(),
        "#![allow(...)] ระดับ crate ต้องไม่มี: {found:#?}"
    );
}

#[test]
fn crate_allow_detector_cases() {
    let cases: &[(&str, bool)] = &[
        (
            "#![cfg_attr(test, doc = stringify!(a, allow(dead_code)))]\n",
            false,
        ),
        (
            "#![cfg_attr(test, cfg_attr(unix, allow(dead_code)))]\n",
            true,
        ),
        ("#![cfg_attr(any(test, unix), allow(dead_code))]\n", true),
        ("#![allow(dead_code)]\n", true),
        ("#!\n[\n  allow\n  (dead_code)]\n", true),
        ("#![/* ] */ allow(dead_code)]\n", true),
        ("#![cfg_attr(test, allow(dead_code))]\n", true),
        (
            "#![expect(dead_code, reason = \"do not allow(x)\")]\n",
            false,
        ),
        (
            "#![expect(dead_code, reason = \"ok\")] // allow(y)\n",
            false,
        ),
        ("// #![allow(dead_code)]\n", false),
        ("#![doc = stringify!(allow(dead_code))]\n", false),
    ];
    for (src, want) in cases {
        assert_eq!(!find_crate_allow(src).is_empty(), *want, "{src:?}");
    }
}

// ---------- การตรึงเวอร์ชัน ----------

const API_PINNED: &[&str] = &["gpui-kit", "gpui_platform", "gpui_renderer_wgpu", "gpui"];

fn manifests(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .file_name()
            .is_some_and(|n| n == "target" || n == ".git")
        {
            continue;
        }
        if path.is_dir() {
            manifests(&path, out);
        } else if path.file_name().is_some_and(|n| n == "Cargo.toml") {
            out.push(path);
        }
    }
}

fn hard_findings(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut files = Vec::new();
    manifests(root, &mut files);
    for manifest in files {
        let text = fs::read_to_string(&manifest).expect("read manifest");
        let data: toml::Table = toml::from_str(&text).expect("parse manifest");
        let mut deps: BTreeMap<String, toml::Value> = BTreeMap::new();
        for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
            if let Some(table) = data.get(section).and_then(|v| v.as_table()) {
                for (name, spec) in table {
                    deps.insert(name.clone(), spec.clone());
                }
            }
        }
        for (name, spec) in deps {
            let (mut package, mut version) = (name.clone(), String::new());
            match &spec {
                toml::Value::Table(t) => {
                    if let Some(p) = t.get("package").and_then(|v| v.as_str()) {
                        package = p.to_string();
                    }
                    version = t
                        .get("version")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                }
                toml::Value::String(s) => version = s.clone(),
                _ => {}
            }
            if API_PINNED.contains(&package.as_str())
                && !version.is_empty()
                && !version.starts_with('=')
            {
                let rel = manifest.strip_prefix(root).unwrap_or(&manifest).display();
                out.push(format!(
                    "[crate] {rel}: {package} = \"{version}\" (ต้องเป็น \"={version}\" — API ผูกกับ gpui)"
                ));
            }
        }
    }
    let toolchain = root.join("rust-toolchain.toml");
    if toolchain.exists() {
        let text = fs::read_to_string(&toolchain).expect("read toolchain");
        let data: toml::Table = toml::from_str(&text).expect("parse toolchain");
        let channel = data
            .get("toolchain")
            .and_then(|t| t.get("channel"))
            .and_then(|c| c.as_str())
            .unwrap_or("");
        if !is_numeric_version(channel) {
            out.push(format!(
                "[toolchain] rust-toolchain.toml: channel = \"{channel}\" (ต้องเป็นเลข เช่น 1.100)"
            ));
        }
    }
    out
}

/// `\d+\.\d+(\.\d+)?` ทั้งข้อความ
fn is_numeric_version(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    (2..=3).contains(&parts.len())
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

fn soft_findings(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(root.join(".github/workflows")) {
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "yml"))
        {
            let text = fs::read_to_string(path).unwrap_or_default();
            for line in text.lines() {
                let Some(pos) = line.find("uses:") else {
                    continue;
                };
                let reference = line[pos + 5..]
                    .trim_start()
                    .split(['#', ' ', '\t'])
                    .next()
                    .unwrap_or("");
                if reference.is_empty() || reference.starts_with("./") || has_full_sha(reference) {
                    continue;
                }
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                out.push(format!(
                    "[actions] {name}: {reference} (เป็น tag — ตั้งใจให้ไหลได้)"
                ));
            }
        }
    }
    if let Ok(entries) = fs::read_dir(root.join("docker")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with("Dockerfile") {
                continue;
            }
            let text = fs::read_to_string(entry.path()).unwrap_or_default();
            for line in text.lines() {
                let trimmed = line.trim_start();
                let Some(image) = trimmed
                    .strip_prefix("FROM")
                    .filter(|r| r.starts_with(char::is_whitespace))
                else {
                    continue;
                };
                let image = image.split_whitespace().next().unwrap_or("");
                if image.is_empty() || image.starts_with('$') || image.contains("@sha256:") {
                    continue;
                }
                out.push(format!(
                    "[docker] {name}: {image} (เป็น tag — ได้ patch ของ base)"
                ));
            }
        }
    }
    out
}

/// `@` ตามด้วย SHA 40 ตัวอักษรฐาน 16 (ตัวพิมพ์เล็ก)
fn has_full_sha(reference: &str) -> bool {
    reference.find('@').is_some_and(|p| {
        let tail = &reference.as_bytes()[p + 1..];
        let hex = tail
            .iter()
            .take_while(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
            .count();
        // SHA ต้องยาว 40 พอดี: ตัวถัดไปต้องไม่ต่อเป็นคำ (ตรงกับ \b ของ SHA_REF เดิม)
        hex == 40
            && tail
                .get(40)
                .is_none_or(|b| !(b.is_ascii_alphanumeric() || *b == b'_'))
    })
}

#[test]
fn gpui_and_toolchain_are_pinned() {
    let root = repo_root();
    let mut findings = hard_findings(&root);
    if std::env::var("BL1Z_PINNING_STRICT").as_deref() == Ok("1") {
        findings.extend(soft_findings(&root));
    }
    assert!(
        findings.is_empty(),
        "ต้องแก้ (ของที่จำเป็นต้องตรึง): {findings:#?}"
    );
}
