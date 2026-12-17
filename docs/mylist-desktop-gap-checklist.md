# เช็คลิสต์ architecture และ implementation ของ mylist desktop

## P0 — domain contract ก่อนเขียนโค้ด

- [ ] `Document` เป็นข้อมูลต้นทาง: path, filename, body, Frontmatter, links
- [ ] `Item` เป็นคำเรียกใน UI ไม่ใช่ model ข้อมูลซ้ำกับ Document
- [ ] Frontmatter เป็น stored properties; filename/path/link เป็น properties ที่อ่านได้
- [ ] `title` เป็น optional; ไม่มี title ต้อง fallback เป็น filename
- [ ] `PropertyValue` รองรับ null, boolean, number, text, list และ link
- [ ] computed/formula property ไม่เขียนกลับ Frontmatter
- [ ] `Dataset` คือชุด Document ที่ Query/View ใช้ร่วมกัน
- [ ] `Query` รวม search, filter, formula, computed property, sort, group, limit, aggregate
- [ ] `ViewDefinition` ใช้ YAML กำหนด source/query/presentation และไม่เก็บ document state
- [ ] Dashboard เป็น view composition ไม่ใช่ data/evaluator subsystem แยก
- [ ] table/list/card/kanban/dashboard เป็น views/projections ของ Dataset เดียวกัน
- [ ] renderer รับ Projection และไม่อ่าน vault/ประเมินสูตรเอง

## P0 — ownership

- [ ] executable อยู่ `apps/bl1z-app` และ package/binary ชื่อ `mylist`
- [ ] reusable domain/query/persistence อยู่ `crates/mylist-core`
- [ ] ไม่มี `crates/mylist-desktop`
- [ ] core ไม่มี gpui, eframe, window lifecycle, renderer, IME callback หรือ app asset path
- [ ] `bl1z` เป็น owner ของ formula runtime เพียงชุดเดียว
- [ ] ไม่คัดลอก evaluator/value/builtins ไป core หรือ app
- [ ] `bl1z-base` และ `base-view` ใช้เมื่อ public contract ตรงจริงและมี caller

## P1 — behavior

- [ ] อ่าน/เขียน Markdown และ Frontmatter โดยรักษา filename/path
- [ ] file properties (`file.name`, `file.basename`, `file.ext`, `file.folder`) มี semantics เดียว
- [ ] link เดิมของ mylist อ่านได้และใช้ใน Query ได้
- [ ] formula property ใช้เป็น column/filter/sort/group/widget input ได้
- [ ] YAML เปลี่ยน ViewDefinition/query ได้โดยไม่แก้ Document
- [ ] refresh หลังแก้ Frontmatter ทำให้ทุก view เห็น property ใหม่
- [ ] migration `data.json -> collection.json` ไม่ทับข้อมูลเดิม
- [ ] atomic write ไม่ทิ้ง `.tmp`
- [ ] broken JSON แยก missing กับ corrupt และไม่เขียนทับเงียบ
- [ ] `.trash` ย้าย/restore/purge ทำงานครบ
- [ ] path traversal ถูกปฏิเสธ
- [ ] search ไทย/อังกฤษและ filter ใช้ property semantics ร่วมกัน

## P1 — view/projection

- [ ] ViewDefinition parse/normalize ได้จาก YAML
- [ ] Query คืน Projection ที่ไม่ผูก GPUI
- [ ] table/list/card/kanban ใช้ query/projection เดียวกัน
- [ ] dashboard widgets ใช้ query/projection เดียวกัน
- [ ] เพิ่ม property type/view type ได้โดยไม่แก้ Document storage โดยไม่จำเป็น
- [ ] renderer อยู่ใน app และทำเฉพาะ layout/event wiring

## P2 — verification และความสะอาด

- [ ] `cargo test -p mylist-core` ผ่านโดยไม่มี display server
- [ ] `cargo test --workspace` ผ่าน
- [ ] `cargo tree -p mylist-core` ไม่มี UI dependency
- [ ] `cargo fmt --all -- --check` ผ่าน
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings` ผ่าน
- [ ] `git diff --check` ผ่าน
- [ ] ไม่มี source ซ้ำระหว่าง app/core
- [ ] ไม่มี target, tmp, env, screenshot ซ้ำ หรือ generated ขยะใน source tree
- [ ] Linux build ระบุ `libxkbcommon-dev` และ `libxkbcommon-x11-dev`

## สิ่งที่ตั้งใจไม่ทำ

- [ ] ไม่ทำ dashboard เป็น subsystem แยก
- [ ] ไม่เก็บ property หลักใน YAML แทน Frontmatter
- [ ] ไม่บังคับสร้าง title ในทุกไฟล์
- [ ] ไม่สร้าง service/repository/database/sync layer ที่ไม่มี caller
- [ ] ไม่ย้าย GPUI ไปอยู่ใน crate
