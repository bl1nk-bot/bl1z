# bl1z

`bl1z` คือเอนจินสำหรับ tokenize, parse และ evaluate สูตรคณิตศาสตร์/ตรรกะใน Rust พร้อม AST, span diagnostics, context, built-in functions, function registry, optimizer, cache และ CLI

## ดูแลเรื่อง
- lexer, parser, evaluator, builtins, plugins และ formula cache
- CLI (`src/main.rs`)
- ไม่ดูแล: ชนิดค่า Base/Dataview (อยู่ใน `bl1z-base`)

## ใช้เป็น library

```toml
[dependencies]
bl1z = "0.2.16"
```

API หลักคือ `tokenize`, `parse`, `evaluate`, `Context`, `FunctionRegistry`, `Value` และ `bl1z::builtins`:

```rust
use bl1z::{evaluate, parse, tokenize, Context, FunctionRegistry, Value};
use bl1z::builtins;

let tokens = tokenize("1 + 2 * 3").unwrap();
let ast = parse(&tokens).unwrap();
let mut registry = FunctionRegistry::new();
builtins::register_all(&mut registry);
let value = evaluate(&ast, &Context::new(), &registry).unwrap();
assert_eq!(value, Value::Number(7.0));
```

feature เริ่มต้นคือ `serialization` ซึ่งเปิด serde/JSON และ binary/CLI ที่ต้องใช้ serialization; ปิดได้ด้วย `default-features = false` หากต้องการ core ที่เล็กลง

## CLI

```bash
cargo run -p bl1z -- --help
cargo run -p bl1z -- eval '1 + 2 * 3'
cargo run -p bl1z -- repl
cargo run -p bl1z -- functions
```

## ตรวจสอบและ benchmark

```bash
cargo check -p bl1z --all-targets
cargo test -p bl1z
cargo test -p bl1z --doc
cargo bench -p bl1z
```

## ขอบเขตความรับผิดชอบ

`bl1z` เป็นเจ้าของ lexer, parser, evaluator, built-ins, diagnostics และ formula cache ส่วน `bl1z-base` เป็น facade/domain layer และ `base-view` เป็น parser/dataset layer ของ Obsidian Bases
