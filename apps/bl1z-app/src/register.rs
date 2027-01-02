//! ลงทะเบียนคำสั่ง `bl1z` ใน PATH:
//! Linux คัดลอกไป `~/.local/bin/bl1z`, macOS ลิงก์ที่ `/usr/local/bin/bl1z`

use std::io;
use std::path::PathBuf;

/// ตำแหน่งที่ลงทะเบียน; None = ระบบนี้ยังไม่รองรับ
pub fn target() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        Some(PathBuf::from("/usr/local/bin/bl1z"))
    } else if cfg!(target_os = "linux") {
        Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/bin/bl1z"))
    } else {
        // shortcut: Windows ต้องมี bl1z.com และแก้ PATH ของผู้ใช้ ยังไม่ทำ
        None
    }
}

pub fn is_registered() -> bool {
    target().is_some_and(|t| t.exists())
}

fn unsupported() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "coming soon: registering the CLI on this system",
    )
}

pub fn register() -> io::Result<PathBuf> {
    let target = target().ok_or_else(unsupported)?;
    let source = std::env::current_exe()?;
    if target.canonicalize().ok() == source.canonicalize().ok() {
        return Ok(target);
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    #[cfg(target_os = "macos")]
    {
        if target.is_symlink() {
            std::fs::remove_file(&target)?;
        }
        std::os::unix::fs::symlink(&source, &target)?;
    }
    #[cfg(not(target_os = "macos"))]
    {
        // คัดลอกแล้วย้ายทับ: binary เดิมที่กำลังรันอยู่จะไม่ถูกเขียนทับกลางคัน
        let staging = target.with_extension("new");
        std::fs::copy(&source, &staging)?;
        std::fs::rename(&staging, &target)?;
    }
    Ok(target)
}

pub fn unregister() -> io::Result<()> {
    let target = target().ok_or_else(unsupported)?;
    // ติดตั้งด้วย install.sh: target คือตัวโปรแกรมเอง ลบแล้วแอปหาย
    if !target.is_symlink()
        && target.canonicalize().ok() == std::env::current_exe()?.canonicalize().ok()
    {
        return Err(io::Error::other(
            "this is the installed app itself; use scripts/uninstall.sh",
        ));
    }
    match std::fs::remove_file(target) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    // ลงทะเบียนแล้วไฟล์อยู่ที่ target และถอนแล้วหาย (ใช้ HOME ชั่วคราว)
    #[cfg(target_os = "linux")]
    #[test]
    fn register_copies_into_local_bin_and_unregister_removes_it() {
        let home = tempfile::tempdir().unwrap();
        let old = std::env::var_os("HOME");
        // FIXME: Audit that the environment access only happens in single-threaded code.
        unsafe { std::env::set_var("HOME", home.path()) };
        let registered = super::register().unwrap();
        assert!(registered.starts_with(home.path()) && super::is_registered());
        super::unregister().unwrap();
        assert!(!super::is_registered());
        if let Some(old) = old {
            // FIXME: Audit that the environment access only happens in single-threaded code.
            unsafe { std::env::set_var("HOME", old) };
        }
    }
}
