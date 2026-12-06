# base-rs

`base-rs` เป็นชั้นค่าและฟังก์ชันโดเมนสำหรับข้อมูลแบบ Base/Dataview ใน Rust ใช้ร่วมกับ `bl1z` โดยไม่ทำ parser หรือ evaluator ซ้ำ

## สิ่งที่มีให้

- ค่าโดเมน `Value`, `File`, `Link` และ `Result`
- โมดูลสำหรับ collection, datetime, number, text, global และ vault
- facade `base_rs::formula` ที่ re-export `tokenize`, `parse`, `evaluate`, `Context`, `FunctionRegistry`, `Value` และ API ที่เกี่ยวข้องจาก `bl1z`

ตัวอย่างการใช้ facade:

```rust
use base_rs::formula::{evaluate, parse, tokenize, Context, FunctionRegistry};
use bl1z::builtins;

let tokens = tokenize("1 + 2").unwrap();
let ast = parse(&tokens).unwrap();
let mut functions = FunctionRegistry::new();
builtins::register_all(&mut functions);
let value = evaluate(&ast, &Context::new(), &functions).unwrap();
assert_eq!(format!("{value:?}"), "Number(3.0)");
```

## ตรวจสอบ

```bash
cargo test -p base-rs
cargo test -p base-rs --doc
```

สูตรและ built-in registry มีเจ้าของอยู่ที่ `crates/bl1z`; หากเพิ่มความสามารถด้านการประเมินสูตรให้แก้ที่ crate นั้น
