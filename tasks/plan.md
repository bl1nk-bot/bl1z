# Plan: mylist document workspace schema

## Objective

นำสเปก `document-store`, `property-system`, `query-engine` และ `view-base-schema` ไปสู่ implementation แบบ dependency-first โดยยังไม่เริ่ม app renderer จน core contracts ผ่าน

## Build order

`document-store → property-system → query-engine → view-schema → projection → app-renderer`

## Verification gates

- Gate A: capability map, schema authority และ contradiction matrix ผ่านการ review
- Gate B: contract tests ของ Document/Property/Persistence ผ่าน
- Gate C: Query compatibility fixtures กับ ZIP และ formula owner ผ่าน
- Gate D: Base YAML normalization และ view projections ผ่าน
- Gate E: GPUI app wiring ใช้ Projection โดยไม่ duplicate core semantics

## Work items

- [x] `workspace-layout`: แยก executable ไป `apps/mylist` และ reusable seam ไป `crates/mylist-core`
  - Acceptance: workspace มี app/core members; app เรียก core ได้; core ไม่มี UI dependency; `base-view`/`markdown-editor` ถูกระบุเป็น legacy compatibility
  - Verify: `cargo test --workspace` และ `cargo run -p mylist`
  - Review: ตรวจ dependency graph และ ownership ของ legacy crates ก่อนแตก branch `feat/mylist-document-store`

- [x] `schema-authority`: ตรวจ JSON Schema Draft 7 และ compatibility fixtures ก่อนสร้าง parser
  - Acceptance: `schemas/mylist-base.schema.json`, `mylist-property.schema.json`, `mylist-query.schema.json` parse ได้; canonical fixture มี select และ kanban; plugin proto ไม่ถูกอ้างเป็น domain schema
  - Verify: `python3 -m json.tool` กับ schema และ fixture JSON; ตรวจ `docs/architecture/CONTRADICTION-MATRIX.md`

- [x] `document-store`: สร้าง Document, Markdown/Frontmatter parser, safe path, atomic write, migration และ trash contract บน branch `feat/mylist-document-store`
  - Acceptance: filename/title fallback, missing/corrupt/path safety และ migration tests ผ่าน
  - Verify: `cargo test -p mylist-core --test document_store_contract --test migration_contract`
  - Checkpoint: `docs/checkpoints/2026-12-02-document-store.md`; implementation commit `111b7a0`
  - Gate: เปิด PR #69 เพื่อ human review แล้ว; ห้ามแตก `feat/mylist-property-system` จนกว่า PR จะผ่าน review และ merge

- [ ] `property-system`: สร้าง PropertyValue, PropertyType, resolver และ legacy mapping บน branch `feat/mylist-property-system` หลัง review document-store
  - Acceptance: stored/file/link/formula/rollup source แยกได้; formula ไม่เขียนกลับ
  - Verify: `cargo test -p mylist-core --test property_contract`

- [ ] `query-engine`: รวม search/filter/formula/computed/sort/group/limit/aggregate บน branch `feat/mylist-query-engine` หลัง review property-system
  - Acceptance: query result deterministic และ search modes เดิมผ่าน fixtures
  - Verify: `cargo test -p mylist-core --test query_contract --test search_compatibility`

- [ ] `view-schema`: parse canonical Base YAML, normalize legacy dashboard.yaml, validate references
  - Acceptance: 5 legacy views parse; canonical writer เป็น snake_case; malformed input มี diagnostics
  - Verify: `cargo test -p mylist-core --test base_schema_contract`

- [ ] `projection`: สร้าง row/list/card/kanban/widget projection จาก QueryResult เดียว
  - Acceptance: Kanban grouping และ dashboard aggregate ไม่สร้าง data path ใหม่
  - Verify: `cargo test -p mylist-core --test projection_contract`

- [ ] `app-renderer`: ย้าย GPUI renderer ให้ consume projections
  - Acceptance: app ไม่อ่าน vault/ประเมินสูตรเอง; modes เดิมแสดงผลได้
  - Verify: `cargo test -p mylist --test smoke` และ `cargo check -p mylist`

## Boundaries

Always: test-first, deterministic ordering, no UI dependency in core, preserve legacy input. Ask first: changing file format defaults, adding runtime dependency, changing formula semantics. Never: copy formula evaluator, store document rows in YAML, put GPUI in `crates`.
