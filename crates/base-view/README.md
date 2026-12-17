# base-view

`base-view` เป็นชั้นข้อมูลแบบไม่มี UI สำหรับอ่านและประมวลผล Obsidian Bases (`.base`) รวมถึงสร้างตารางจาก Markdown frontmatter, CSV และ TSV

## ดูแลเรื่อง
- parser ของ Obsidian `.base` และ loader frontmatter/CSV/TSV
- filter, sort, limit และ property type
- ไม่ดูแล: UI และ renderer (อยู่ใน `apps/bl1z-app`)

## ความสามารถ

- parse `.base` YAML ด้วย `BaseFile`, `View`, `Sort`, `GroupBy` และ `PropertyConfig`
- โหลด dataset เป็น `Table` ที่ประกอบด้วย `columns` และ `Row`
- คำนวณ automatic `file.*` properties จาก vault/file จริง: `name`, `basename`, `path`,
  `folder`, `ext`, `size`, `ctime`, `mtime`, `day`, `tags`, `etags`, `outlinks`,
  `embeds` และ `inlinks`
- ตรวจ path ให้อยู่ภายใน dataset root
- filter ด้วย expression, sort หลายคีย์ และจำกัดจำนวนแถวด้วย `limit`
- infer ชนิด property สำหรับชั้น renderer

crate นี้ไม่ผูกกับ GPUI หรือ eframe จึงนำไปใช้กับ renderer อื่นได้ แอป `mylist` เป็นผู้เลือกว่าจะนำ `Table` ไปแสดงผลด้วย UI อย่างไร

## ตัวอย่าง

```rust
use base_view::{dataset, BaseFile};
use std::path::Path;

let base = BaseFile::parse("views:\n  - type: table\n    name: Tasks\n    order: [file.name]\n").unwrap();
let view = &base.views[0];
let table = dataset::load(Path::new("vault"), &[], &view.order).unwrap();
```

## ตรวจสอบ

```bash
cargo test -p base-view
cargo test -p base-view --doc
```

คีย์ `.base` ที่ไม่อยู่ใน syntax ที่รองรับจะถูกปฏิเสธตามกติกาใน `obsidian.rs`; การรองรับชนิด view ใหม่ควรเพิ่ม contract test ก่อน
