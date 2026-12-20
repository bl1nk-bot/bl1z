//! `bl1z -V` ต้องบอก commit ที่บิ้วมา (ค่าจาก build.rs) แบบเดียวกับ `zed --version`
#![cfg(feature = "serialization")]

use std::process::Command;

// บิ้วจาก git checkout ของ repo นี้: พิมพ์ `bl1z <เวอร์ชัน> (<commit 12 ตัว>)`
// ไม่มี git (เช่นแพ็กเกจจาก crates.io): พิมพ์แค่ `bl1z <เวอร์ชัน>`
#[test]
fn version_flag_prints_package_version_and_head_commit() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let head = Command::new("git")
        .args(["-C", manifest_dir, "rev-parse", "--short=12", "HEAD"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string());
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
