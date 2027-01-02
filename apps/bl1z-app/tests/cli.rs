//! เรียก binary จริงกับ vault ชั่วคราว

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn bl1z(vault: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bl1z"))
        .arg(format!("vault={}", vault.display()))
        .args(args)
        .env("XDG_CONFIG_HOME", vault.join(".config"))
        .env("BL1Z_PLUGINS_DIR", vault.join(".plugins"))
        .env("BL1Z_NO_LAUNCH", "1")
        .output()
        .unwrap()
}

fn ok(vault: &Path, args: &[&str]) -> String {
    let out = bl1z(vault, args);
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn read(vault: &Path, path: &str) -> String {
    std::fs::read_to_string(vault.join(path)).unwrap()
}

#[test]
fn notes_tasks_links_and_properties() {
    let dir = tempfile::tempdir().unwrap();
    let v = dir.path();
    ok(
        v,
        &[
            "create",
            "name=Plan",
            "content=# Todo\\n- [ ] buy #งาน\\n\\n# Log",
        ],
    );
    ok(
        v,
        &["create", "name=Home", "content=see [[Plan]] and [[Ghost]]"],
    );
    ok(
        v,
        &["append", "file=Plan", "heading=Todo", "content=- [ ] call"],
    );
    assert_eq!(
        read(v, "Plan.md"),
        "# Todo\n- [ ] buy #งาน\n- [ ] call\n\n# Log"
    );

    ok(v, &["task", "ref=Plan.md:2", "toggle"]);
    assert_eq!(ok(v, &["tasks", "todo"]), "Plan.md:3: [ ] call\n");
    assert_eq!(ok(v, &["tasks", "done", "total"]), "1\n");
    assert_eq!(ok(v, &["tags", "counts"]), "งาน\t1\n");
    assert_eq!(ok(v, &["outline", "file=Plan"]), "Todo\nLog\n");
    assert_eq!(ok(v, &["backlinks", "file=Plan"]), "Home.md\n");
    assert_eq!(ok(v, &["unresolved"]), "Ghost\n");
    assert_eq!(ok(v, &["orphans"]), "Home.md\n");

    ok(
        v,
        &[
            "property:set",
            "file=Plan",
            "name=n",
            "value=3",
            "type=number",
        ],
    );
    assert_eq!(ok(v, &["property:read", "file=Plan", "name=n"]), "3\n");
    assert!(read(v, "Plan.md").ends_with("# Todo\n- [x] buy #งาน\n- [ ] call\n\n# Log"));

    ok(v, &["rename", "file=Plan", "name=Roadmap"]);
    assert!(read(v, "Home.md").contains("[[Roadmap]]"));
    ok(v, &["delete", "file=Roadmap"]);
    assert_eq!(ok(v, &["files"]), "Home.md\n");
}

#[test]
fn daily_templates_search_and_base_query() {
    let dir = tempfile::tempdir().unwrap();
    let v = dir.path();
    ok(v, &["daily:append", "content=- [ ] milk"]);
    assert_eq!(ok(v, &["tasks", "daily", "total"]), "1\n");

    ok(v, &["create", "path=Templates/Trip", "content=# {{title}}"]);
    ok(v, &["create", "name=Paris", "template=Trip"]);
    assert_eq!(read(v, "Paris.md"), "# Paris");
    assert_eq!(
        ok(v, &["search:context", "query=paris"]),
        "Paris.md:1: # Paris\n"
    );

    // vault แยก: ตัวกรองเทียบตัวเลขใช้กับแถวที่ไม่มีค่าไม่ได้
    let shop = tempfile::tempdir().unwrap();
    let v = shop.path();
    ok(
        v,
        &[
            "create",
            "name=a",
            "content=---\\nprice: 2\\nqty: 5\\n---\\n",
        ],
    );
    std::fs::write(
        v.join("shop.base"),
        "formulas:\n  total: price * qty\nfilters:\n  and:\n    - price > 1\nviews:\n  - type: table\n    name: T\n    order: [price, formula.total]\n",
    )
    .unwrap();
    assert_eq!(
        ok(v, &["base:query", "file=shop", "format=csv"]),
        "price,formula.total\n2,10\n"
    );
    assert_eq!(ok(v, &["base:views", "file=shop"]), "T\ttable\n");
}

#[test]
fn refuses_overwrite_escape_and_unknown_input() {
    let dir = tempfile::tempdir().unwrap();
    let v = dir.path().join("vault");
    std::fs::create_dir(&v).unwrap();
    ok(&v, &["create", "name=a", "content=keep"]);
    for args in [
        &["create", "name=a", "content=lost"][..],
        &["create", "path=../out"],
        &["read", "path=../vault/a.md"],
    ] {
        assert_eq!(bl1z(&v, args).status.code(), Some(1), "{args:?}");
    }
    assert_eq!(read(&v, "a.md"), "keep");
    assert!(!dir.path().join("out.md").exists());
    for args in [&["create", "overwite"][..], &["nope"], &["daily:append"]] {
        assert_eq!(bl1z(&v, args).status.code(), Some(2), "{args:?}");
    }
    assert_eq!(ok(&v, &["files"]), "a.md\n");
}

// ท่อเข้า `bl1z` เปล่า: ทั้งคำสั่งและสูตร
#[test]
fn piped_lines_run_commands_and_formulas() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_bl1z"))
        .arg(format!("vault={}", dir.path().display()))
        .env("XDG_CONFIG_HOME", dir.path().join(".config"))
        .env("BL1Z_NO_LAUNCH", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"create name=\"My Note\"\n1 + 2\neval len(\"ab c\")\nfiles\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "My Note.md\n3\n4\nMy Note.md\n"
    );
}

/// ชื่อคำสั่งทั้งหมดในเอกสาร CLI
const DOCUMENTED: &str = "help version reload restart bases base:views base:create base:query \
    bookmarks bookmark commands command hotkeys hotkey daily daily:path daily:read daily:append \
    daily:prepend diff history history:list history:read history:restore history:open file files \
    folder folders open create read append prepend move rename delete backlinks links unresolved \
    orphans deadends outline plugins plugins:enabled plugins:restrict plugin plugin:enable \
    plugin:disable plugin:install plugin:uninstall plugin:reload aliases properties property:set \
    property:remove property:read publish:site publish:list publish:status publish:add \
    publish:remove publish:open random random:read search search:context search:open sync \
    sync:status sync:history sync:read sync:restore sync:open sync:deleted tags tag tasks task \
    templates template:read template:insert themes theme theme:set theme:install theme:uninstall \
    snippets snippets:enabled snippet:enable snippet:disable unique vault vaults vault:open web \
    wordcount workspace workspaces workspace:save workspace:load workspace:delete tabs tab:open \
    recents devtools dev:debug dev:cdp dev:errors dev:screenshot dev:console dev:css dev:dom \
    dev:mobile eval";

#[test]
fn every_documented_command_is_registered() {
    let dir = tempfile::tempdir().unwrap();
    let help = ok(dir.path(), &["help"]);
    let listed: Vec<&str> = help
        .lines()
        .filter_map(|l| l.strip_prefix("    ")?.split_whitespace().next())
        .collect();
    let missing: Vec<&str> = DOCUMENTED
        .split_whitespace()
        .filter(|name| *name != "help" && !listed.contains(name))
        .collect();
    assert!(missing.is_empty(), "not in help: {missing:?}");
}

#[test]
fn history_bookmarks_formats_and_properties() {
    let dir = tempfile::tempdir().unwrap();
    let v = dir.path();
    ok(v, &["create", "name=a", "content=one\\n"]);
    ok(v, &["append", "file=a", "content=two"]);
    assert_eq!(ok(v, &["history:list"]), "a.md\n");
    assert_eq!(ok(v, &["history:read", "file=a"]), "one\n");
    assert!(ok(v, &["diff", "file=a", "from=1"]).contains("+two"));
    ok(v, &["history:restore", "file=a", "version=1"]);
    assert_eq!(read(v, "a.md"), "one\n");
    ok(v, &["rename", "file=a", "name=b"]);
    assert_eq!(ok(v, &["history", "file=b"]).lines().count(), 2);

    ok(v, &["bookmark", "file=b.md", "title=B"]);
    assert_eq!(ok(v, &["bookmarks"]), "b.md\tB\n");
    ok(
        v,
        &[
            "property:set",
            "file=b",
            "name=aliases",
            "value=x,y",
            "type=list",
        ],
    );
    assert_eq!(ok(v, &["aliases"]), "x\ny\n");
    // ลำดับ key ของ JSON ขึ้นกับ feature ของ serde_json จึงไม่เทียบทั้งข้อความ
    let json = ok(v, &["properties", "counts", "format=json"]);
    assert!(
        json.contains("\"name\":\"aliases\"") && json.contains("\"count\":\"1\""),
        "{json}"
    );
    assert_eq!(ok(v, &["outline", "file=b", "total"]), "0\n");
    assert_eq!(ok(v, &["eval", "code=2*21"]), "42\n");
    assert_eq!(ok(v, &["vault", "info=files"]), "1\n");
    assert!(ok(v, &["themes"]).lines().count() > 5);
    ok(v, &["delete", "file=b", "permanent"]);
    assert_eq!(ok(v, &["files", "total"]), "0\n");
}

// คำสั่งที่ยังไม่มีของรองรับต้องบอกตรง ๆ ไม่ทำเป็นสำเร็จ
#[test]
fn unsupported_commands_fail_loudly() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["sync", "publish:site", "snippets", "devtools", "reload"] {
        let out = bl1z(dir.path(), &[name]);
        assert_eq!(out.status.code(), Some(1), "{name}");
        assert!(out.stdout.is_empty(), "{name}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            name == "reload" || err.contains("coming soon"),
            "{name}: {err}"
        );
    }
}

// โปรโตคอลฝั่ง CLI กับแอปปลอมที่ตอบผ่าน socket
#[cfg(unix)]
#[test]
fn live_commands_talk_to_the_app() {
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixListener;

    let dir = tempfile::tempdir().unwrap();
    let v = dir.path().canonicalize().unwrap();
    std::fs::write(v.join("a.md"), "hello\n").unwrap();
    std::fs::create_dir_all(v.join(".config/bl1z")).unwrap();
    let listener = UnixListener::bind(v.join(".config/bl1z/app.sock")).unwrap();
    let vault = v.display().to_string();
    let app = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            let active = line.contains("\"active\"");
            let done = line.contains("\"reload\"");
            let out = if active {
                format!("{vault}\\ta.md")
            } else {
                String::new()
            };
            writeln!(stream, "{{\"ok\":true,\"out\":\"{out}\"}}").unwrap();
            seen.push(line);
            if done {
                break;
            }
        }
        seen
    });
    assert_eq!(ok(&v, &["read"]), "hello\n");
    ok(&v, &["open", "file=a", "newtab"]);
    ok(&v, &["reload"]);
    let seen = app.join().unwrap().concat();
    assert!(
        seen.contains(r#""open""#) && seen.contains(r#""newtab""#),
        "{seen}"
    );
}

// ปลั๊กอินธีม: plugin.yaml + ไฟล์ธีม Zed ติดตั้งด้วยคำสั่งปลั๊กอินชุดเดียวกัน
#[test]
fn a_theme_plugin_adds_themes() {
    let dir = tempfile::tempdir().unwrap();
    let v = dir.path();
    let pack = v.join("pack");
    std::fs::create_dir(&pack).unwrap();
    std::fs::write(
        pack.join("plugin.yaml"),
        "id: ocean\nkind: theme\nname: Ocean\nversion: 1.0.0\n",
    )
    .unwrap();
    std::fs::write(
        pack.join("ocean.json"),
        r#"{"name":"Ocean","themes":[{"name":"Ocean Deep","appearance":"dark","style":{}}]}"#,
    )
    .unwrap();
    ok(v, &["plugin", "link", &pack.display().to_string()]);
    assert!(ok(v, &["themes"]).contains("Ocean Deep"));
    assert!(ok(v, &["plugin", "id=ocean"]).contains("kind     theme"));
    let refused = bl1z(v, &["theme:uninstall", "name=Ocean Deep"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(pack.join("ocean.json").is_file());
    ok(v, &["plugin:disable", "id=ocean"]);
    assert!(!ok(v, &["themes"]).contains("Ocean Deep"));
}

// สิ่งที่ยังไม่ได้ทำต้องตอบ coming soon ไม่ใช่รับไว้เงียบ ๆ หรือ error ชวนงง
#[test]
fn unfinished_features_say_coming_soon() {
    let dir = tempfile::tempdir().unwrap();
    let v = dir.path();
    for args in [
        &["daily:append", "content=x", "paneType=split"][..],
        &["unique", "paneType=window"],
        &["eval", "code=app.vault.getFiles().length"],
        &["theme:install", "name=Nord"],
        &["plugin:install", "id=some-plugin"],
    ] {
        let out = bl1z(v, args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("coming soon"), "{args:?}: {err}");
        assert_eq!(out.status.code(), Some(1), "{args:?}");
    }
    assert_eq!(ok(v, &["files", "total"]).trim(), "0", "nothing written");
}

// ธีมเริ่มต้น ไฟล์แนบ และ core ปลั๊กอิน ใช้กับคำสั่งได้
#[test]
fn default_theme_attachments_and_core_plugins_resolve() {
    let dir = tempfile::tempdir().unwrap();
    let v = dir.path();
    assert!(ok(v, &["theme"]).contains("Default Dark"));
    assert!(ok(v, &["themes"]).contains("Default Light"));
    std::fs::write(v.join("pic.png"), "x").unwrap();
    assert!(ok(v, &["file", "file=pic.png"]).contains("pic.png"));
    assert!(ok(v, &["plugin", "id=color"]).contains("type     core"));
    let out = bl1z(v, &["plugin:disable", "id=color"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("built in"));
}

// `~/.bl1z` (ที่เก็บปลั๊กอิน) ต้องไม่ทำให้ home กลายเป็น vault แทน vault ที่ตั้งไว้
#[test]
fn home_with_a_plugin_store_is_not_a_vault() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join(".bl1z/plugins")).unwrap();
    std::fs::create_dir_all(home.path().join(".config/bl1z")).unwrap();
    let vault = home.path().join("notes");
    std::fs::create_dir(&vault).unwrap();
    std::fs::write(vault.join("inside.md"), "x").unwrap();
    std::fs::write(home.path().join("outside.md"), "x").unwrap();
    std::fs::write(
        home.path().join(".config/bl1z/settings.json"),
        serde_json::json!({"workspace": {"root": vault}}).to_string(),
    )
    .unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_bl1z"))
        .arg("files")
        .current_dir(home.path())
        .env("HOME", home.path())
        .env_remove("XDG_CONFIG_HOME")
        .env("BL1Z_NO_LAUNCH", "1")
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "inside.md");
}

// ย้ายโดยไม่ใส่นามสกุลต้องยังเป็นโน้ต และโหมดจำกัดต้องไม่โหลดปลั๊กอินที่ link ไว้
#[test]
fn move_keeps_extension_and_restricted_mode_loads_no_plugins() {
    let dir = tempfile::tempdir().unwrap();
    let v = dir.path();
    std::fs::write(v.join("a.md"), "x").unwrap();
    assert_eq!(
        ok(v, &["move", "path=a.md", "to=Archive"]).trim(),
        "Archive.md"
    );
    let pack = v.join("pack");
    std::fs::create_dir(&pack).unwrap();
    std::fs::write(
        pack.join("plugin.yaml"),
        "id: sea\nkind: theme\nname: Sea\nversion: 1.0.0\n",
    )
    .unwrap();
    std::fs::write(
        pack.join("sea.json"),
        r#"{"name":"Sea","themes":[{"name":"Sea Deep","appearance":"dark","style":{}}]}"#,
    )
    .unwrap();
    ok(v, &["plugins:restrict", "on"]);
    ok(v, &["plugin", "link", &pack.display().to_string()]);
    assert!(!ok(v, &["themes"]).contains("Sea Deep"));
    ok(v, &["plugins:restrict", "off"]);
    assert!(ok(v, &["themes"]).contains("Sea Deep"));
}
