# แผนจัดโครงสร้างและสร้างแอปเดสก์ท็อป mylist

> สำหรับผู้ปฏิบัติงาน: อ่าน `docs/mylist-desktop-spec.md`, `docs/GLOSSARY.md` และ `docs/adr/0001-document-property-query-view.md` ก่อนเริ่ม ทำทีละ task และห้ามสร้าง abstraction นอก contract

**เป้าหมาย:** สร้าง monorepo ที่มี `apps/mylist` เป็น executable และมี reusable core สำหรับ Document, Property, Dataset, Query, Projection, ViewDefinition และ Vault โดยให้ table/list/card/kanban/dashboard เป็น views ของข้อมูลชุดเดียวกัน

**Architecture:** `Vault adapter → Document → Property resolver → Query → Projection → ViewDefinition → app renderer`. Dashboard เป็น view composition; formula runtime มี owner เดียวคือ `bl1z`; GPUI อยู่ใน app เท่านั้น; A2UI v1.0 (`a2ui-base`) เป็น protocol/model layer ใน core และ renderer (`a2ui-gpui`) อยู่ใน app

**Tech Stack:** Rust workspace, **GPUI Kit 0.12** (`gpui-kit` re-export `gpui-pre` 0.3.x) + `a2ui-gpui` เฉพาะ app, `a2ui-base` (framework-agnostic) ใน core, `nucleo-matcher` สำหรับ fuzzy search ใน core, serde/serde_json/serde_yaml/TOML/anyhow ตามการใช้งานจริง, `bl1z` formula runtime

> **บันทึก deviation:** แผนเดิมใช้ชื่อ `serde_yml` แต่ workspace ที่ตรวจสอบและ crate ที่รองรับ MSRV ปัจจุบันใช้ `serde_yaml = 0.9` อยู่แล้ว ทั้ง migration, DocumentStore และ schema fixture จึงคง `serde_yaml` เพื่อรักษา API/พฤติกรรมที่ผ่าน contract tests และไม่เปลี่ยน dependency โดยไม่มี compatibility proof

**Spec:** `docs/mylist-desktop-spec.md`

## Global Constraints

- executable อยู่ `apps/mylist`; ห้ามสร้าง `crates/mylist-desktop`
- core ห้ามมี GPUI/window/renderer/IME/app asset path
- Document มี filename/path/body/Frontmatter/links; title เป็น optional
- YAML เป็น ViewDefinition/query configuration ไม่ใช่ document state
- Query รวม search/filter/formula/computed property/sort/group/limit/aggregate
- Dashboard ใช้ Dataset/Query/Projection เดียวกับ views อื่น
- formula implementation มี owner เดียวคือ `bl1z`
- ทุก behavior change ใช้ TDD และทุก increment ต้องมี verification กับ atomic commit

## Review Focus

- Document ไม่มี title: renderer ต้อง fallback filename
- Frontmatter เปลี่ยน: Query และทุก view ที่อ้าง property ต้องเห็นค่าใหม่หลัง refresh
- formula property: ต้องใช้เป็น column/filter/sort/group/widget input ได้โดยไม่เขียนกลับ Frontmatter
- YAML เปลี่ยน view: ต้องเปลี่ยน presentation/query โดยไม่แก้ Document
- missing/corrupt file: persistence ต้องแยก semantics และไม่เขียนทับข้อมูลเงียบ

---

### Task 1: ล็อก domain vocabulary และ package ownership

**Files:** `docs/GLOSSARY.md`, `docs/adr/0001-document-property-query-view.md`, `Cargo.toml`, package manifests

**Produces:** workspace ownership ที่ชัดเจน; `apps/mylist` เป็น binary; `crates/mylist-core` เป็น library ที่ compile ได้โดยไม่มี UI dependency

- [ ] ตรวจ contract ใน glossary/ADR กับ source จริงและบันทึกข้อขัดแย้ง
- [ ] เขียน failing compile contract สำหรับ app ที่ import core public types
- [ ] เพิ่ม workspace members แยก `apps/mylist` และ `crates/mylist-core`
- [ ] สร้าง manifests โดยให้ GPUI อยู่ app เท่านั้น
- [ ] รัน core/app compile checks และ `git diff --check`
- [ ] Commit: `chore: establish mylist app and core ownership`

### Task 2: สร้าง Document, Property และ Dataset contract

**Files:** `crates/mylist-core/src/document.rs`, `property.rs`, `dataset.rs`, public exports, contract tests

**Produces:** Document ที่มี path/filename/body/frontmatter/links; PropertyValue และ property kinds; Dataset ที่ส่งต่อให้ Query

- [ ] เขียน failing tests สำหรับ filename fallback, Frontmatter stored property, file properties และ link property
- [ ] กำหนด public types โดยไม่ผูก serde shape กับ renderer เช่น `Document`, `PropertyValue`, `PropertyKind`, `Dataset`
- [ ] ย้าย/แปลง behavior จาก ZIP เฉพาะที่ตรง contract; ไม่ย้าย `Doc`/`PropValue` ทั้งชุดโดยอัตโนมัติ
- [ ] รัน contract tests และตรวจไม่มี computed property เขียนกลับ Frontmatter
- [ ] Commit: `feat: define document and property domain contracts`

### Task 3: ทำ Vault persistence adapter

**Files:** `crates/mylist-core/src/vault.rs`, `frontmatter.rs`, `vaultmeta.rs`, persistence contract tests

**Produces:** adapter สำหรับอ่าน/เขียน Document, YAML และ metadata พร้อม migration, atomic write, trash/restore และ path safety

- [ ] เขียน failing tests สำหรับ missing/corrupt, migration, atomic write, trash/restore และ traversal
- [ ] ย้าย implementation ที่พิสูจน์แล้วจาก ZIP โดยทำให้คืน Document ไม่ใช่ raw UI state
- [ ] รักษา filename/path และ link semantics
- [ ] ตรวจว่า app ไม่ต้องรู้ file layout ภายใน
- [ ] Commit: `feat: add document vault persistence adapter`

### Task 4: สร้าง Property resolver และ Query

**Files:** `crates/mylist-core/src/query.rs`, `property.rs`, `search.rs`, query contract tests

**Produces:** Query ที่ทำ search/filter/formula/computed property/sort/group/limit/aggregate และคืน Projection โดยไม่มี GPUI

- [ ] เขียน failing tests สำหรับ search/filter semantics, computed property, ordering, grouping และ aggregate
- [ ] ทำ resolver ให้ stored/file/link/computed properties ใช้ access semantics เดียว
- [ ] ใช้ `bl1z` หรือ `base_rs::formula` ผ่าน seam เดียวหลัง parity fixtures ผ่าน; ห้ามคัดลอก evaluator
- [ ] ทำ search เป็น Query capability ไม่ใช่ evaluator/data semantics อีกชุด
- [ ] Commit: `feat: add shared query and property resolution`

### Task 5: สร้าง ViewDefinition และ Projection

**Files:** `crates/mylist-core/src/view.rs`, `projection.rs`, `view_definition.rs`, contract tests

**Produces:** YAML ViewDefinition และ projection ที่รองรับ table/list/card/kanban/dashboard composition

- [ ] เขียน failing tests สำหรับ YAML source/query/columns/sort/group/widgets และการเปลี่ยน view โดยไม่แก้ Document
- [ ] parse/normalize ViewDefinition ให้ไม่เก็บ document state
- [ ] ให้ทุก view รับ Projection จาก Query เดียวกัน
- [ ] ให้ dashboard เป็น composition ของ view/widget definitions ไม่สร้าง data/evaluator model ใหม่
- [ ] ตรวจ extension point สำหรับ property type และ view type โดยไม่เพิ่ม storage coupling
- [ ] Commit: `feat: define yaml views and shared projections`

### Task 6: ย้าย GPUI + A2UI software ไป `apps/mylist`

**Files:** `apps/mylist/src/main.rs`, `app.rs`, `input.rs`, `icons.rs`, `theme.rs`, `i18n.rs`, `autocomplete.rs`, smoke tests

**Produces:** app renderer (GPUI Kit 0.12 + `a2ui-gpui`) ที่รับ core Projection/A2UI surface และเป็น owner ของ lifecycle/input/theme/assets/i18n/layout

- [ ] เขียน failing smoke test สำหรับ app/core wiring และทำงานจาก working directory อื่น
- [ ] เพิ่ม `gpui-kit 0.12` + `a2ui-gpui` เฉพาะ `apps/mylist`; วาง `a2ui-base` ใน core และยืนยันด้วย `cargo tree -e normal` ว่าไม่มี GUI dependency
- [ ] ยืนยันว่า `a2ui-gpui` build ได้กับ workspace นี้ (มันมี Cargo.lock แยกเพราะ gpui 0.2.2 pin `cocoa =0.26.0`; bl1z ไม่มี dioxus จึงควรเข้ากันได้ — ต้องพิสูจน์ด้วย spike)
- [ ] ย้าย UI จาก ZIP โดยไม่ย้าย model/query/persistence เข้า app
- [ ] ให้ renderer ไม่อ่าน vault และไม่ประเมินสูตรเอง
- [ ] ผูก Browse/My List/View/Vault กับ public core contract
- [ ] Commit: `feat: render mylist projections in desktop app`

### Task 6b: UX layer บน GPUI + A2UI — i18n → theme → shortcut → autocomplete

**Ownership:** ทุกอย่างใน `app/`; เฉพาะ i18n catalog + completion logic อยู่ใน core (ไม่มี GPUI)

**Files:** `apps/mylist/src/i18n.rs`, `theme.rs`, `shortcuts.rs`, `autocomplete.rs`; `crates/mylist-core/src/i18n.rs` (string catalog, ไม่มี GPUI); completion symbol source ใน `bl1z`/`base_bridge`

- [x] **i18n (ก่อนสุด):** แยก string ของ app chrome เป็น resource + `t(key)`; YAML catalogs (`locales/en.yaml`, `locales/th.yaml`) ใน `mylist-core/src/i18n.rs`; A2UI text จาก agent เป็น data ไม่แปล
- [ ] **theme:** `theme.rs` เป็นเจ้าของ spacing/radius; สีมาจากธีม JSON (`themes/`) ผ่าน `Theme` — ไม่มี palette hardcode
- [x] **theme picker + settings:** `settings.json` (theme/mode/locale/editor/keymap/workspace) + panel เลือกธีม 21 ชุด
- [x] **icon:** `icons.rs` map `AppIcon` (semantic) → Fluent SVG ที่ฝังใน `assets/fluent`; view ไม่อ้าง path ดิบ
- [x] **shortcut:** GPUI key bindings/actions ใน `keymap.rs` (`tab`, `enter`, `up/down`, `f9`, `ctrl-f2`, `f2`); ค่าเริ่มต้น + override จาก settings
- [x] **autocomplete core engine:** `mylist-core::complete` — prefix → candidates จาก symbol table, char-index safe (Thai/multibyte), ไม่ผูก UI; เขียนเอง (ไม่ copy espanso GPL-3.0)
- [x] **autocomplete UI:** popup ใน app; symbol จาก `bl1z::FunctionRegistry` + `Context`, keyword/operator, คำจาก buffer; ↑↓/Tab/Enter
- [x] **apply_completion:** seam กลางสำหรับแทน prefix (ทดสอบ tab-tab/ไทย) — `complete::apply_completion`
- [ ] เขียน failing test ต่อฟีเจอร์ก่อน implement (TDD); รัน `cargo test --workspace`
- [ ] Commit: `feat: add i18n, theme, shortcut, autocomplete to mylist app`

### Task 6c: Search capability

- [x] `mylist-core::search` — literal + fuzzy (`nucleo-matcher`) + `VectorIndex`/`hashing_embed`; contract tests
- [x] Search overlay ใน app (อ่าน `workspace.root` จาก settings)
- [ ] ผูก vector index เข้ากับ UI (ตอนนี้ core พร้อม)

### Task 6d: Line markers

- [x] `mylist-core::markers` — Bookmark/Breakpoint, next/prev wrap, `MarkerStore` JSON
- [x] persist ต่อไฟล์ใน `~/.config/mylist/markers.json`
- [ ] gutter ผ่าน `LineDecoration`/`GutterMarker` ของ GPUI Kit (รอ desktop build ผ่าน)
- [ ] dev env: `scripts/setup-gpui-env.sh` + `docker/dev.Dockerfile` (fontconfig/xkbcommon)

### Task 7: Verification และ clean monorepo review

- [ ] รัน `cargo fmt --all -- --check`
- [ ] รัน `cargo test --workspace`
- [ ] รัน `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- [ ] ตรวจ dependency tree, source duplication, target/tmp/env และ asset ownership
- [ ] ตรวจ `libxkbcommon-dev` และ `libxkbcommon-x11-dev` ใน build docs
- [ ] สรุป `CHANGES MADE`, `THINGS I DIDN'T TOUCH`, `POTENTIAL CONCERNS`
- [ ] Commit: `chore: verify mylist workspace contracts`

## Self-review

- [x] app/core ownership ไม่เอา UI ไปไว้ใน crate
- [x] Document/Property/Query/ViewDefinition/Projection ถูกกำหนดก่อน implementation
- [x] Dashboard ถูกวางเป็น view composition
- [x] filename และ Frontmatter มี semantics ชัดเจน
- [x] formula owner เดียวคือ `bl1z`
- [x] search เป็น Query capability
- [x] plan แยก persistence migration จาก domain semantic migration
- [x] มี review focus และ test owner ต่อ phase
