//! สัญญาของคำสั่ง `bl1z plugin`: จัดการร้านปลั๊กอินอย่างเดียว
//! Each test uses its own store via `BL1Z_PLUGINS_DIR`, never the user's `~/.bl1z`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_bl1z");

/// manifest ปลั๊กอินชั่วคราวใน `dir` (ไม่มีไฟล์ตัวอย่างในรีโพแล้ว)
fn fixture_plugin(dir: &Path) -> PathBuf {
    let path = dir.join("string_utils.json");
    std::fs::write(
        &path,
        r#"{"id":"string_utils","name":"String Utils","version":"0.1.0","runner":"node","script":"string_utils.js","functions":[]}"#,
    )
    .expect("write fixture plugin");
    path
}

fn fresh_store(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bl1z-plugin-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp store");
    dir
}

fn run(store: &Path, args: &[&str]) -> Output {
    Command::new(BIN)
        .arg("plugin")
        .args(args)
        .env("BL1Z_PLUGINS_DIR", store.join("plugins"))
        .output()
        .expect("spawn bl1z")
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn list_on_empty_store_says_no_plugins() {
    let store = fresh_store("empty");
    let out = run(&store, &["list"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("ยังไม่มีปลั๊กอิน"), "{}", text(&out));
}

#[test]
fn link_then_list_shows_plugin_enabled() {
    let store = fresh_store("link");
    let fixture = fixture_plugin(&store);
    let out = run(&store, &["link", fixture.to_str().unwrap()]);
    assert!(out.status.success(), "{}", text(&out));

    let out = run(&store, &["list"]);
    assert!(out.status.success(), "{}", text(&out));
    let shown = text(&out);
    assert!(shown.contains("string_utils"), "{shown}");
    assert!(shown.contains("enabled"), "{shown}");
}

#[test]
fn disable_marks_plugin_disabled_and_persists() {
    let store = fresh_store("disable");
    let fixture = fixture_plugin(&store);
    assert!(
        run(&store, &["link", fixture.to_str().unwrap()])
            .status
            .success()
    );

    let out = run(&store, &["disable", "string_utils"]);
    assert!(out.status.success(), "{}", text(&out));

    let shown = text(&run(&store, &["list"]));
    assert!(shown.contains("disabled"), "{shown}");
    assert!(!shown.contains("enabled   "), "{shown}");
}

#[test]
fn unknown_command_fails_with_usage() {
    let store = fresh_store("unknown");
    let out = run(&store, &["bogus"]);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(
        text(&out).contains("unknown plugin command"),
        "{}",
        text(&out)
    );
}
