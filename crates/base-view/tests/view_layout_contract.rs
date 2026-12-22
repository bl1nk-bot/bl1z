//! contract: วิว cards, list, kanban, map มีตรรกะของตัวเองใน base-view (ไม่มี GPUI)
//! แอปและภาพย่อแค่วาดตามผลนี้

use base_view::dataset::Row;
use base_view::layout::{self, ViewKind};
use base_view::{BaseFile, Table};
use std::collections::BTreeMap;

fn row(path: &str, pairs: &[(&str, &str)]) -> Row {
    Row {
        path: path.into(),
        cells: pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<BTreeMap<_, _>>(),
    }
}

#[test]
fn view_kind_parses_supported_types_and_rejects_unknown() {
    for (text, kind) in [
        ("table", ViewKind::Table),
        ("cards", ViewKind::Cards),
        ("list", ViewKind::List),
        ("kanban", ViewKind::Kanban),
        ("map", ViewKind::Map),
    ] {
        assert_eq!(ViewKind::parse(text).unwrap(), kind);
    }
    assert!(ViewKind::parse("calendar").is_err());
}

#[test]
fn view_option_reads_extra_keys_without_note_prefix() {
    let base = BaseFile::parse(
        "views:\n  - type: cards\n    name: C\n    image: note.cover\n  - type: map\n    name: M\n",
    )
    .unwrap();
    assert_eq!(
        layout::view_option(&base.views[0], "image").as_deref(),
        Some("cover")
    );
    assert_eq!(layout::view_option(&base.views[1], "image"), None);
}

#[test]
fn kanban_needs_group_by() {
    let base = BaseFile::parse(
        "views:\n  - type: kanban\n    name: K\n    groupBy:\n      property: status\n  - type: kanban\n    name: Bad\n",
    )
    .unwrap();
    let table = Table {
        columns: vec!["status".into()],
        rows: vec![
            row("a.md", &[("status", "todo")]),
            row("b.md", &[("status", "done")]),
        ],
    };
    let columns = layout::kanban_columns(&table, &base.views[0]).unwrap();
    assert_eq!(
        columns.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(),
        ["done", "todo"]
    );
    assert!(layout::kanban_columns(&table, &base.views[1]).is_err());
}

/// โน้ตในวิวเป็นจุด ลิงก์ระหว่างโน้ตในวิวเป็นเส้น (จาก file.inlinks ที่ resolve แล้ว)
/// ลิงก์จากโน้ตนอกวิวไม่มีเส้น ชื่อจุดคือ file.basename
#[test]
fn map_graph_draws_links_between_notes_in_view() {
    let root = std::path::Path::new("/vault");
    let table = Table {
        columns: vec![],
        rows: vec![
            row("/vault/a.md", &[("file.basename", "a")]),
            row(
                "/vault/b.md",
                &[("file.basename", "b"), ("file.inlinks", "a.md, outside.md")],
            ),
            row(
                "/vault/sub/c.md",
                &[("file.basename", "c"), ("file.inlinks", "b.md")],
            ),
        ],
    };
    let graph = layout::map_graph(&table, root, 10);
    assert_eq!(
        graph
            .nodes
            .iter()
            .map(|n| n.label.as_str())
            .collect::<Vec<_>>(),
        ["a", "b", "c"]
    );
    assert_eq!(graph.edges, vec![(0, 1), (1, 2)]);
    assert_eq!(graph.hidden, 0);
}

/// เกิน cap: เก็บจุดแรกตามลำดับของวิว บอกจำนวนที่ซ่อน และไม่มีเส้นไปจุดที่ซ่อน
/// ตำแหน่งจุดอยู่ในกรอบ 0..=1 และเหมือนเดิมทุกครั้งที่คำนวณ
#[test]
fn map_graph_caps_nodes_with_stable_positions() {
    let root = std::path::Path::new("/vault");
    let table = Table {
        columns: vec![],
        rows: vec![
            row("/vault/a.md", &[]),
            row("/vault/b.md", &[("file.inlinks", "a.md")]),
            row("/vault/c.md", &[("file.inlinks", "a.md")]),
        ],
    };
    let graph = layout::map_graph(&table, root, 2);
    assert_eq!(graph.nodes.len(), 2);
    assert_eq!(graph.hidden, 1);
    assert_eq!(graph.edges, vec![(0, 1)]);
    assert_eq!(graph.nodes[0].label, "a.md");
    for node in &graph.nodes {
        assert!((0.0..=1.0).contains(&node.x) && (0.0..=1.0).contains(&node.y));
    }
    assert_eq!(graph, layout::map_graph(&table, root, 2));
}

// ชื่อที่แสดงของแถว (หัวการ์ด, รายการ, การ์ด kanban) ใช้กติกาเดียวทั้งแอปและภาพย่อ:
// ค่าคอลัมน์แรกถ้ามี, ไม่มีก็ชื่อไฟล์ไม่รวมนามสกุล
#[test]
fn row_title_uses_first_column_then_file_name() {
    use base_view::layout::row_title;
    let cells = BTreeMap::from([("title".to_string(), "Alpha".to_string())]);
    assert_eq!(row_title(Some("title"), "notes/a.md", &cells), "Alpha");
    let empty = BTreeMap::from([("title".to_string(), String::new())]);
    assert_eq!(row_title(Some("title"), "notes/a.md", &empty), "a");
    assert_eq!(row_title(None, "notes/b.md", &BTreeMap::new()), "b");
}

// หัวกลุ่ม (ตาราง, คอลัมน์ kanban) บอกชื่อกลุ่มและจำนวน; กลุ่มค่าว่างแสดงเป็น "—"
#[test]
fn group_title_shows_key_or_dash_with_count() {
    use base_view::layout::{group_title, EMPTY_VALUE};
    assert_eq!(group_title("todo", 3), "todo (3)");
    assert_eq!(group_title("", 2), format!("{EMPTY_VALUE} (2)"));
}

/// kanban ที่มีคอลัมน์มากกว่าเพดาน: เก็บ `max` คอลัมน์แรกตามลำดับเดิม
/// และนับแถวทั้งหมดในคอลัมน์ที่ไม่ได้เก็บเป็นจำนวนที่ซ่อน (ไม่มีแถวหายเงียบ)
#[test]
fn kanban_keeps_first_columns_and_counts_hidden_rows() {
    let groups: Vec<base_view::RowGroup> = (0..5)
        .map(|index| base_view::RowGroup {
            key: format!("k{index}"),
            rows: (0..=index)
                .map(|n| row(&format!("{index}-{n}.md"), &[]))
                .collect(),
        })
        .collect();
    let (kept, hidden) = layout::first_columns(groups.clone(), 3);
    assert_eq!(
        kept.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(),
        ["k0", "k1", "k2"]
    );
    assert_eq!(hidden, 4 + 5);
    let (all, none) = layout::first_columns(groups, 10);
    assert_eq!((all.len(), none), (5, 0));
}

/// groupBy ที่เขียนแบบ Obsidian `note.status` จัดกลุ่มตามค่า `status` ของโน้ต
/// เหมือนเขียน `status` (ช่องของแถวใช้ชื่อ property ตรง ๆ ไม่มี `note.` นำหน้า)
#[test]
fn kanban_groups_by_note_prefixed_property() {
    let base = BaseFile::parse(
        "views:\n  - type: kanban\n    name: K\n    groupBy:\n      property: note.status\n",
    )
    .unwrap();
    let table = Table {
        columns: vec!["status".into()],
        rows: vec![
            row("a.md", &[("status", "todo")]),
            row("b.md", &[("status", "done")]),
        ],
    };
    let columns = layout::kanban_columns(&table, &base.views[0]).unwrap();
    assert_eq!(
        columns.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(),
        ["done", "todo"]
    );
}

/// vault ที่เปิดผ่าน path ที่ไม่ใช่ path จริง (symlink ไปโฟลเดอร์ vault): map ยังมีเส้นลิงก์ครบ
/// เหมือนเปิดผ่าน path จริง (ชื่อจุดของแต่ละโน้ตต้องคิดจาก vault เดียวกัน ไม่หลุดเหลือแค่ชื่อไฟล์)
#[cfg(unix)]
#[test]
fn map_graph_keeps_links_when_vault_is_opened_through_a_symlink() {
    let base = tempfile::tempdir().unwrap();
    let real = base.path().join("real");
    std::fs::create_dir_all(real.join("sub")).unwrap();
    std::fs::create_dir_all(real.join("other")).unwrap();
    std::fs::write(real.join("sub/a.md"), "# a\n").unwrap();
    std::fs::write(real.join("other/b.md"), "[[sub/a]]\n").unwrap();
    let link = base.path().join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let files = [
        std::path::PathBuf::from("sub/a.md"),
        std::path::PathBuf::from("other/b.md"),
    ];
    let through_real = base_view::Vault::new(&real).load(&files, &[]).unwrap();
    let through_link = base_view::Vault::new(&link).load(&files, &[]).unwrap();
    let expected = layout::map_graph(&through_real, &real, 10).edges;
    assert_eq!(expected.len(), 1);
    assert_eq!(layout::map_graph(&through_link, &link, 10).edges, expected);
}

/// โน้ตที่ชื่อมี ", " (`a, b.md`) ลิงก์ไปโน้ตอื่น: เส้นมาจากโน้ตนั้นทั้งชื่อ
/// ไม่แตกเป็น `a` กับ `b.md` จนเส้นหาย หรือไปลากจากโน้ต `b.md` ที่ไม่ได้ลิงก์
#[test]
fn map_graph_keeps_source_names_with_commas() {
    let root = std::path::Path::new("/vault");
    let table = Table {
        columns: vec![],
        rows: vec![
            row("/vault/a, b.md", &[]),
            row("/vault/b.md", &[]),
            row("/vault/target.md", &[("file.inlinks", "a, b.md")]),
        ],
    };
    assert_eq!(layout::map_graph(&table, root, 10).edges, vec![(0, 2)]);
}
