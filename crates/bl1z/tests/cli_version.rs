//! `bl1z -V` ต้องบอก commit ที่บิ้วมา (ค่าจาก build.rs) แบบเดียวกับ `zed --version`
#![cfg(feature = "serialization")]

use std::process::Command;

// บิ้วจาก git checkout ของ repo นี้: พิมพ์ `bl1z <เวอร์ชัน> (<commit 12 ตัว>)`
// ไม่มี git (เช่นแพ็กเกจจาก crates.io): พิมพ์แค่ `bl1z <เวอร์ชัน>`
#[test]
fn version_flag_prints_package_version_and_head_commit() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let git = |args: &[&str]| {
        Command::new("git")
            .args(["-C", manifest_dir])
            .args(args)
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    // เงื่อนไขเดียวกับ build.rs: นับเฉพาะเมื่อ manifest อยู่ที่ `<toplevel>/crates/bl1z` ของ repo นี้
    let own_repo = git(&["rev-parse", "--show-toplevel"]).is_some_and(|top| {
        let expected = std::path::Path::new(&top).join("crates").join("bl1z");
        expected.canonicalize().ok() == std::path::Path::new(manifest_dir).canonicalize().ok()
    });
    let head = own_repo
        .then(|| git(&["rev-parse", "--short=12", "HEAD"]))
        .flatten();
    let expected = match head {
        Some(sha) => format!("bl1z {} ({sha})\n", env!("CARGO_PKG_VERSION")),
        None => format!("bl1z {}\n", env!("CARGO_PKG_VERSION")),
    };

    let out = Command::new(env!("CARGO_BIN_EXE_bl1z"))
        .arg("-V")
        .output()
        .expect("รัน bl1z -V ไม่ได้");

    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
}

// หัวของ `bl1z --help` ต้องบอกเวอร์ชันเดียวกับ `bl1z -V` (รวม commit)
#[test]
fn help_banner_matches_version_flag() {
    let run = |arg: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_bl1z"))
            .arg(arg)
            .output()
            .expect("รัน bl1z ไม่ได้");
        assert!(out.status.success(), "bl1z {arg}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let version = run("-V");
    let help = run("--help");
    assert_eq!(help.lines().next(), version.lines().next());
}
