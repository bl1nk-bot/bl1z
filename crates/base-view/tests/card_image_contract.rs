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
