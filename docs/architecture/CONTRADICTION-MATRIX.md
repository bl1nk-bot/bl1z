# Contradiction Matrix: Mylist desktop architecture

สถานะการตรวจ: 2026-12-02. เอกสารนี้เป็นผลจากการเทียบ source จริงในรีโพ, ZIP legacy, `base-view`, proto และเอกสาร spec ก่อนเริ่ม implementation

## สรุป source of truth

| พื้นที่ | Canonical owner | สิ่งที่ห้ามตีความปนกัน |
|---|---|---|
| Formula runtime | `crates/bl1z` | ห้ามคัดลอก lexer/parser/evaluator/value จาก ZIP หรือสร้าง evaluator ชุดที่สอง |
| Plugin contracts | `crates/bl1z/proto/bl1z_plugin.proto` | เป็น plugin manifest/store/script protocol เท่านั้น ไม่ใช่ Mylist Document/View schema |
| Document state | Markdown + Frontmatter ใน vault | Base YAML ไม่เก็บ rows หรือค่าที่คำนวณแล้ว |
| Mylist Base/Property/Query config | `schemas/*.schema.json` Draft 7 และ YAML instance ใน vault | JSON Schema ตรวจ config; ไม่แทน Document source of truth |
| Domain/reusable code | `crates` โดยไม่มี GPUI | `base-view` ที่มี UI/editor implementation เดิมไม่ใช่เหตุผลให้ลาก renderer เข้า core |
| Application renderer | `apps/mylist` | app อ่าน Projection ผ่าน public interface ไม่อ่าน raw vault และไม่ประเมินสูตรเอง |

## รายการ contradiction และ resolution

| Priority | หลักฐานที่ชนกัน | ปัญหา | Resolution ที่ล็อกแล้ว | สถานะ |
|---|---|---|---|---|
| P0 | `PLAN.md:222` บอก schema JSON 3 ชุด generate จาก proto แต่ proto มีเฉพาะ Plugin/Store/ScriptCall | เสี่ยงนำ plugin IDL ไปเป็น domain schema | ADR-0002 แยก plugin schema ออกจาก Mylist domain; Mylist ใช้ Draft 7 ใน `schemas/` | แก้แล้ว |
| P0 | ZIP `dashboard.rs` มี lexer/parser/evaluator ของตัวเอง แต่ `docs/function-ownership.md` ให้ `bl1z` เป็น formula owner | เกิด evaluator/value/parser ซ้ำและ semantics แยกกัน | ZIP evaluator เป็น compatibility reference/fixture; implementation ใช้ seam ของ `bl1z` เท่านั้น | แก้ในเอกสาร; ยังไม่เริ่มโค้ด |
| P0 | เป้าหมายกำหนด UI/GPUI อยู่ app แต่ `crates/base-view/src/main.rs` และ `editor.rs` มี UI/editor implementation | `base-view` มี ownership ซ้อนกับ app renderer | reuse เฉพาะ pure projection/contract ที่ตรง; renderer ใหม่อยู่ `apps/mylist`; ต้อง audit call sites ก่อนย้าย | ต้องทำก่อน implementation |
| P0 | ZIP model มี `Doc`/`SavedItem`/`Collection` ขณะที่ domain ใหม่ใช้ Document/Dataset | ย้าย model เดิมทั้งไฟล์จะสร้าง data model ซ้ำ | `Doc` เป็น legacy compatibility input; canonical model คือ Document และ Dataset ตาม ADR-0001 | แก้ใน ADR/spec |
| P1 | ZIP ใช้ `type: cards`, `type: kanban`, parser รับ `board`; canonical spec ใช้ `kind: card`, `kind: kanban` | writer/input semantics ไม่เป็นคำเดียวกัน | reader รับ `cards`→`card`, `kanban`/`board`→`kanban`; writer ใช้ canonical kind เท่านั้น | แก้แล้ว |
| P1 | ผู้ใช้ใช้คำ Kanban ปนกับ select/board | ถ้าไม่แยกจะออกแบบ property และ renderer ผิด | `select`/`multi_select` คือ property type; `kanban` คือ board view; `board` คือ legacy alias | แก้ใน glossary/spec |
| P1 | `base-view/src/lib.rs` และ `editor.rs` มี `ViewKind` ซ้ำ | มี contract และ implementation ซ้ำสองชุด | ต้องเลือก pure contract ที่จะเป็น reusable seam เดียวก่อนสร้าง `mylist-core`; ห้าม copy enum เข้า app/core หลายชุด | ต้องทำเป็น implementation task |
| P1 | legacy `dashboard.yaml` ใช้ `displayName`, `groupBy`, `filters`, `order`; canonical YAML ใช้ snake_case และ Query object | parser ใหม่อาจทำให้ vault เดิมใช้ไม่ได้ | compatibility normalizer เป็นหน้าที่ของ view-schema; writer canonical snake_case | แก้ใน spec/schema |
| P1 | legacy `groupBy` ใช้ category/text ได้ แต่ Kanban ใหม่เน้น select | migration ที่บังคับ select จะทำข้อมูล legacy หาย | Kanban รับ group property ที่ resolver จัดกลุ่มได้; select/multi_select เป็น recommended board source ไม่ใช่ hard requirement | แก้ใน spec |
| P1 | `SPEC-view-base-schema` เดิมบอก `views[].kind` extensible แต่ schema หากใช้ enum จะปิด extension | schema กับ requirement future extension ขัดกัน | schema ใช้ stable-name pattern; built-ins documented, extension kind parse ได้เป็น unsupported state | แก้แล้ว |
| P2 | `docs/PRD.md` และ `docs/achives/SPEC_V1.md` ใช้ scope bl1z formula library แต่ชื่อเอกสารอยู่ใต้ docs เดียวกับ Mylist | คนอ่านอาจคิดว่าเป็น current Mylist domain spec | ระบุสถานะ legacy/formula-runtime reference และให้ ADR/spec ใหม่เป็น canonical | ต้องติดป้ายเอกสาร |
| P2 | ZIP `vaultmeta.rs` tolerant ต่อ missing/corrupt metadata ขณะที่ document-store spec กำหนด diagnostics/path safety | ถ้าไม่ทำ contract จะเกิด behavior ต่างกันระหว่าง migration กับ native vault | รักษา missing/corrupt distinction และ diagnostics ใน document-store contract; migration ห้ามทับ source | แก้ใน spec; ต้องมี tests |
| P2 | preference เดิมชอบ jsonbin แต่ filesystem scheme เป็น offline-first | network config source จะทำให้ checkout/migration reproducibility หาย | `jsonbin` ไม่เป็น source of truth; local repo/schema/vault เป็น canonical ตาม ADR-0002 | แก้แล้ว |

## Checklist ก่อนเริ่ม production implementation

### P0 — ต้องผ่านก่อนสร้าง `apps/mylist` หรือ core

- [ ] เพิ่ม contract test ยืนยัน formula call ผ่าน owner เดียวของ `bl1z`
- [ ] audit `base-view` ว่าส่วนใดเป็น pure projection/contract และส่วนใดเป็น UI/editor ที่ต้องไม่ย้ายเข้า core
- [ ] ล็อกชื่อ public domain types ชุดเดียว: Document, Dataset, PropertyValue, QueryResult, Projection, ViewDefinition
- [ ] เพิ่ม schema fixture ที่ parse ได้ทั้ง canonical Base YAML และ normalized legacy dashboard
- [ ] ตรวจทุก spec ว่าไม่อ้าง proto plugin เป็น domain schema

### P1 — ต้องผ่านก่อน migration/parser implementation

- [ ] test aliases `board`, `kanban`, `cards`, `card`
- [ ] test `displayName`/`groupBy`/`filters`/`order` normalize เป็น canonical snake_case
- [ ] test select option identity ใช้ `id` ไม่ใช่ label
- [ ] test Kanban columns: declared option order, unknown values, `(empty)`, multi-select duplication policy
- [ ] test dashboard widget ใช้ Query/Projection semantics เดียวกับ table/list/card/kanban

### P2 — เอกสารและ compatibility hygiene

- [ ] ติดป้าย `docs/PRD.md` และ `docs/achives/SPEC_V1.md` เป็น formula-runtime historical/reference
- [ ] เก็บ migration matrix ของ root-level ZIP metadata ให้ตรงกับ document-store spec
- [ ] ตรวจ `git diff --check`, JSON parse และ schema validation ใน CI เมื่อมี implementation

## Canonical document map

เอกสารที่ใช้ตัดสินใจปัจจุบันคือ `docs/adr/0001-document-property-query-view.md`, `docs/adr/0002-schema-authority.md`, `docs/specs/mylist-capability-map.md`, `docs/specs/SPEC-document-store.md`, `docs/specs/SPEC-property-system.md`, `docs/specs/SPEC-query-engine.md`, `docs/specs/SPEC-view-base-schema.md` และไฟล์ใน `schemas/`. `docs/PRD.md` กับ `docs/achives/SPEC_V1.md` เป็นเอกสารอ้างอิงของ formula runtime ไม่ใช่ Mylist workspace spec
