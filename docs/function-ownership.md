# Function ownership

Workspace นี้ใช้ `bl1z` เป็น implementation กลางของ formula runtime และใช้ `base-rs` เป็น typed Base/Dataview value layer

## Ownership boundaries

- `crates/bl1z`: lexer, parser, AST, evaluator, formula `Value`, `Context`, `FunctionRegistry`, built-ins, optimizer, cache, diagnostics และ plugin system
- `crates/base-rs`: typed Base/Dataview values เช่น date/duration, link, file, image, icon, HTML และ dynamic methods ที่เป็นสัญญาเดิมของ Base API
- `crates/base-rs/src/lib.rs`: `base_rs::formula` facade ที่ re-export API จาก `bl1z`; ห้ามสร้าง parser/evaluator/built-ins ชุดที่สองใน facade
- `crates/base-view`: filesystem-backed view and editor adapter; ไม่เป็นเจ้าของ formula evaluation
- `crates/markdown-editor`: in-memory egui editing state; ไม่อ่าน/เขียนไฟล์และไม่เป็นเจ้าของ formula evaluation

## Integration rule

โค้ดใหม่ที่ต้อง parse หรือ evaluate formula ให้ใช้ `bl1z` โดยตรง หรือใช้ `base_rs::formula` เมื่อ consumer ต้องการ facade ของ `base-rs` ห้ามคัดลอก built-in, parser, evaluator, registry หรือ cache ไปไว้ใน crate อื่น
