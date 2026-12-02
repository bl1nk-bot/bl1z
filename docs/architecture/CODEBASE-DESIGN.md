# Codebase Design: deep modules ของ Mylist

สถานะ: ออกแบบบน branch `feat/mylist-document-store` หลัง workspace layout ผ่าน integration gate

## ผลตรวจปัจจุบัน

`crates/mylist-core` เป็น scaffold ที่ถูกต้องในแง่ตำแหน่ง แต่ยังเป็น **shallow module** เพราะ interface มีเพียง `PACKAGE_NAME` และยังไม่มี behavior ที่ caller ใช้ได้. ห้ามแก้ด้วยการ export struct ทุกตัวจากทุก subsystem เพราะจะเปลี่ยน crate ให้เป็นถุงรวม type ที่ไม่มี locality

`crates/base-view` มี interface ซ้ำสองชุด: filesystem-backed `BaseView` ใน `src/lib.rs` และ editor-backed `BaseView<B>` ใน `src/editor.rs` พร้อม `ViewKind`, row types, Kanban และ Dashboard ซ้ำกัน. การเพิ่ม feature ต่อใน crate นี้จะเพิ่มความซ้ำและทำให้ seam ของ domain กับ rendererปนกัน จึงคงไว้เป็น legacy compatibility adapter และไม่ deepen ต่อ

`crates/bl1z` เป็น deep formula module ที่มี interface หลักอยู่แล้ว (`tokenize`, parse/evaluate และ function registry). `crates/base-rs` เป็น facade/value adapter ของ formula และ Base semantics; ห้ามย้าย formula implementation เข้า `mylist-core`

## หลักการออกแบบ

- `mylist-core` เป็น reusable domain module ที่ไม่มี GPUI, window, renderer หรือ asset ownership
- interface ของแต่ละ module คือ test surface เดียวกับที่ `apps/mylist` ใช้
- Document state อยู่ใน Markdown/Frontmatter; Base YAML เป็น configuration/schema ไม่ใช่ storage rows
- สูตรเรียกผ่าน `bl1z` seam เดียว; ห้ามมี evaluator ที่สอง
- เพิ่ม seam เฉพาะจุดที่มี adapter อย่างน้อยสองแบบหรือมี variation ที่พิสูจน์แล้ว
- ย้าย behavior จาก legacy ด้วยการ replace tests ที่ interface ใหม่ ไม่ใช่วาง implementation ชุดใหม่ซ้อนข้างเดิม

## Target module graph

```text
apps/mylist
  └─ AppController / renderer
       └─ ProjectionEngine
            └─ ViewSchema + QueryEngine
                 └─ PropertyResolver
                      └─ DocumentStore
                           └─ filesystem adapter

QueryEngine ──formula seam──> bl1z
PropertyResolver ──value compatibility──> base-rs (เฉพาะที่ contract ต้องใช้)
base-view ──legacy adapter (ชั่วคราว)──> contracts ที่กำลังถูกแทนที่
```

ลูกศรแสดง dependency direction เท่านั้น. `mylist-core` ไม่เรียกกลับไปหา app และ app ไม่อ่าน filesystem หรือประเมินสูตรเอง

## Module design

### 1. DocumentStore — deep persistence module

**หน้าที่:** อ่าน/เขียน Markdown Document, Frontmatter และ links; enforce relative-path safety, missing/corrupt distinction, atomic write, rename/backlink policy, trash/restore และ legacy migration input

**External interface ที่เสนอ:**

```rust
pub struct DocumentStore { /* private filesystem state */ }

impl DocumentStore {
    pub fn open(root: impl Into<WorkspaceRoot>) -> Result<Self, StoreError>;
    pub fn list(&self, source: &SourceSpec) -> Result<Dataset, StoreError>;
    pub fn read(&self, path: &RelativePath) -> Result<DocumentRead, StoreError>;
    pub fn write(&self, document: &Document) -> Result<WriteReceipt, StoreError>;
    pub fn rename(&self, from: &RelativePath, to: &RelativePath) -> Result<RenameReceipt, StoreError>;
}
```

Callerไม่ต้องรู้ parser, temp-file naming, fsync, symlink checks, YAML frontmatter codec หรือ migration details. `DocumentRead` แยก `Valid`, `Missing`, `Corrupt` และ `UnsafePath` ตาม contract. `list` คืน Dataset ที่มี deterministic path ordering

**Seam/adapter:** phase แรกใช้ local filesystem จริงผ่าน temporary directory ใน tests. ยังไม่สร้าง `StoragePort` กว้าง ๆ เพราะมี adapter ที่จำเป็นเพียงแบบเดียว; test substitute อยู่ภายใน module และไม่ต้องรั่วเข้า interface. ถ้าอนาคตมี remote vault หรือ in-memory production adapter จริง ค่อยแยก adapter ที่ seam นี้

**Deletion test:** ถ้าลบ DocumentStore แล้วให้ app แปล path safety, frontmatter, atomic write และ migration เอง ความซับซ้อนจะกระจายไปทุก caller ดังนั้น module นี้มี depth สูงและควรเป็น owner เดียว

### 2. PropertyResolver — deep pure domain module

**หน้าที่:** resolve stored/file/link/formula/rollup property เป็น `ResolvedProperty`; map legacy `PropValue`; resolve select option id/label/color; define missing/error behavior โดยไม่เขียน Document

**External interface ที่เสนอ:**

```rust
pub struct PropertyResolver { /* declarations + formula seam */ }

impl PropertyResolver {
    pub fn new(schema: PropertySchema, formula: FormulaRuntime) -> Self;
    pub fn resolve(
        &self,
        document: &Document,
        name: &PropertyName,
        context: &ResolveContext,
    ) -> ResolvedProperty;
    pub fn resolve_many(
        &self,
        document: &Document,
        names: &[PropertyName],
        context: &ResolveContext,
    ) -> ResolvedFields;
}
```

`FormulaRuntime` เป็น adapter ของ `bl1z` ที่ถูก inject เพื่อทดสอบ parity และห้ามให้ resolver รู้จัก GPUI. `select` identity ต้องเป็น option id; display metadata เป็น declaration ไม่ใช่ค่าใน Document

**Seam/adapter:** formula runtime มี production adapter คือ `bl1z` และ test adapter สำหรับ deterministic parity fixtures จึงเป็น seam จริง. Base value compatibility ใช้ adapter เฉพาะเมื่อ input เดิมต้องแปลง ไม่ export `base-rs::Value` เป็น domain value หลัก

**Deletion test:** ถ้าลบ resolver แต่ละ query/view จะต้องรู้ source ของ property, option metadata และ formula error เอง ซึ่งทำให้ semantics แตก; module นี้ควรลึกและเป็น owner เดียว

### 3. QueryEngine — deep orchestration module

**หน้าที่:** execute source selection, property resolution, search, filter, computed formula, sort, group, limit, aggregate และ diagnostics เป็นผลลัพธ์ deterministic เดียว

**External interface ที่เสนอ:**

```rust
pub struct QueryEngine { /* resolver + search internals */ }

impl QueryEngine {
    pub fn execute(
        &self,
        dataset: &Dataset,
        query: &Query,
        options: &QueryOptions,
    ) -> Result<QueryResult, QueryError>;
}
```

ค้นหา, filter และ formula เป็น stages ภายใน ไม่ export stage interfaces ให้ view เรียกทีละชิ้น. `QueryResult` เป็น typed result ที่ทุก projection ใช้ร่วมกันและมี diagnostics deterministic

**Seam/adapter:** search index เป็น internal rebuildable cache; formula เป็น `bl1z` adapter ผ่าน PropertyResolver. ยังไม่สร้าง `SearchBackend` เพราะ behavior จาก ZIP ยังมี adapter/implementation เดียวที่ต้องทำ parity ก่อน

**Deletion test:** ถ้าลบ QueryEngine table/list/kanban/dashboard จะต้องทำ pipeline ซ้ำเอง. การมี interface เดียวให้ทุก viewคือ leverage หลักของ architecture

### 4. ViewSchema — deep configuration module

**หน้าที่:** parse YAML, validate Draft 7 model, normalize legacy `dashboard.yaml`, merge base/view query, resolve aliases (`board`→`kanban`, `cards`→`card`) และสร้าง diagnostics พร้อม field paths

**External interface ที่เสนอ:**

```rust
pub struct ViewSchema;

impl ViewSchema {
    pub fn parse(input: &str, mode: ParseMode) -> Result<ViewDefinition, SchemaDiagnostics>;
    pub fn normalize_legacy(input: &str) -> Result<ViewDefinition, SchemaDiagnostics>;
    pub fn serialize(definition: &ViewDefinition) -> Result<String, SchemaDiagnostics>;
}
```

callerไม่ต้องรู้ serde/YAML key aliases หรือ Draft 7 reference resolution. Writer สร้าง canonical snake_case และ canonical kinds เท่านั้น

**Seam/adapter:** canonical YAML และ legacy YAML เป็น input modes สองแบบที่พิสูจน์แล้ว จึงเป็น seam จริงที่ parser/normalizer ซ่อนอยู่หลัง interface เดียว

**Deletion test:** ถ้าลบ ViewSchema app หรือ query engine จะต้องรู้ YAML syntax, legacy aliases และ validation path เอง; จึงควรเป็น deep module ไม่ใช่ helper functions กระจายตาม caller

### 5. ProjectionEngine — deep renderer-neutral module

**หน้าที่:** แปลง `QueryResult` + `ViewDefinition` เป็น typed projection สำหรับ table/list/card/kanban/dashboard โดยรักษา ordering, select columns, empty column และ aggregate policy

**External interface ที่เสนอ:**

```rust
pub struct ProjectionEngine;

impl ProjectionEngine {
    pub fn project(
        &self,
        result: &QueryResult,
        view: &ViewDefinition,
    ) -> Result<Projection, ProjectionError>;
}
```

`Projection` ไม่ประกอบด้วย GPUI/window type. Kanban เป็น board projection; card เป็น card projection; dashboard เป็น composition ของ widget projections ที่ใช้ QueryResult semantics เดียวกัน

**Seam/adapter:** renderer ใน `apps/mylist` เป็น adapter ของ Projection และ tests ใช้ snapshot/struct assertions โดยไม่ต้องสร้าง display server. ยังไม่สร้าง renderer trait ใน core เพราะมี consumer จริงเพียง app เดียว

**Deletion test:** ถ้าลบ ProjectionEngine app จะต้องรู้ group/order/card fallback และ dashboard widget semantics เอง; module นี้จึงรวม policy ไว้หลัง interface เล็ก

### 6. AppController/Renderer — intentionally shallow application module

`apps/mylist` ไม่ต้องเป็น deep domain module. หน้าที่คือ lifecycle, input, command dispatch, GPUI rendering, theme/icon และ mapping event ไป mutation interface. มันควรมี locality ที่ app layer และไม่ควรดึง policy ของ Document/Query เข้าไปเพื่อทำให้ renderer “ฉลาด”

## Legacy module disposition

| Module | การตัดสินใจ | เหตุผล |
|---|---|---|
| `base-view::BaseView` ใน `lib.rs` | freeze และใช้เป็น compatibility adapter ชั่วคราว | มี filesystem + view + mutation + rendering policy ใน interface เดียว |
| `base-view::editor::BaseView` | freeze และห้ามเพิ่ม view kind ใหม่ | มี `ViewKind`, Document และ projections ซ้ำกับอีก implementation |
| `markdown-editor` | คงไว้จน app มี editor consumer จริง | เป็น editor state adapter ไม่ใช่ domain DocumentStore |
| `base-rs::formula` | คงเป็น facade ของ `bl1z` | เป็น seam ที่ได้รับการยอมรับ ไม่สร้าง evaluator ใหม่ |
| ZIP `dashboard.rs` evaluator | ไม่ย้าย | เป็น legacy compatibility reference; semantics ต้องผ่าน `bl1z` |

## Phase implementation order

1. `feat/mylist-document-store`: deepen DocumentStore และเขียน tests ที่ interface ก่อน migration
2. `feat/mylist-property-system`: deepen PropertyResolver และต่อ formula adapter หลัง Document contract ผ่าน
3. `feat/mylist-query-engine`: deepen QueryEngine; replace ไม่ layer search/formula implementation
4. `feat/mylist-view-schema`: deepen parser/normalizer บน Draft 7 schemas
5. `feat/mylist-projection`: deepen renderer-neutral projections; ลบ/ย้าย tests ที่ผูกกับ legacy `base-view` เมื่อ contract ใหม่แทนที่ได้
6. `feat/mylist-app-renderer`: ให้ app เป็น adapter ของ Projection; ค่อย audit การเอา `base-view` ออกจาก workspace

ทุก phase ต้องมี code review ของ phase ก่อนหน้า โดยตรวจ interface, dependency direction, adapter count, test surface, compatibility และ deletion candidates

## Design verdict

จุดที่ควรทำต่อทันทีคือ `DocumentStore` ไม่ใช่การเพิ่ม type ใน `mylist-core` แบบกว้าง ๆ. กำหนด interface เดียวให้ document read/write/list/rename, ซ่อน filesystem/migration/path safety ไว้ข้างใน และวัดความลึกด้วย contract tests. เมื่อ DocumentStore มี behavior จริงแล้ว `mylist-core` จะเริ่มมี depth; ก่อนหน้านั้น scaffold เป็นเพียงตำแหน่ง package ไม่ใช่ module ที่มี leverage
