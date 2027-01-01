//! เรียก binary จริงกับ vault ชั่วคราว

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn bl1z(vault: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bl1z"))
        .arg(format!("vault={}", vault.display()))
        .args(args)
        .env("XDG_CONFIG_HOME", vault.join(".config"))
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
