# ADR-0001: Document–Property–Query–View เป็นแกนโดเมน

- สถานะ: Accepted
- วันที่: 2026-12-02
- ขอบเขต: mylist desktop และ reusable library ใน monorepo `bl1z`

## Context

ระบบต้องรองรับเอกสารและข้อมูลแบบ Notion/Obsidian และต่อยอดไปทาง Word/Excel/Drive ที่มีเอกสาร ตาราง และ widget ใช้ข้อมูลชุดเดียวกันได้ ปัจจุบัน ZIP มี `SavedItem`, `Experience`, `Collection`, `Doc`, `PropValue`, `Dashboard` และ renderer หลายเส้นทาง ขณะที่ `base-view` มี view implementation ซ้ำสองชุด

ถ้าถือ list, table, search และ dashboard เป็น feature แยกกัน จะเกิด source data, property lookup, formula และ query semantics ซ้ำ การเปลี่ยน Frontmatter จะไม่ไหลผ่านทุก view อย่างเป็นระบบ

## Decision

ยึดโมเดลและ ownership ต่อไปนี้:

```text
Vault adapter
  → Document
  → Dataset
  → Property resolver
  → Query
  → Projection
  → ViewDefinition / Dashboard composition
  → app renderer
```

1. `Document` เป็นข้อมูลต้นทาง: `path`, `filename`, Markdown body, Frontmatter และ links
2. Frontmatter เป็น stored properties; filename/path และ link เป็น properties ที่อ่านได้โดยไม่ต้องเขียนซ้ำในหัวไฟล์
3. `Property` รองรับ stored, file, link และ computed/formula properties
4. `Query` เป็นกลไกกลางของ search, filter, formula, computed property, sort, group, limit และ aggregate
5. `ViewDefinition` ใช้ YAML เป็นโครงสร้างของ source/query/presentation และไม่เก็บ document state
6. `Dashboard` เป็น view composition ที่ประกอบด้วย views/widgets จาก Dataset และ Query เดียวกัน
7. table, list, card, kanban และ dashboard เป็นหลาย View/Projection ของ Dataset เดียวกัน
8. `Projection` เป็นผลลัพธ์สำหรับ renderer; renderer อยู่ใน `apps/mylist` และไม่อ่าน vault หรือประเมินสูตรเอง
9. formula runtime มี owner เดียวคือ `crates/bl1z`; ห้ามคัดลอก evaluator/value ชุดที่สอง
10. executable อยู่ `apps/mylist`; domain/persistence/query อยู่ใน crate ตรรกะตาม AGENTS.md ซึ่งไม่มี GPUI

## Domain contracts ที่ต้องยึด

- `Document` ต้องอ่าน filename ได้แม้ไม่มี `title` ใน Frontmatter
- `PropertyValue` ต้องรองรับอย่างน้อย null, boolean, number, text, list และ link โดยเปิดทางให้เพิ่มชนิดใหม่
- `PropertyResolver` ต้องแยก stored/file/link/computed property ได้ และไม่เขียน computed property กลับ Frontmatter
- `Query` ต้องรับ Dataset และคืน Projection โดยไม่รับ GPUI/window/layout type
- `ViewDefinition` ต้องอ้าง property/query ด้วยชื่อเชิงข้อมูล ไม่ hard-code column payload ของ renderer
- `Dashboard` ต้องเรียก Query/Projection เดียวกับ view อื่น ไม่สร้าง data model/evaluator ของตัวเอง
- การเปลี่ยน Frontmatter ต้องทำให้ Query และทุก View ที่อ้าง property เห็นค่าใหม่เมื่อ refresh
- YAML ต้องเปลี่ยน view/query ได้โดยไม่ย้ายหรือแก้ Document

## Consequences

- `model.rs` เดิมต้องถูกทบทวน ไม่ใช่ย้ายทั้งไฟล์โดยถือ `Doc` เป็น model หลักทันที
- `dashboard.rs` ต้องแยก parsing/normalization ของ ViewDefinition ออกจาก Query และใช้ formula owner เดิม
- `search.rs` ต้องเป็น Query capability/adapter ไม่ใช่ semantics แยกจาก filter/formula
- `base-view` ต้องตรวจ call sites และอาจรวม view transformation ซ้ำ แต่ห้ามลาก GPUI เข้า core
- persistence migration และ semantic domain migration ต้องแยก commit/ขั้นตอน
- property type และ view type ใหม่ต้องเพิ่มผ่าน extension ของ contract เดิม ไม่แก้ storage ของ Document โดยไม่จำเป็น

## Rejected alternatives

- Dashboard เป็น subsystem ที่มี Document/Property/evaluator ของตัวเอง
- เก็บ property สำคัญไว้ใน YAML แทน Frontmatter
- บังคับสร้าง `title` ในทุกไฟล์เพื่อแทน filename
- สร้าง `crates/mylist-desktop` หรือใส่ GPUI ใน core
- คัดลอก formula evaluator/value จาก `bl1z` หรือ `base-rs`

## Amendment 2026-12-06: GPUI + A2UI boundary

- UI framework คือ **GPUI Kit 1.0** (`gpui-kit`, re-export `gpui` 0.3.0) เฉพาะ `apps/mylist` (อัปเกรดจาก 0.12 / `gpui-pre` 0.3.15 เมื่อ 2026-12-18); ย้ายจาก gpui 0.2.2 + `gpui-component` 0.5 เพื่อใช้ `LineDecoration`/`GutterMarker`
- ธีมมาจาก JSON (21 ชุดใน `apps/mylist/themes/`) และโหลดผ่าน `settings.json`; chrome อ่าน token จาก `Theme` ไม่ hardcode สี
- `search` เป็น Query capability ใน `mylist-core` (literal + fuzzy ด้วย nucleo + `VectorIndex`); UI เป็น overlay
- bookmark/breakpoint เก็บใน `~/.config/mylist/markers.json`; gutter จะใช้ `LineDecoration` ของ GPUI Kit
- **A2UI v1.0** ใช้เป็น protocol/model layer: `a2ui-base` (framework-agnostic) อยู่ใน domain crates; renderer คือ fork ของเรา `crates/a2ui-gpui` (UI-layer crate ที่ depend gpui ได้) และ `apps/mylist` เป็นผู้เปิด `backend` feature
- หลักการเดิมยังคงมีผล: core crates ห้ามมี GPUI/window/renderer
- เพิ่มข้อ: protocol A2UI อยู่ใน core, การ render A2UI surface อยู่ใน app; A2UI text ที่ agent ส่งมาเป็น data ไม่ใช่ i18n resource ของ app
- **UI หลักคือ native GPUI ที่เราสร้างเอง** (theme + icon อยู่ใน `apps/mylist`: `theme.rs`, `icons.rs`); **A2UI เป็นส่วนเสริม** (supplementary surfaces) ไม่ใช่ renderer หลัก
