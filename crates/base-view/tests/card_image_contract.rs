//! contract: รูปหน้าการ์ดของแถวหนึ่งมาจาก property cover ของวิว, รูปของโน้ตในตารางอื่นที่ cover
//! ลิงก์ไป (อ่านอย่างเดียว) หรือรูปที่ลิงก์ในเนื้อหาโน้ต
//!
//! ทุกรูปผ่านตัวหารูปของ vault (ไม่ออกนอก vault) และไม่ตามลิงก์เกินหนึ่งชั้น

use base_view::asset::{AssetError, AssetIndex};
use base_view::card::{card_cover, CardCover, CardImageOrigin};
use base_view::{Row, Vault};
use std::fs;
use std::path::{Path, PathBuf};

/// vault ชั่วคราว: `<tempdir>/vault` คือ vault และ `<tempdir>/secret.md` อยู่นอก vault
struct Fixture(tempfile::TempDir);

impl Fixture {
    fn new() -> Self {
        let base = tempfile::tempdir().unwrap();
        fs::create_dir_all(base.path().join("vault")).unwrap();
        fs::write(
            base.path().join("secret.md"),
            "---\ncover: \"[[secret.png]]\"\n---\n",
        )
        .unwrap();
        let fixture = Self(base);
        for name in [
            "pic.png",
            "dune.png",
            "inner.png",
            "cover.png",
            "secret.png",
        ] {
            fixture.image(name);
        }
        fixture
    }

    fn root(&self) -> PathBuf {
        self.0.path().join("vault")
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.root().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn image(&self, relative: &str) {
        let path = self.root().join("attachments").join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        image::RgbaImage::new(2, 2).save(path).unwrap();
    }

    /// แถวของโน้ต `relative` ตามที่ตัวโหลดตารางอ่าน (มี `file.embeds` / `file.outlinks`)
    fn row(&self, relative: &str) -> Row {
        let table = Vault::new(self.root())
            .load(&[PathBuf::from(relative)], &[])
            .unwrap();
        table.rows.into_iter().next().unwrap()
    }
}

fn cover_of(root: &Path, row: &Row) -> Option<CardCover> {
    card_cover(&AssetIndex::new(root), &row.cells, Some("cover"))
}

/// path ของรูปและที่มา หรือ panic ถ้าไม่ได้รูป
fn shown(cover: Option<CardCover>) -> (PathBuf, CardImageOrigin) {
    match cover {
        Some(CardCover::Image(card)) => (card.image.path().to_path_buf(), card.origin),
        other => panic!("ต้องได้รูป แต่ได้ {other:?}"),
    }
}

// โน้ตที่ property cover ชี้รูปใน vault: รูปหน้าการ์ดคือรูปนั้น ที่มาคือ cover
#[test]
fn cover_property_image_is_the_card_image() {
    let vault = Fixture::new();
    vault.write("a.md", "---\ncover: \"[[cover.png]]\"\n---\n![[pic.png]]\n");
    let (path, origin) = shown(cover_of(&vault.root(), &vault.row("a.md")));
    assert_eq!(path, vault.root().join("attachments/cover.png"));
    assert_eq!(origin, CardImageOrigin::Cover);
}

// ไม่มี cover แต่เนื้อโน้ตมีรูป (ฝังด้วย ![[...]] หรือลิงก์แบบ markdown): ได้รูปแรกในเนื้อหา
#[test]
fn first_image_in_content_when_no_cover() {
    let vault = Fixture::new();
    vault.write(
        "a.md",
        "ข้อความ [[other note]] แล้ว ![[pic.png]] และ ![d](attachments/dune.png)\n",
    );
    let (path, origin) = shown(cover_of(&vault.root(), &vault.row("a.md")));
    assert_eq!(path, vault.root().join("attachments/pic.png"));
    assert_eq!(origin, CardImageOrigin::Content);
    vault.write("b.md", "แค่ลิงก์ [ปก](attachments/dune.png)\n");
    let (path, _) = shown(cover_of(&vault.root(), &vault.row("b.md")));
    assert_eq!(path, vault.root().join("attachments/dune.png"));
}

// cover เป็นลิงก์ไปโน้ตในตารางอื่น ([[books/dune]]) ที่ cover ของโน้ตนั้นเป็นรูป:
// การ์ดแสดงรูปของโน้ตนั้นแบบอ่านอย่างเดียว พร้อมบอกว่ามาจากโน้ต dune
#[test]
fn linked_note_cover_is_shown_read_only() {
    let vault = Fixture::new();
    vault.write("books/dune.md", "---\ncover: \"[[dune.png]]\"\n---\n");
    vault.write(
        "a.md",
        "---\ncover: \"[[books/dune]]\"\n---\n![[pic.png]]\n",
    );
    let (path, origin) = shown(cover_of(&vault.root(), &vault.row("a.md")));
    assert_eq!(path, vault.root().join("attachments/dune.png"));
    assert_eq!(
        origin,
        CardImageOrigin::Linked {
            note: "dune".into()
        }
    );
}

// โน้ตที่ลิงก์มาไม่มี cover แต่เนื้อหามีรูป: ได้รูปแรกในเนื้อหาของโน้ตนั้น (ลิงก์ด้วยชื่อไฟล์อย่างเดียวก็หาเจอ)
#[test]
fn linked_note_content_image_when_it_has_no_cover() {
    let vault = Fixture::new();
    vault.write("books/dune.md", "เรื่องย่อ ![[inner.png]]\n");
    vault.write("a.md", "---\ncover: \"[[dune]]\"\n---\n");
    let (path, origin) = shown(cover_of(&vault.root(), &vault.row("a.md")));
    assert_eq!(path, vault.root().join("attachments/inner.png"));
    assert_eq!(
        origin,
        CardImageOrigin::Linked {
            note: "dune".into()
        }
    );
}

// cover ชี้รูปที่ไม่มีใน vault: การ์ดบอกว่ารูปไหนใช้ไม่ได้และเพราะอะไร ไม่ซ่อนเงียบ
#[test]
fn broken_cover_reports_why() {
    let vault = Fixture::new();
    vault.write("a.md", "---\ncover: \"[[gone.png]]\"\n---\n");
    assert_eq!(
        cover_of(&vault.root(), &vault.row("a.md")),
        Some(CardCover::Broken {
            source: "gone.png".into(),
            error: AssetError::NotFound,
        })
    );
}

// cover ลิงก์ไปโน้ตนอก vault ([[../secret]]): ไม่อ่านโน้ตนั้นเลย ถอยไปใช้รูปในเนื้อหาของการ์ดเอง
#[test]
fn linked_note_outside_vault_is_not_read() {
    let vault = Fixture::new();
    vault.write("a.md", "---\ncover: \"[[../secret]]\"\n---\n![[pic.png]]\n");
    let (path, origin) = shown(cover_of(&vault.root(), &vault.row("a.md")));
    assert_eq!(path, vault.root().join("attachments/pic.png"));
    assert_eq!(origin, CardImageOrigin::Content);
}

// โน้ตที่ลิงก์มามี cover เป็นลิงก์ไปโน้ตอื่นอีกต่อ: ไม่ตามต่อ (ลิงก์ชั้นเดียว)
// โน้ตนั้นไม่มีรูปของตัวเอง การ์ดจึงถอยไปใช้รูปในเนื้อหาของการ์ดเอง
#[test]
fn linked_lookup_is_one_level() {
    let vault = Fixture::new();
    vault.write("c.md", "---\ncover: \"[[dune.png]]\"\n---\n");
    vault.write("b.md", "---\ncover: \"[[c]]\"\n---\n");
    vault.write("a.md", "---\ncover: \"[[b]]\"\n---\n![[pic.png]]\n");
    let (path, origin) = shown(cover_of(&vault.root(), &vault.row("a.md")));
    assert_eq!(path, vault.root().join("attachments/pic.png"));
    assert_eq!(origin, CardImageOrigin::Content);
}

// ไม่มีรูปที่ใดเลย (cover เป็นข้อความ เนื้อหาไม่มีรูป): การ์ดไม่มีรูป
#[test]
fn no_image_anywhere_is_none() {
    let vault = Fixture::new();
    vault.write("a.md", "---\ncover: plain\n---\nไม่มีรูป [[other]]\n");
    assert_eq!(cover_of(&vault.root(), &vault.row("a.md")), None);
}

// หลายแถวลิงก์ไปโน้ต book เดียวกัน: อ่านโน้ตนั้นครั้งเดียวต่อการโหลด (ตัวหารูปเดียวกัน)
// ลบ book.md หลังหาของแถวแรกแล้ว แถวที่สองยังได้รูปเดิมจากผลที่เก็บไว้ ไม่อ่านไฟล์ซ้ำ
#[test]
fn linked_note_is_read_once_per_load() {
    let vault = Fixture::new();
    vault.write("book.md", "---\ncover: \"[[dune.png]]\"\n---\n");
    vault.write("a.md", "---\ncover: \"[[book]]\"\n---\n");
    vault.write("b.md", "---\ncover: \"[[book]]\"\n---\n");
    let (a, b) = (vault.row("a.md"), vault.row("b.md"));
    let assets = AssetIndex::new(vault.root());
    let (first, _) = shown(card_cover(&assets, &a.cells, Some("cover")));
    fs::remove_file(vault.root().join("book.md")).unwrap();
    let (second, origin) = shown(card_cover(&assets, &b.cells, Some("cover")));
    assert_eq!(first, vault.root().join("attachments/dune.png"));
    assert_eq!(second, first);
    assert_eq!(
        origin,
        CardImageOrigin::Linked {
            note: "book".into()
        }
    );
}

// โน้ตนามสกุล .markdown (ตัวโหลดตารางอ่านได้) ก็เป็นโน้ตที่ลิงก์มาได้เหมือน .md
#[test]
fn linked_markdown_extension_note_is_used() {
    let vault = Fixture::new();
    vault.write("book.markdown", "---\ncover: \"[[dune.png]]\"\n---\n");
    vault.write("a.md", "---\ncover: \"[[book]]\"\n---\n");
    let (path, origin) = shown(cover_of(&vault.root(), &vault.row("a.md")));
    assert_eq!(path, vault.root().join("attachments/dune.png"));
    assert_eq!(
        origin,
        CardImageOrigin::Linked {
            note: "book".into()
        }
    );
}

// ลิงก์รูปแบบ path สัมพัทธ์จากโฟลเดอร์ของโน้ต (`../attachments/pic.png` ใน notes/a.md)
// หาจากโฟลเดอร์ของโน้ตก่อน ได้ attachments/pic.png ที่อยู่ใน vault
// ส่วนที่ถอยเกินราก vault ยังใช้ไม่ได้
#[test]
fn content_image_relative_to_the_note_folder() {
    let vault = Fixture::new();
    vault.write("notes/a.md", "ปก ![](../attachments/pic.png)\n");
    let (path, origin) = shown(cover_of(&vault.root(), &vault.row("notes/a.md")));
    assert_eq!(path, vault.root().join("attachments/pic.png"));
    assert_eq!(origin, CardImageOrigin::Content);
    vault.write("notes/b.md", "นอก ![](../../outside.png)\n");
    assert_eq!(cover_of(&vault.root(), &vault.row("notes/b.md")), None);
}

// รูปที่ชื่อไฟล์มีจุลภาค (`my, cover.png`) เป็นรูปเดียว ไม่ถูกแยกเป็น `my` กับ `cover.png`
// (ซึ่งจะได้ attachments/cover.png ผิดรูป)
#[test]
fn image_name_with_comma_is_one_image() {
    let vault = Fixture::new();
    vault.image("my, cover.png");
    vault.write("a.md", "![[attachments/my, cover.png]]\n");
    let (path, _) = shown(cover_of(&vault.root(), &vault.row("a.md")));
    assert_eq!(path, vault.root().join("attachments/my, cover.png"));
}

// โน้ตที่ลิงก์มามี frontmatter ที่ใช้ alias ซ้อนขยายเป็นข้อมูลมหาศาล (YAML bomb):
// ไม่อ่านค่าจากโน้ตนั้น การ์ดถอยไปใช้รูปในเนื้อหาของตัวเอง (ถ้าขยาย alias จนจบ จะได้รูปจาก cover ของโน้ตนั้นแทน)
#[test]
fn linked_note_with_yaml_alias_bomb_is_skipped() {
    let vault = Fixture::new();
    let items = vec!["x"; 300].join(", ");
    let aliases = vec!["*a"; 3000].join(", ");
    vault.write(
        "bomb.md",
        &format!("---\nlist: &a [{items}]\nboom: [{aliases}]\ncover: \"[[dune.png]]\"\n---\n"),
    );
    vault.write("a.md", "---\ncover: \"[[bomb]]\"\n---\n![[pic.png]]\n");
    let (path, origin) = shown(cover_of(&vault.root(), &vault.row("a.md")));
    assert_eq!(path, vault.root().join("attachments/pic.png"));
    assert_eq!(origin, CardImageOrigin::Content);
}

// ลิงก์ที่เป็น path (`sub/book`) จากโน้ตในโฟลเดอร์ `notes` หาโน้ตในโฟลเดอร์ของโน้ตก่อนทั้งสองนามสกุล:
// มี `notes/sub/book.markdown` ใกล้โน้ต และ `sub/book.md` ที่ราก vault ต้องได้โน้ตที่ใกล้ (.markdown)
// ไม่ใช่โน้ตที่รากเพียงเพราะ .md ถูกลองก่อน
#[test]
fn local_markdown_note_wins_over_root_md_note() {
    let vault = Fixture::new();
    vault.write("sub/book.md", "---\ncover: \"[[cover.png]]\"\n---\n");
    vault.write(
        "notes/sub/book.markdown",
        "---\ncover: \"[[dune.png]]\"\n---\n",
    );
    vault.write("notes/a.md", "---\ncover: \"[[sub/book]]\"\n---\n");
    let (path, _) = shown(cover_of(&vault.root(), &vault.row("notes/a.md")));
    assert_eq!(path, vault.root().join("attachments/dune.png"));
}

// โน้ตเดียวกันที่ถูกลิงก์มาด้วยหลายชื่อ (symlink ใน vault ชี้โน้ตเดียว) ถูกอ่านครั้งเดียวต่อการโหลด:
// หลังอ่านทางชื่อแรกแล้วเขียนทับโน้ตจริงด้วยรูปอื่น ชื่อที่สองยังได้รูปเดิม เพราะไม่อ่านโน้ตซ้ำ
#[cfg(unix)]
#[test]
fn one_linked_note_under_many_names_is_read_once() {
    let vault = Fixture::new();
    vault.write("book.md", "---\ncover: \"[[dune.png]]\"\n---\n");
    std::os::unix::fs::symlink(vault.root().join("book.md"), vault.root().join("alias.md"))
        .unwrap();
    vault.write("a.md", "---\ncover: \"[[book]]\"\n---\n");
    vault.write("b.md", "---\ncover: \"[[alias]]\"\n---\n");
    let (a, b) = (vault.row("a.md"), vault.row("b.md"));
    let assets = AssetIndex::new(vault.root());
    let (first, _) = shown(card_cover(&assets, &a.cells, Some("cover")));
    vault.write("book.md", "---\ncover: \"[[cover.png]]\"\n---\n");
    let (second, _) = shown(card_cover(&assets, &b.cells, Some("cover")));
    assert_eq!(second, first);
}

// โน้ตเดียวที่ถูกลิงก์จากสองชื่อในคนละโฟลเดอร์ (symlink): ผลที่จำไว้ต้องเหมือนหาใหม่ทุกครั้ง
// การ์ดที่ลิงก์ชื่อที่สองแสดงชื่อนั้นใต้รูป และรูปที่โน้ตลิงก์แบบ path สัมพัทธ์หาจากโฟลเดอร์ของชื่อนั้น
// ไม่ใช่ใช้ชื่อและโฟลเดอร์ของชื่อแรกที่ถูกหาก่อน
#[cfg(unix)]
#[test]
fn second_name_of_a_linked_note_keeps_its_own_name_and_folder() {
    let vault = Fixture::new();
    vault.write("book/book.md", "---\ncover: \"[[img/x.png]]\"\n---\n");
    for folder in ["book", "other"] {
        let path = vault.root().join(folder).join("img/x.png");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        image::RgbaImage::new(2, 2).save(path).unwrap();
    }
    std::os::unix::fs::symlink(
        vault.root().join("book/book.md"),
        vault.root().join("other/alias.md"),
    )
    .unwrap();
    vault.write("a.md", "---\ncover: \"[[book/book]]\"\n---\n");
    vault.write("b.md", "---\ncover: \"[[other/alias]]\"\n---\n");
    let (a, b) = (vault.row("a.md"), vault.row("b.md"));
    let shared = AssetIndex::new(vault.root());
    shown(card_cover(&shared, &a.cells, Some("cover")));
    let after_first = shown(card_cover(&shared, &b.cells, Some("cover")));
    let fresh = shown(cover_of(&vault.root(), &b));
    assert_eq!(after_first, fresh);
    assert_eq!(
        fresh,
        (
            vault.root().join("other/img/x.png"),
            CardImageOrigin::Linked {
                note: "alias".into()
            }
        )
    );
}

// path ที่ขึ้นต้นด้วย / คือจากราก vault: โน้ตในโฟลเดอร์ notes ที่มี notes/attachments/pic.png ด้วย
// ต้องได้รูปที่ราก (attachments/pic.png) ทั้ง cover ของตัวเอง, รูปในเนื้อหา, และโน้ตที่ cover ลิงก์ไป
// ([[/book]] ได้ book.md ที่ราก ไม่ใช่ notes/book.md)
#[test]
fn rooted_paths_skip_the_note_folder() {
    let vault = Fixture::new();
    vault.image("../notes/attachments/pic.png");
    vault.write(
        "notes/cover.md",
        "---\ncover: \"[[/attachments/pic.png]]\"\n---\n",
    );
    vault.write("notes/body.md", "![[/attachments/pic.png]]\n");
    vault.write("book.md", "---\ncover: \"[[dune.png]]\"\n---\n");
    vault.write("notes/book.md", "---\ncover: \"[[cover.png]]\"\n---\n");
    vault.write("notes/linked.md", "---\ncover: \"[[/book]]\"\n---\n");
    let at_root = |name: &str| vault.root().join("attachments").join(name);
    for (note, expected) in [
        ("notes/cover.md", at_root("pic.png")),
        ("notes/body.md", at_root("pic.png")),
        ("notes/linked.md", at_root("dune.png")),
    ] {
        let (path, _) = shown(cover_of(&vault.root(), &vault.row(note)));
        assert_eq!(path, expected, "{note}");
    }
}

// path ที่ขึ้นต้นด้วย / ที่ไม่มีไฟล์ที่ราก vault: ไม่ถอยไปหาไฟล์ชื่อเดียวกันในโฟลเดอร์อื่น
// (ชื่อเปล่า `[[pic.png]]` หาทั้ง vault ได้ แต่ `/pic.png` คือที่ราก vault เท่านั้น)
// ทั้ง cover ที่เป็นรูปและ cover ที่ลิงก์โน้ต `[[/book]]` ซึ่งมีแค่ sub/book.md
#[test]
fn rooted_names_do_not_fall_back_to_files_elsewhere() {
    let vault = Fixture::new();
    vault.image("pic.png");
    vault.write("sub/book.md", "---\ncover: \"[[pic.png]]\"\n---\n");
    vault.write("a.md", "---\ncover: \"[[/pic.png]]\"\n---\n");
    vault.write("b.md", "---\ncover: \"[[/book]]\"\n---\n");
    assert_eq!(
        cover_of(&vault.root(), &vault.row("a.md")),
        Some(CardCover::Broken {
            source: "pic.png".into(),
            error: AssetError::NotFound,
        })
    );
    assert_eq!(cover_of(&vault.root(), &vault.row("b.md")), None);
}

// โน้ตที่การ์ดลิงก์ไปฝังรูป a.png แล้ว b.png และ vault มีไฟล์ชื่อ "a.png, b.png" ด้วย:
// ลิงก์ในโน้ตอ่านมาแยกกันอยู่แล้ว การ์ดจึงได้ a.png ไม่ใช่ไฟล์ที่ชื่อเป็นสองชื่อรวมกัน
#[test]
fn linked_note_links_are_not_joined_into_one_name() {
    let vault = Fixture::new();
    vault.image("a.png");
    vault.image("b.png");
    vault.image("a.png, b.png");
    vault.write("book.md", "![[a.png]] ![[b.png]]\n");
    vault.write("card.md", "---\ncover: \"[[book]]\"\n---\n");
    let (path, _) = shown(cover_of(&vault.root(), &vault.row("card.md")));
    assert_eq!(path, vault.root().join("attachments/a.png"));
}

// ชื่อรูปเปล่า (`cover.png`) ที่มีทั้งข้างโน้ตและที่อื่นใน vault: ใช้รูปข้างโน้ตก่อน
// เหมือนลิงก์ที่เป็น path ส่วนโน้ตที่ไม่มีรูปข้าง ๆ ยังหาตามชื่อทั้ง vault ได้
#[test]
fn bare_image_names_prefer_the_note_folder() {
    let vault = Fixture::new();
    vault.image("cover.png");
    vault.write("notes/cover.png", "");
    image::RgbaImage::new(2, 2)
        .save(vault.root().join("notes/cover.png"))
        .unwrap();
    vault.write("notes/a.md", "---\ncover: cover.png\n---\n");
    vault.write("other/b.md", "---\ncover: cover.png\n---\n");
    let (near, _) = shown(cover_of(&vault.root(), &vault.row("notes/a.md")));
    assert_eq!(near, vault.root().join("notes/cover.png"));
    let (anywhere, _) = shown(cover_of(&vault.root(), &vault.row("other/b.md")));
    assert_eq!(anywhere, vault.root().join("attachments/cover.png"));
}
