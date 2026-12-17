# bl1z-base

`bl1z-base` เป็นชั้นค่าและฟังก์ชันโดเมนสำหรับข้อมูลแบบ Base/Dataview ใน Rust ใช้ร่วมกับ `bl1z` โดยไม่ทำ parser หรือ evaluator ซ้ำ

## ดูแลเรื่อง
- ชนิดค่า Base/Dataview: `Value`, `File`, `Link`, `Duration`
- facade `bl1z_base::formula` ที่ re-export จาก `bl1z`
- ไม่ดูแล: parser และ evaluator ของสูตร (เป็นของ `bl1z`)

## สิ่งที่มีให้

- ค่าโดเมน `Value`, `File`, `Link` และ `Result`
- โมดูลสำหรับ collection, datetime, number, text, global และ vault
- facade `bl1z_base::formula` ที่ re-export `tokenize`, `parse`, `evaluate`, `Context`, `FunctionRegistry`, `Value` และ API ที่เกี่ยวข้องจาก `bl1z`

ตัวอย่างการใช้ facade:

```rust
use bl1z_base::formula::{evaluate, parse, tokenize, Context, FunctionRegistry};
use bl1z::builtins;

let tokens = tokenize("1 + 2").unwrap();
let ast = parse(&tokens).unwrap();
let mut functions = FunctionRegistry::new();
builtins::register_all(&mut functions);
let value = evaluate(&ast, &Context::new(), &functions).unwrap();
assert_eq!(format!("{value:?}"), "Number(3)");
```

## ตรวจสอบ

```bash
cargo test -p bl1z-base
cargo test -p bl1z-base --doc
```

สูตรและ built-in registry มีเจ้าของอยู่ที่ `crates/bl1z`; หากเพิ่มความสามารถด้านการประเมินสูตรให้แก้ที่ crate นั้น
