//! contract: ค่า embed/รูปใน property หาไฟล์จริงใน vault ได้แบบ Obsidian
//! (path สัมพัทธ์ก่อน แล้วค่อยหาตามชื่อไฟล์ โดยตื้นสุดชนะ) ไม่หลุดออกนอก vault
//! ทั้งทาง `..` และทาง symlink และไม่ส่งรูปที่ใหญ่เกินไปให้ถอดรหัส

use base_view::asset::{AssetError, AssetIndex, MAX_IMAGE_PIXELS, MAX_SVG_BYTES};
use std::fs;
use std::path::{Path, PathBuf};

/// โฟลเดอร์ทดสอบ: `<tempdir>/vault` คือ vault และ `<tempdir>/outside.png` อยู่นอก vault
/// tempdir ตั้งชื่อไม่ซ้ำและลบทั้งหมดเองเมื่อจบเทสต์
struct Fixture(tempfile::TempDir);

impl Fixture {
    fn new() -> Self {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join("vault");
        fs::create_dir_all(root.join("attachments/deep")).unwrap();
        fs::write(root.join("attachments/cover.png"), png(2, 2)).unwrap();
        fs::write(root.join("attachments/deep/logo.png"), png(2, 2)).unwrap();
        fs::write(base.path().join("outside.png"), png(2, 2)).unwrap();
        Self(base)
    }

    fn root(&self) -> PathBuf {
        self.0.path().join("vault")
    }

    fn write(&self, relative: &str, bytes: &[u8]) {
        let path = self.root().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

/// หัวไฟล์ PNG ที่บอกขนาด `width`x`height` (พอให้อ่านขนาดได้โดยไม่ต้องถอดรหัสภาพ)
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    bytes
}

fn resolve(root: &Path, href: &str) -> Result<PathBuf, AssetError> {
    AssetIndex::new(root)
        .resolve_image(href)
        .map(|image| image.path().to_path_buf())
}

#[test]
fn relative_path_inside_vault_resolves() {
    let vault = Fixture::new();
    let root = vault.root();
    assert_eq!(
        resolve(&root, "attachments/cover.png"),
        Ok(root.join("attachments/cover.png"))
    );
}

#[test]
fn bare_file_name_is_found_anywhere_in_vault() {
    let vault = Fixture::new();
    let root = vault.root();
    assert_eq!(
        resolve(&root, "logo.png"),
        Ok(root.join("attachments/deep/logo.png"))
    );
}

#[test]
fn missing_file_is_not_found() {
    let vault = Fixture::new();
    assert_eq!(
        resolve(&vault.root(), "nope.png"),
        Err(AssetError::NotFound)
    );
}

// มีไฟล์จริงอยู่นอก vault: `..` และ path เต็มต้องถูกปฏิเสธ ไม่ใช่แค่หาไม่เจอ
#[test]
fn escape_by_parent_or_absolute_path_is_rejected() {
    let vault = Fixture::new();
    let root = vault.root();
    assert!(root.join("../outside.png").is_file());
    assert_eq!(
        resolve(&root, "../outside.png"),
        Err(AssetError::OutsideVault)
    );
    let absolute = vault.0.path().join("outside.png");
    assert_eq!(
        resolve(&root, absolute.to_str().unwrap()),
        Err(AssetError::OutsideVault)
    );
}

// symlink ในvault ที่ชี้ออกนอก vault (ทั้งไฟล์และโฟลเดอร์) ต้องไม่ถูกใช้
#[cfg(unix)]
#[test]
fn symlinks_leading_outside_the_vault_are_rejected() {
    let vault = Fixture::new();
    let root = vault.root();
    std::os::unix::fs::symlink(vault.0.path().join("outside.png"), root.join("leak.png")).unwrap();
    std::os::unix::fs::symlink(vault.0.path(), root.join("up")).unwrap();
    assert_eq!(resolve(&root, "leak.png"), Err(AssetError::OutsideVault));
    assert_eq!(
        resolve(&root, "up/outside.png"),
        Err(AssetError::OutsideVault)
    );
    // หาตามชื่อไฟล์ต้องไม่หยิบ symlink ด้วย
    std::os::unix::fs::symlink(
        vault.0.path().join("outside.png"),
        root.join("attachments/byname.png"),
    )
    .unwrap();
    assert_eq!(resolve(&root, "byname.png"), Err(AssetError::NotFound));
}

// หาตามชื่อไฟล์: ไฟล์ที่ตื้นกว่าชนะ แม้โฟลเดอร์ที่ลึกกว่าจะเรียงชื่อมาก่อน
// และสำเนาในโฟลเดอร์ซ่อน (.trash, .obsidian) ไม่บังไฟล์จริง
#[test]
fn bare_name_prefers_shallowest_and_skips_hidden_folders() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write("aaa/sub/pic.png", &png(2, 2));
    vault.write("zzz/pic.png", &png(2, 2));
    vault.write(".trash/cover2.png", &png(2, 2));
    vault.write("notes/cover2.png", &png(2, 2));
    assert_eq!(resolve(&root, "pic.png"), Ok(root.join("zzz/pic.png")));
    assert_eq!(
        resolve(&root, "cover2.png"),
        Ok(root.join("notes/cover2.png"))
    );
}

// รูปที่ขนาดจริงเกินเพดาน (เช่นไฟล์เล็กที่ประกาศ 20000x20000) ไม่ถูกส่งไปถอดรหัส
#[test]
fn oversized_image_is_rejected_before_decoding() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write("huge.png", &png(20_000, 20_000));
    const { assert!(20_000u64 * 20_000 > MAX_IMAGE_PIXELS) };
    assert_eq!(
        resolve(&root, "huge.png"),
        Err(AssetError::TooLarge {
            width: 20_000,
            height: 20_000
        })
    );
}

// ไฟล์ที่ไม่ใช่รูปจริงต้องได้ error บอกเหตุ ไม่ใช่ panic
#[test]
fn broken_image_is_an_error() {
    let vault = Fixture::new();
    vault.write("broken.png", b"not an image");
    assert!(matches!(
        resolve(&vault.root(), "broken.png"),
        Err(AssetError::Unreadable(_))
    ));
}

// SVG ที่อ้างไฟล์ภายนอกด้วย href (path เต็มหรือ path สัมพัทธ์) ใช้ไม่ได้ เพราะตัววาด SVG
// จะไปอ่านไฟล์นั้นจากดิสก์โดยไม่ผ่านการกันนอก vault; อ้างภายในไฟล์ (`#id`) และ `data:` ใช้ได้
#[test]
fn svg_with_external_references_is_rejected() {
    let vault = Fixture::new();
    let root = vault.root();
    let outside = vault.0.path().join("outside.png");
    let absolute = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg"><image href="{}"/></svg>"#,
        outside.display()
    );
    vault.write("absolute.svg", absolute.as_bytes());
    vault.write(
        "relative.svg",
        br#"<svg xmlns:xlink="http://www.w3.org/1999/xlink"><image xlink:href = '../outside.png'/></svg>"#,
    );
    vault.write(
        "inline.svg",
        br##"<svg><defs><rect id="r"/></defs><use href="#r"/><image href="data:image/png;base64,AA=="/></svg>"##,
    );
    assert_eq!(
        resolve(&root, "absolute.svg"),
        Err(AssetError::ExternalReference)
    );
    assert_eq!(
        resolve(&root, "relative.svg"),
        Err(AssetError::ExternalReference)
    );
    assert_eq!(resolve(&root, "inline.svg"), Ok(root.join("inline.svg")));
}

// ตารางที่ช่อง cover อ้างรูป: หลังหารูปทั้งตารางไว้ล่วงหน้า ถึงลบไฟล์ออกจากดิสก์แล้ว
// การหาซ้ำ (ตอนวาดแต่ละ frame) ยังได้ path เดิมจาก cache คือไม่แตะดิสก์อีก
// ส่วนคอลัมน์ที่ตารางไม่แสดง (secret) ไม่ถูกหา
#[test]
fn table_images_are_resolved_before_drawing() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write("notes/hidden.png", &png(2, 2));
    let table = base_view::Table {
        columns: vec!["cover".into()],
        rows: vec![base_view::dataset::Row {
            path: "a.md".into(),
            cells: std::collections::BTreeMap::from([
                ("cover".to_owned(), "[[cover.png]]".to_owned()),
                ("secret".to_owned(), "[[hidden.png]]".to_owned()),
            ]),
        }],
    };
    let index = AssetIndex::new(&root);
    index.resolve_table_images(&table);
    fs::remove_file(root.join("attachments/cover.png")).unwrap();
    fs::remove_file(root.join("notes/hidden.png")).unwrap();
    assert_eq!(
        index
            .resolve_image("cover.png")
            .map(|image| image.path().to_path_buf()),
        Ok(root.join("attachments/cover.png"))
    );
    // hidden.png ไม่ได้อยู่ใน cache จึงถูกหาใหม่จากดิสก์ตอนนี้ และไฟล์ถูกลบไปแล้ว
    assert!(index.resolve_image("hidden.png").is_err());
}

// ชนิดรูปดูจากเนื้อไฟล์ ไม่ใช่นามสกุล: PNG ที่ตั้งชื่อ .svg และ SVG ที่ตั้งชื่อ .png ต่างก็เป็นรูปที่ใช้ได้
// ส่วนข้อความที่ตั้งชื่อ .svg ไม่ใช่รูป
#[test]
fn image_kind_comes_from_the_bytes_not_the_name() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write("cover.svg", &png(40, 20));
    vault.write(
        "icon.png",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#,
    );
    vault.write("note.svg", b"just text");
    assert_eq!(resolve(&root, "cover.svg"), Ok(root.join("cover.svg")));
    assert_eq!(resolve(&root, "icon.png"), Ok(root.join("icon.png")));
    assert!(matches!(
        resolve(&root, "note.svg"),
        Err(AssetError::Unreadable(_))
    ));
}

// ลิงก์ <a href="https://..."> ใน SVG เป็นแค่ลิงก์ ตัววาดไม่โหลดอะไร จึงต้องไม่ทำให้ SVG ถูกปฏิเสธ
// ส่วน <image>/<feImage> ที่อ้างไฟล์ภายนอกยังถูกปฏิเสธเหมือนเดิม
#[test]
fn svg_hyperlinks_are_not_external_references() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write(
        "linked.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><a href="https://example.org"><rect width="10" height="10" fill="red"/></a></svg>"#,
    );
    vault.write(
        "filter.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg"><filter id="f"><feImage href="../outside.png"/></filter></svg>"#,
    );
    assert_eq!(resolve(&root, "linked.svg"), Ok(root.join("linked.svg")));
    assert_eq!(
        resolve(&root, "filter.svg"),
        Err(AssetError::ExternalReference)
    );
}

// <image> ที่มี attribute อื่นซึ่งมีเครื่องหมาย > อยู่ก่อน href ที่อ้างไฟล์นอก vault:
// ยังต้องนับเป็นการอ้างภายนอก (ตัวสแกนเดิมตัดแท็กที่ > ตัวแรกจึงไม่เห็น href)
// และ href ที่เขียนเป็น entity ก็ต้องถูกจับเหมือนกัน
#[test]
fn image_href_after_quoted_angle_bracket_is_external() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write(
        "quoted.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg"><image title="a>b" href="../outside.png"/></svg>"#,
    );
    vault.write(
        "entity.svg",
        br#"<!DOCTYPE svg [<!ENTITY p "../outside.png">]><svg xmlns="http://www.w3.org/2000/svg"><image href="&p;"/></svg>"#,
    );
    assert_eq!(
        resolve(&root, "quoted.svg"),
        Err(AssetError::ExternalReference)
    );
    assert_eq!(
        resolve(&root, "entity.svg"),
        Err(AssetError::ExternalReference)
    );
}

// <image href> ที่อยู่ในคอมเมนต์หรือ CDATA ไม่ใช่แท็กจริง ตัววาดไม่โหลด: SVG นี้ต้องใช้ได้
#[test]
fn image_in_comment_or_cdata_is_not_a_reference() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write(
        "commented.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg"><!-- <image href="../outside.png"/> --><style><![CDATA[ <image href="x.png"/> ]]></style><rect width="1" height="1"/></svg>"#,
    );
    assert_eq!(
        resolve(&root, "commented.svg"),
        Ok(root.join("commented.svg"))
    );
}

// รูปที่ path ชี้ไปเป็น FIFO (named pipe): การหาต้องจบทันทีด้วย NotFound ไม่ค้างรอคนเขียนเข้า pipe
// (เปิด FIFO แบบปกติจะบล็อกตลอดไป ทำให้การโหลดตารางค้าง)
#[cfg(unix)]
#[test]
fn fifo_is_rejected_without_hanging() {
    let vault = Fixture::new();
    make_fifo(&vault.root().join("pipe.png"));
    let root = vault.root();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(resolve(&root, "pipe.png"));
    });
    let result = receive
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("การหารูปค้างที่ FIFO");
    assert_eq!(result, Err(AssetError::NotFound));
}

// ไฟล์ข้อความที่แค่พูดถึงแท็ก svg ไม่ใช่รูป: ต้องปฏิเสธตั้งแต่ตอนหา
// ส่วน SVG จริงที่มี XML declaration, comment และ DOCTYPE นำหน้ายังใช้ได้
#[test]
fn only_documents_rooted_at_svg_are_svg() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write("notes.png", b"how to draw: write <svg> then shapes");
    assert!(matches!(
        resolve(&root, "notes.png"),
        Err(AssetError::Unreadable(_))
    ));
    vault.write(
        "declared.svg",
        b"\xef\xbb\xbf<?xml version=\"1.0\"?>\n<!-- logo -->\n<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"x.dtd\">\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"2\" height=\"2\"/>",
    );
    assert_eq!(
        resolve(&root, "declared.svg"),
        Ok(root.join("declared.svg"))
    );
}

/// สร้าง FIFO ที่ `path` ด้วยคำสั่ง `mkfifo` ของระบบ (มีทุก unix และไม่ต้องใช้ unsafe)
#[cfg(unix)]
fn make_fifo(path: &Path) {
    let made = std::process::Command::new("mkfifo")
        .arg(path)
        .status()
        .unwrap();
    assert!(made.success(), "สร้าง FIFO ไม่ได้");
}

/// สร้างไฟล์ `name` (ชื่อที่ไม่มีที่อื่นใน vault) แล้วสลับไปมาระหว่างสองแบบ (`first` แล้ว `second`) จนกว่า `stop` จะเป็น true
/// แต่ละแบบสร้างที่ชื่อชั่วคราวก่อนแล้ว rename ทับ จึงสลับแบบ atomic เหมือนโปรแกรมที่เขียนไฟล์จริง
#[cfg(unix)]
fn keep_swapping(
    root: PathBuf,
    name: &'static str,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    first: impl Fn(&Path) + Send + 'static,
    second: impl Fn(&Path) + Send + 'static,
) -> std::thread::JoinHandle<()> {
    // แบบแรกมีอยู่ก่อนเริ่มหา: ไม่มีช่วงที่ไฟล์ยังไม่ถูกสร้าง
    let staged = root.join("staged.tmp");
    first(&staged);
    fs::rename(&staged, root.join(name)).unwrap();
    std::thread::spawn(move || {
        while !stop.load(std::sync::atomic::Ordering::Relaxed) {
            for make in [&first as &dyn Fn(&Path), &second] {
                let _ = fs::remove_file(&staged);
                make(&staged);
                fs::rename(&staged, root.join(name)).unwrap();
            }
        }
    })
}

/// เรียก `check` ซ้ำในอีก thread ไม่เกิน 3 วินาที คืน false ถ้าการหาครั้งไหนค้างเกิน 5 วินาที
/// `check` ที่ panic ทำให้เทสต์ล้มด้วย panic เดียวกัน
#[cfg(unix)]
fn repeat_for_a_while(check: impl Fn() + Send + 'static) -> bool {
    let (send, receive) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(3) {
            check();
            let _ = send.send(());
        }
    });
    loop {
        match receive.recv_timeout(std::time::Duration::from_secs(5)) {
            Ok(()) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                // ช่องปิดได้ทั้งเพราะครบเวลาและเพราะ check panic: ดูจากผลของ thread
                if let Err(panic) = worker.join() {
                    std::panic::resume_unwind(panic);
                }
                return true;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => return false,
        }
    }
}

// ตัวช่วยเรียกซ้ำต้องไม่นับการหาที่ panic เป็นการจบปกติ: panic ในอีก thread ต้องทำให้เทสต์ล้ม
// (ไม่อย่างนั้นเทสต์สลับไฟล์ผ่านได้ทั้งที่การหาพังทุกครั้ง)
#[cfg(unix)]
#[test]
#[should_panic(expected = "การหาพัง")]
fn repeating_a_panicking_check_fails_the_test() {
    let _ = repeat_for_a_while(|| panic!("การหาพัง"));
}

// รูปที่ถูกสลับไปมาระหว่างไฟล์ธรรมดากับ FIFO ระหว่างที่หา: การหาทุกครั้งต้องจบ ไม่ค้างรอคนเขียน pipe
// (ทุกขั้นหลังเปิดไฟล์ต้องดูจากไฟล์ที่เปิดอยู่ ไม่เปิด path ซ้ำแบบที่ค้างได้)
#[cfg(unix)]
#[test]
fn image_swapped_with_fifo_never_hangs() {
    let vault = Fixture::new();
    let root = vault.root();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let swapper = keep_swapping(
        root.clone(),
        "swapped.png",
        stop.clone(),
        |path| fs::write(path, png(2, 2)).unwrap(),
        |path| make_fifo(path),
    );
    let finished = repeat_for_a_while(move || {
        let _ = AssetIndex::new(&root).resolve_image("swapped.png");
    });
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(finished, "การหารูปค้างที่ไฟล์ที่ถูกสลับเป็น FIFO");
    swapper.join().unwrap();
}

// รูปที่ถูกสลับไปมาระหว่าง symlink ที่ชี้ไปรูปนอก vault กับไฟล์ข้อความใน vault ระหว่างที่หา:
// การหาต้องไม่สำเร็จเลยสักครั้ง เพราะรูปเดียวที่อ่านได้คือรูปนอก vault
// (ตรวจว่าอยู่ใน vault จากไฟล์ที่เปิดอยู่จริง ไม่ใช่จาก path ที่อาจถูกสลับระหว่างตรวจ)
#[cfg(unix)]
#[test]
fn image_swapped_with_outside_symlink_never_resolves() {
    let vault = Fixture::new();
    let root = vault.root();
    let outside = vault.0.path().join("outside.png");
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let swapper = keep_swapping(
        root.clone(),
        "swapped.png",
        stop.clone(),
        move |path| std::os::unix::fs::symlink(&outside, path).unwrap(),
        |path| fs::write(path, b"not an image").unwrap(),
    );
    let leaked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = leaked.clone();
    let finished = repeat_for_a_while(move || {
        if AssetIndex::new(&root).resolve_image("swapped.png").is_ok() {
            seen.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    swapper.join().unwrap();
    assert!(finished, "การหารูปค้าง");
    assert!(
        !leaked.load(std::sync::atomic::Ordering::Relaxed),
        "ได้รูปนอก vault มาจากไฟล์ที่ถูกสลับ"
    );
}

// `<image href="">` (href ว่าง) ไม่โหลดไฟล์ใด จึงไม่นับเป็นการอ้างไฟล์ภายนอก SVG นั้นยังใช้ได้
#[test]
fn empty_image_href_is_not_an_external_reference() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write(
        "empty.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg"><image href=""/><feImage href="  "/></svg>"#,
    );
    assert_eq!(resolve(&root, "empty.svg"), Ok(root.join("empty.svg")));
}

// ไฟล์เดียวกันที่ถูกอ้างหลายชื่อ (symlink ใน vault ชี้ไฟล์เดียว) ถูกตรวจเนื้อไฟล์ครั้งเดียวต่อการโหลด:
// หลังตรวจทางชื่อแรกแล้วเปลี่ยนเนื้อไฟล์เป็นของเสีย ชื่อที่สองยังได้ผลเดิม เพราะไม่อ่านไฟล์ซ้ำ
// (กัน vault ที่ทำ symlink หลายร้อยชื่อให้อ่าน SVG ก้อนใหญ่ไฟล์เดียวซ้ำทุกชื่อ)
#[cfg(unix)]
#[test]
fn one_file_under_many_names_is_checked_once() {
    let vault = Fixture::new();
    let root = vault.root();
    vault.write(
        "real.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"/>"#,
    );
    std::os::unix::fs::symlink(root.join("real.svg"), root.join("alias.svg")).unwrap();
    let index = AssetIndex::new(&root);
    assert!(index.resolve_image("real.svg").is_ok());
    vault.write("real.svg", b"broken");
    assert!(index.resolve_image("alias.svg").is_ok());
}

// SVG ที่ยาวเกิน MAX_SVG_BYTES ถูกปฏิเสธว่า "SVG ยาวเกินไป" โดยไม่อ่านทั้งไฟล์
// (เพดานเดิมคือขนาดรูป RGBA ใหญ่สุด 64 MB ซึ่งใหญ่เกินไปสำหรับข้อความ SVG)
#[test]
fn svg_longer_than_the_limit_is_rejected() {
    let vault = Fixture::new();
    let root = vault.root();
    let mut svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><!--"#.to_vec();
    svg.resize(MAX_SVG_BYTES as usize, b' ');
    svg.extend_from_slice(b"--></svg>");
    vault.write("huge.svg", &svg);
    assert_eq!(
        resolve(&root, "huge.svg"),
        Err(AssetError::Unreadable("SVG ยาวเกินไป".into()))
    );
}

// vault ที่ชื่อโฟลเดอร์มี UTF-16 surrogate ที่ไม่มีคู่ (Windows ตั้งชื่อแบบนี้ได้):
// รูปในนั้นต้องหาเจอ การตัด `\\?\` ของ path vault ต้องไม่แปลงชื่อผ่านข้อความแบบเสียข้อมูล
#[cfg(windows)]
#[test]
fn vault_path_with_unpaired_surrogate_still_resolves() {
    use std::os::windows::ffi::OsStringExt;
    let base = tempfile::tempdir().unwrap();
    let name = std::ffi::OsString::from_wide(&[0xD800, u16::from(b'v')]);
    let root = base.path().join(name);
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("cover.png"), png(2, 2)).unwrap();
    assert_eq!(resolve(&root, "cover.png"), Ok(root.join("cover.png")));
}
