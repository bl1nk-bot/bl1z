# Function ownership

Workspace นี้มี 4 crates และใช้ `bl1z` เป็น implementation กลางของ formula runtime โดย `bl1z-base` เป็น typed Base/Dataview value layer

## Ownership boundaries

- `crates/bl1z`: lexer, parser, AST, evaluator, formula `Value`, `Context`, `FunctionRegistry`, built-ins, optimizer, cache, diagnostics และ plugin system
- `crates/bl1z-base`: typed Base/Dataview values เช่น date/duration, link, file, image, icon, HTML และ dynamic methods ที่เป็นสัญญาเดิมของ Base API
- `crates/bl1z-base/src/lib.rs`: `bl1z_base::formula` facade ที่ re-export API จาก `bl1z`; ห้ามสร้าง parser/evaluator/built-ins ชุดที่สองใน facade
- `crates/base-view`: UI-free parser ของ Obsidian `.base` และ dataset layer สำหรับ Markdown/frontmatter/CSV/TSV รวม filter, sort, limit และ property inference; ไม่เป็นเจ้าของ renderer หรือ formula evaluator


การตรวจสอบระดับ workspace ใช้ `cargo check --workspace --all-targets`, `cargo test --workspace` และ `cargo clippy --workspace --all-targets --all-features -- -D warnings`; การตรวจสอบ engine โดยตรงใช้ `cargo test -p bl1z`.

## Integration rule

โค้ดใหม่ที่ต้อง parse หรือ evaluate formula ให้ใช้ `bl1z` โดยตรง หรือใช้ `bl1z_base::formula` เมื่อ consumer ต้องการ facade ของ `bl1z-base` ห้ามคัดลอก built-in, parser, evaluator, registry หรือ cache ไปไว้ใน crate อื่น
