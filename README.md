# bl1z

> เอนจินสูตรแบบ Notion-like ที่เขียนด้วย Rust ล้วน — แยกส่วน (parse) และประมวลผล (evaluate) สูตรคณิตศาสตร์และตรรกะ ฝังเข้าโปรเจกต์ได้ และขยายฟังก์ชันเองได้ผ่านระบบ registry

[![CI](https://github.com/bl1nk-bot/bl1z/actions/workflows/ci.yml/badge.svg)](https://github.com/bl1nk-bot/bl1z/actions/workflows/ci.yml)
[![CI Failure Handler](https://github.com/bl1nk-bot/bl1z/actions/workflows/ci-fail.yml/badge.svg)](https://github.com/bl1nk-bot/bl1z/actions/workflows/ci-fail.yml)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.95%2B-orange.svg)](https://www.rust-lang.org)
[![Version](https://img.shields.io/badge/version-0.2.16-green.svg)](https://crates.io/crates/bl1z)
[![Documentation](https://docs.rs/bl1z/badge.svg)](https://docs.rs/bl1z)

**ลิงก์ด่วน:** [ภาพรวม](#-ภาพรวม) · [โครงสร้าง repo](#-โครงสร้าง-repo) · [ติดตั้ง](#-ติดตั้ง) · [เริ่มใช้งาน](#-เริ่มใช้งาน) · [ไวยากรณ์](#-ไวยากรณ์) · [สถานะ](#-สถานะการพัฒนา)

---

## 📖 ภาพรวม

bl1z รับสูตรเป็นข้อความ เช่น `if(score > 50, name, "ไม่มีใคร")` แล้วแปลงเป็น AST และประเมินค่าออกมาเป็น `Value`

- **Lexer & Parser** — แปลงข้อความเป็น AST พร้อมตำแหน่ง (span) ทุกโหนด เพื่อรายงานข้อผิดพลาดระบุบรรทัด/คอลัมน์ได้
- **Evaluator** — ประเมินค่าโดยมี `Context` เก็บตัวแปรจากภายนอก
- **ชนิดข้อมูล** — `Number`, `String`, `Bool`, `Null`, `Array`, `Map` และชนิดขั้นสูง `DateTime`, `Duration`, `Set`, `Range`
- **ระบบฟังก์ชันขยายได้** — มี built-in ให้ใช้ทันที และเพิ่มฟังก์ชันของตัวเองผ่าน `FunctionRegistry`
- **ฟีเจอร์ V2** — access chaining, lambda, higher-order functions, user-defined functions, JSON serialization และ LRU formula cache

> [!NOTE]
> repo นี้คือ **Cargo workspace** ไม่ใช่ไลบรารีเดี่ยว — เอนจินสูตรอยู่ใน `crates/bl1z` ส่วน crate อื่นต่อยอดอยู่ด้านบน ดู [โครงสร้าง repo](#-โครงสร้าง-repo)

---

## 🧱 โครงสร้าง repo

| Crate / โฟลเดอร์ | หน้าที่ |
| --- | --- |
| [`crates/bl1z`](crates/bl1z) | เอนจินสูตร (lexer, parser, evaluator, built-ins) และ CLI — **หัวใจของ repo** |
| [`crates/base-rs`](crates/base-rs) | typed Base/Dataview values เปิดใช้เอนจินผ่าน `base_rs::formula` |
| [`crates/base-view`](crates/base-view) | views ที่อ่านจาก filesystem |
| [`crates/markdown-editor`](crates/markdown-editor) | editor ในหน่วยความจำ สร้างด้วย egui |
| `apps/mylist` | แอปใน workspace |

```text
bl1z/
├── crates/        # bl1z, base-rs, base-view, markdown-editor
├── apps/mylist/
├── docs/          # เอกสารประกอบ
├── schemas/
├── scripts/       # เช่น install.sh
├── SPEC.md        # ข้อมูลจำเพาะทางเทคนิค
├── PLAN.md        # แผนงานแต่ละเฟส
└── justfile       # คำสั่งตรวจคุณภาพ (just verify)
```

การแยกหน้าที่: **การ parse/evaluate สูตรเป็นของ `bl1z` เท่านั้น** — `base-rs` เปิดเอนจินออกมาโดยไม่คัดลอก parser, evaluator, built-in registry หรือ formula cache มาซ้ำ ดูขอบเขตและเงื่อนไขการตรวจสอบที่ [`docs/function-ownership.md`](docs/function-ownership.md) และ [`docs/bl1z-integration.md`](docs/bl1z-integration.md)

---

## 🚀 ติดตั้ง

**ใช้เป็นไลบรารี** — เพิ่มใน `Cargo.toml`

```toml
[dependencies]
bl1z = "0.2.16"
```

หรือชี้ไปที่ source ในเครื่อง

```toml
[dependencies]
bl1z = { path = "./path/to/bl1z/crates/bl1z" }
```

**ใช้เป็น CLI**

```bash
# Termux: ลงที่ $PREFIX/bin / ระบบอื่น: ลงที่ ~/.cargo/bin
./scripts/install.sh

# หรือติดตั้งเอง
cargo install --path crates/bl1z --root "$HOME/.cargo" --force
```

ต้องใช้ Rust 1.95 ขึ้นไป (ล็อกไว้ใน `rust-toolchain.toml`)

---

## ⚡ เริ่มใช้งาน

### สูตรพื้นฐาน

```rust
use bl1z::{tokenize, parse, evaluate, Context, FunctionRegistry};
use bl1z::builtins;

// สร้าง registry พร้อมฟังก์ชัน built-in
let mut registry = FunctionRegistry::new();
builtins::register_all(&mut registry);

// tokenize -> parse -> evaluate
let tokens = tokenize("1 + 2 * 3").unwrap();
let ast = parse(&tokens).unwrap();
let ctx = Context::new();
let result = evaluate(&ast, &ctx, &registry).unwrap();

println!("ผลลัพธ์: {:?}", result); // Number(7.0)
```

### ตัวแปรผ่าน Context

```rust
use bl1z::{tokenize, parse, evaluate, Context, FunctionRegistry, Value};
use bl1z::builtins;

let mut registry = FunctionRegistry::new();
builtins::register_all(&mut registry);

let mut ctx = Context::new();
ctx.set_variable("score", Value::Number(85.0));
ctx.set_variable("name", Value::String("สมชาย".to_string()));

let tokens = tokenize("if(score > 50, name, \"ไม่มีใคร\")").unwrap();
let ast = parse(&tokens).unwrap();
let result = evaluate(&ast, &ctx, &registry).unwrap();

assert_eq!(result, Value::String("สมชาย".to_string()));
```

---

## 📋 ไวยากรณ์

### ตัวดำเนินการ

| หมวดหมู่ | ตัวดำเนินการ | คำอธิบาย |
| --- | --- | --- |
| คณิตศาสตร์ | `+` `-` `*` `/` | บวก ลบ คูณ หาร |
| เปรียบเทียบ | `<` `>` `<=` `>=` | เปรียบเทียบค่า |
| เท่ากัน | `==` `!=` | ตรวจสอบความเท่ากัน |
| ตรรกะ | `&&` `\|\|` `!` | AND, OR, NOT |
| ยูนารี | `-` `!` | ลบเลข, นิเสธ |

### ชนิดข้อมูลและรูปแบบการเขียน

| ชนิด | ตัวอย่าง |
| --- | --- |
| Number | `1`, `3.14`, `-5` |
| String | `"hello"`, `"สวัสดี"` |
| Bool | `true`, `false` |
| Null | `null` |
| Array | `[1, 2, 3]`, `[[1, 2], [3, 4]]` |
| Map | `{name: "John", age: 30}` |

### ไวยากรณ์ V2

| ฟีเจอร์ | รูปแบบ |
| --- | --- |
| Access chaining | `obj.prop`, `arr[0]`, `users[0].name` |
| Lambda | `(x) => ...` |
| User-defined function | `fn name(params) = expr` |
| Higher-order functions | `map`, `filter`, `reduce`, `sort` ฯลฯ |

### ฟังก์ชัน built-in (ชุดพื้นฐาน)

<details>
<summary><b>ข้อความ (String)</b></summary>

| ฟังก์ชัน | คำอธิบาย | ตัวอย่าง |
| --- | --- | --- |
| `len(str)` | ความยาวข้อความ | `len("hello")` → `5` |
| `upper(str)` | ตัวพิมพ์ใหญ่ | `upper("abc")` → `"ABC"` |
| `lower(str)` | ตัวพิมพ์เล็ก | `lower("ABC")` → `"abc"` |
| `contains(str, substr)` | มีข้อความย่อยหรือไม่ | `contains("hello", "ell")` → `true` |
| `starts_with(str, prefix)` | ขึ้นต้นด้วย | `starts_with("hello", "he")` → `true` |
| `ends_with(str, suffix)` | ลงท้ายด้วย | `ends_with("hello", "lo")` → `true` |

</details>

<details>
<summary><b>คณิตศาสตร์ / ตรรกะ</b></summary>

| ฟังก์ชัน | คำอธิบาย | ตัวอย่าง |
| --- | --- | --- |
| `abs(num)` | ค่าสัมบูรณ์ | `abs(-5)` → `5` |
| `min(a, b)` / `min(arr)` | ค่าน้อยที่สุด | `min(3, 1)` → `1` |
| `max(a, b)` / `max(arr)` | ค่ามากที่สุด | `max([1, 2, 3])` → `3` |
| `if(cond, a, b)` | เงื่อนไข | `if(true, 1, 0)` → `1` |

</details>

<details>
<summary><b>คอลเลกชัน (Collection)</b></summary>

| ฟังก์ชัน | คำอธิบาย | ตัวอย่าง |
| --- | --- | --- |
| `sum(arr)` | ผลรวม | `sum([1, 2, 3])` → `6` |
| `avg(arr)` | ค่าเฉลี่ย | `avg([1, 2, 3])` → `2` |
| `count(arr)` | จำนวนสมาชิก | `count([1, 2, 3])` → `3` |
| `join(arr, sep)` | ต่อข้อความ | `join(["a","b"], ",")` → `"a,b"` |

</details>

<details>
<summary><b>วันที่ (Date)</b></summary>

| ฟังก์ชัน | คำอธิบาย | ตัวอย่าง |
| --- | --- | --- |
| `now()` | วันเวลาปัจจุบัน (ISO 8601) | `now()` → `"2023-12-01T12:00:00Z"` |
| `date_add(date, days)` | เพิ่มวัน | `date_add("2023-01-01", 5)` → `"2023-01-06T00:00:00Z"` |
| `date_diff(d1, d2)` | จำนวนวันระหว่างวันที่ | `date_diff("2023-01-05", "2023-01-01")` → `4` |
| `year(date)` / `month(date)` / `day(date)` | ดึงส่วนของวันที่ | `year("2023-05-15")` → `2023` |

</details>

> [!TIP]
> ตารางนี้คือชุดพื้นฐาน รายการเต็ม (รวมฟังก์ชันคณิตศาสตร์/ข้อความที่ขยายใน V2) ดูที่ [`SPEC.md`](SPEC.md) และ [docs.rs/bl1z](https://docs.rs/bl1z)

---

## 🏗️ สถาปัตยกรรม

```mermaid
flowchart TD
    A["สูตร: 1 + 2 * if(x > 0, 3, 4)"] --> B["Lexer → Token stream + Span"]
    B --> C["Parser → AST"]
    C --> D["Evaluator + Context + FunctionRegistry"]
    D --> E["Value<br/>Number · String · Bool · Null · Array · Map"]
```

---

## 📊 สถานะการพัฒนา

- [x] **V1** — Lexer, Parser, AST พร้อม span, Evaluator, operators, function registry, context, error reporting, doc-tests
- [x] **V2** — access chaining, lambda, higher-order functions, user-defined functions, ชนิด `DateTime` / `Duration` / `Set` / `Range`, JSON serialization, LRU formula cache, Plugin SDK foundation, ฟังก์ชันคณิตศาสตร์/ข้อความเพิ่มเติม
- [ ] **Phase 14+** — optimization (constant folding, vectorization), refactor ชนิดวันที่แบบ native ให้ทุก built-in, error recovery และ security limits
- [ ] **V3** — WASM-based plugin sandbox

> [!IMPORTANT]
> WASM **ยังไม่พร้อมใช้งาน** — เป็นแผนใน V3 เท่านั้น ปัจจุบันเอนจินรันเป็น Rust native

---

## 🧪 พัฒนาและทดสอบ

```bash
just verify                 # quality gate ของทั้ง 4 crates

cargo test -p bl1z          # ทดสอบเฉพาะ package
cargo test -p base-rs
cargo test -p base-view
cargo test -p markdown-editor

cargo test -p bl1z --doc    # doc-tests
```

---

## 📄 เอกสารเพิ่มเติม

| ไฟล์ | เนื้อหา |
| --- | --- |
| [`SPEC.md`](SPEC.md) | ข้อมูลจำเพาะทางเทคนิคและสถาปัตยกรรมโดยละเอียด |
| [`PLAN.md`](PLAN.md) | แผนงานการพัฒนาแต่ละเฟส |
| [`docs/PRD.md`](docs/PRD.md) | เอกสารความต้องการผลิตภัณฑ์ |
| [`docs/function-ownership.md`](docs/function-ownership.md) | ขอบเขตความเป็นเจ้าของฟังก์ชันระหว่าง crate |
| [`docs/bl1z-integration.md`](docs/bl1z-integration.md) | การเชื่อม bl1z เข้ากับ `base-rs` และเงื่อนไขการตรวจสอบ |
| [`docs/overview-extension-poe.md`](docs/overview-extension-poe.md) | ภาพรวมการขยายสำหรับ POE SDK |
| [`docs/idea-extension-gemini.md`](docs/idea-extension-gemini.md) | ไอเดียการขยายระบบ |
| [`CHANGELOG.md`](CHANGELOG.md) | ประวัติการเปลี่ยนแปลง |
| [`STYLE.md`](STYLE.md) | มาตรฐานโค้ด |

ไฟล์สำหรับ AI agent ที่ทำงานใน repo นี้: [`AGENTS.md`](AGENTS.md), [`CLAUDE.md`](CLAUDE.md), [`GEMINI.md`](GEMINI.md)

---

## 🤝 การมีส่วนร่วม

อ่าน [`CONTRIBUTING.md`](CONTRIBUTING.md) ก่อนเปิด PR — สรุปคือ เปิด Issue สำหรับบั๊กหรือฟีเจอร์, เขียนทดสอบครอบคลุมการเปลี่ยนแปลง และอัปเดตเอกสารเมื่อ API เปลี่ยน ช่องโหว่ด้านความปลอดภัยให้แจ้งตาม [`SECURITY.md`](SECURITY.md)

## 📝 ใบอนุญาต

[Apache-2.0](LICENSE)

แรงบันดาลใจจากระบบสูตรของ Notion · พัฒนาสำหรับ POE SDK ecosystem
