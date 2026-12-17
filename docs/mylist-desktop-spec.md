# ข้อมูลจำเพาะแอปเดสก์ท็อป mylist

## เป้าหมาย

จัดรีโพ `bl1z` เป็น monorepo เดียวที่มี executable `apps/bl1z-app` และ reusable libraries ใต้ `crates` เพื่อสร้าง document/data workspace แบบ Notion + Obsidian ซึ่งเอกสาร ตาราง สูตร ลิงก์ และ widget ใช้ข้อมูลชุดเดียวกันได้

## แกนโดเมน

```text
Vault adapter
  → Document(path, filename, body, frontmatter, links)
  → Dataset
  → Property resolver
  → Query(search/filter/formula/sort/group/aggregate)
  → Projection
  → ViewDefinition(YAML)
  → app renderer
```

- Document คือ item/row ต้นทาง ไม่สร้าง `Doc` เป็นข้อมูลอีกชุดโดยไม่มีเหตุผล
- Frontmatter คือ stored properties
- filename/path และ links เป็น file/link properties ที่อ่านได้จาก Document
- computed/formula properties คำนวณจาก Query และไม่เขียนกลับ Frontmatter
- Query เป็นกลไกกลางของการค้นหา สูตร filter sort group limit และ aggregate
- table, list, card, kanban และ dashboard เป็น views ของ Dataset เดียวกัน
- Dashboard เป็น view composition ของ widgets/views ไม่ใช่ subsystem ข้อมูลแยก
- YAML เป็น ViewDefinition/query configuration ไม่ใช่ที่เก็บ Document state

## โครงสร้างรีโพ

```text
bl1z/
├── apps/bl1z-app/
│   ├── Cargo.toml
│   ├── src/main.rs app.rs input.rs icons.rs theme.rs
│   ├── assets/                 # dashboard/view YAML, icons, themes, plugins
│   └── tests/smoke.rs
└── crates/
    ├── mylist-core/            # domain, document, property, query, projection, persistence
    ├── bl1z/                    # formula runtime owner
    ├── bl1z-base/                 # typed Base/Dataview value layer + formula facade
    ├── base-view/               # Obsidian .base parser + dataset/filter/sort adapter; ไม่ใช่ renderer/core
    └── mylist-core/
```

`apps/bl1z-app` เรียก public interface ของ `crates/mylist-core`; core ไม่มี GPUI/window/input/rendering/asset path ของ app. `base-view` เป็นชั้นข้อมูลที่ไม่มี UI สำหรับอ่าน Obsidian `.base` และ dataset semantics ที่แอปใช้ในช่วง migration; ห้ามย้าย ownership ของ Document/Query/Projection จาก `mylist-core` มาไว้ที่ crate นี้

## Ownership และ contract

### Document / Property

`mylist-core` เป็นเจ้าของ Document, Dataset, PropertyValue, property type, filename/file properties, Frontmatter parsing และ link semantics. `title` เป็น optional property; ถ้าไม่มีให้ใช้ filename ตาม ViewDefinition

### Query / Formula

`mylist-core` เป็นเจ้าของ Query orchestration, search/filter/sort/group/limit/aggregate และ computed property resolution. Formula parsing/evaluation ใช้ `bl1z` ผ่าน seam เดียวเมื่อ parity ผ่าน; ห้ามมี evaluator/value ชุดที่สอง

### ViewDefinition / Projection

`mylist-core` เป็นเจ้าของการอ่านและ normalize YAML ViewDefinition รวมถึง projection ที่ไม่ผูก renderer. ViewDefinition ต้องอ้าง property/query และต้องเพิ่ม view/property type ได้โดยไม่เปลี่ยน Document storage โดยไม่จำเป็น

Dashboard เป็น ViewDefinition แบบ composition และใช้ Query/Projection เดียวกับ table/list/card/kanban

### Persistence

vault adapter เป็นเจ้าของ path safety, atomic write, migration, trash/restore และการอ่านเขียน Document/Frontmatter/YAML. ห้ามให้ app แปล raw file layout เองเกิน public interface

### App renderer

`apps/bl1z-app` เป็นเจ้าของ GPUI lifecycle, event/input, icons, themes และ renderer ของ Projection. Renderer ห้ามอ่านไฟล์หรือคำนวณสูตรเอง

## ลำดับการเพิ่มความสามารถ

1. ล็อก Document/Property/Dataset/Query/ViewDefinition/Projection contracts
2. ตรวจ reuse และความซ้ำของ `base-view`, `bl1z-base`, `bl1z`
3. ย้าย persistence/document behavior เข้า core ตาม contract ไม่ย้ายตามชื่อไฟล์
4. ทำ Query และ property resolver ให้ใช้ data source เดียว
5. ทำ YAML ViewDefinition และ dashboard composition
6. ผูก formula seam กับ `bl1z` หลัง parity tests
7. ย้าย GPUI software และ renderer ไป app

## ขอบเขตระยะนี้

ต้องรองรับ vault, filename, Frontmatter properties, links เดิมของ mylist, search/query, formula properties, table/list/card/kanban/dashboard, YAML view definitions, theme/icon/plugin assets, atomic persistence, migration, trash/restore และ path traversal protection

ไม่ทำ network sync, database, dynamic plugin sandbox หรือ abstraction ที่ไม่มี caller จริง

## เกณฑ์ยอมรับ

- `cargo test -p mylist-core` ทำงานโดยไม่มี display server
- Document ที่ไม่มี `title` ยังแสดง filename ได้
- Frontmatter เปลี่ยนแล้ว Query และทุก View ที่อ้าง property เห็นค่าหลัง refresh
- formula property ใช้เป็น column/filter/sort/group/widget input ได้ตาม contract
- dashboard ใช้ Dataset/Query/Projection เดียวกับ view อื่น
- YAML เปลี่ยน ViewDefinition ได้โดยไม่แก้ Document
- link เดิมของ mylist ยังอ่านและ query ได้
- core ไม่มี GPUI/eframe และ app เป็น owner ของ renderer
- workspace tests เดิมยังผ่าน


## เอกสารสเปกย่อยตาม spec-driven-development

- `docs/specs/mylist-capability-map.md` — capability map และ dependency direction
- `docs/specs/SPEC-document-store.md` — Document และ filesystem scheme
- `docs/specs/SPEC-property-system.md` — property types และ resolver
- `docs/specs/SPEC-query-engine.md` — query/search/formula/filter/sort/group/aggregate
- `.base` YAML — ตาม Obsidian Bases syntax (ดู `docs/adr/0003-obsidian-schema.md`)
- `tasks/plan.md` — build order และ verification gates
- `tasks/todo.md` — task checklist สำหรับ implementation
