//! ใส่ commit ที่บิ้วลงในเวอร์ชันของ CLI (`bl1z -V`) แบบเดียวกับ build.rs ของ Zed
//!
//! สร้าง `BL1Z_VERSION` = `<เวอร์ชัน> (<commit 12 ตัว>)` เมื่อบิ้วจาก git checkout ของ repo นี้
//! ถ้าไม่ใช่ (เช่นแพ็กเกจจาก crates.io) ได้แค่ `<เวอร์ชัน>`
//! สั่งให้รันใหม่เฉพาะเมื่อ HEAD ขยับ ไม่ใช่ทุกครั้งที่แก้ไฟล์ในแพ็คเกจ

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let version = std::env::var("CARGO_PKG_VERSION").expect("cargo ตั้ง CARGO_PKG_VERSION เสมอ");
    let manifest_dir = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("cargo ตั้ง CARGO_MANIFEST_DIR เสมอ"),
    );

    let mut watched = false;
    let full = match repo_head(&manifest_dir) {
        Some(head) => {
            // logs/HEAD เปลี่ยนทุกครั้งที่ commit หรือ checkout; HEAD เปลี่ยนเมื่อสลับ branch
            for path in [&head.git_head, &head.git_log] {
                // ห้ามสั่งดูไฟล์ที่ไม่มีอยู่ เพราะ cargo จะถือว่าเก่าเสมอและรัน build.rs ทุกครั้ง
                if path.exists() {
                    println!("cargo:rerun-if-changed={}", path.display());
                    watched = true;
                }
            }
            format!("{version} ({})", head.sha)
        }
        None => version,
    };
    if !watched {
        println!("cargo:rerun-if-changed=build.rs");
    }
    println!("cargo:rustc-env=BL1Z_VERSION={full}");
}

struct Head {
    sha: String,
    git_head: PathBuf,
    git_log: PathBuf,
}

/// commit ของ repo bl1z เท่านั้น: manifest ต้องอยู่ที่ `<toplevel>/crates/bl1z`
/// กันไม่ให้หยิบ commit ของ repo อื่นที่บังเอิญครอบ registry ของ cargo อยู่
fn repo_head(manifest_dir: &Path) -> Option<Head> {
    let toplevel = PathBuf::from(git(manifest_dir, &["rev-parse", "--show-toplevel"])?);
    if toplevel.join("crates").join("bl1z") != manifest_dir {
        return None;
    }
    let sha = git(manifest_dir, &["rev-parse", "--short=12", "HEAD"])?;
    // --git-path ให้ path ถูกต้องทั้ง clone ปกติและ git worktree
    let git_head = PathBuf::from(git(
        manifest_dir,
        &["rev-parse", "--path-format=absolute", "--git-path", "HEAD"],
    )?);
    let git_log = PathBuf::from(git(
        manifest_dir,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "logs/HEAD",
        ],
    )?);
    Some(Head {
        sha,
        git_head,
        git_log,
    })
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
