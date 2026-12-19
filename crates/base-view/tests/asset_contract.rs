//! contract: ค่า embed/รูปใน property หาไฟล์จริงใน vault ได้แบบ Obsidian
//! (path สัมพัทธ์ก่อน แล้วค่อยหาตามชื่อไฟล์) และไม่หลุดออกนอก vault

use base_view::asset::resolve_asset;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn vault() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("bv-asset-{nanos}"));
    fs::create_dir_all(root.join("attachments/deep")).unwrap();
    fs::write(root.join("attachments/cover.png"), b"png").unwrap();
    fs::write(root.join("attachments/deep/logo.png"), b"png").unwrap();
    root
}

#[test]
fn relative_path_inside_vault_resolves() {
    let root = vault();
    assert_eq!(
        resolve_asset(&root, "attachments/cover.png"),
        Some(root.join("attachments/cover.png"))
    );
}

#[test]
fn bare_file_name_is_found_anywhere_in_vault() {
    let root = vault();
    assert_eq!(
        resolve_asset(&root, "logo.png"),
        Some(root.join("attachments/deep/logo.png"))
    );
}

#[test]
fn missing_file_and_escape_attempts_resolve_to_none() {
    let root = vault();
    assert_eq!(resolve_asset(&root, "nope.png"), None);
    assert_eq!(resolve_asset(&root, "../etc/passwd"), None);
    assert_eq!(resolve_asset(&root, "/etc/passwd"), None);
}
