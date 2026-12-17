# bl1z integration

- Source repository: https://github.com/bl1nk-bot/bl1z
- Imported source revision: `f82231d`
- Imported package version: `0.2.16`
- Workspace location: `crates/bl1z`
- Workspace packages: `bl1z`, `bl1z-base`, `base-view`

## ความสามารถที่รวมอยู่

workspace นี้รวม lexer, parser, AST, evaluator, formula value model, context, function registry, built-ins, optimizer, cache, diagnostics, serialization, benchmarks, examples, CLI และ plugin system ของ `bl1z`

## ขอบเขต ownership

`bl1z` เป็นเจ้าของการ parse และ evaluate formula ส่วน `bl1z-base` เป็นเจ้าของ typed Base/Dataview value layer และเปิด `bl1z_base::formula` เป็น facade ที่ re-export engine API ของ `bl1z` ขณะที่ `base-view` เป็นเจ้าของ parser ของ Obsidian `.base` และ dataset layer สำหรับ frontmatter/CSV/TSV รวม filter, sort, limit และ property inference

โค้ด formula runtime ต้องเพิ่มใน `bl1z` หรือเรียกผ่าน `bl1z_base::formula`; crate อื่นห้ามสร้าง parser, evaluator, built-in registry หรือ formula cache ชุดที่สอง

## Verification

The imported crate was first checked standalone, then checked as a workspace member. The workspace quality gate is:

```bash
# All four workspace crates
just verify

# bl1z-only commands
cargo test -p bl1z
cargo test -p bl1z --doc
cargo run -p bl1z --example basic
```

This runs formatting, workspace checking, all tests and clippy with warnings denied.
