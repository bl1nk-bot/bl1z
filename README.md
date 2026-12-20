# bl1z

เอนจินสูตรและ workspace สำหรับแอปจัดการเอกสารที่เขียนด้วย Rust โดยแยก parser/evaluator ออกจากชั้นข้อมูล Obsidian Bases และ UI อย่างชัดเจน

## ภาพรวม

`bl1z` รับสูตรเป็นข้อความ แปลงเป็น token และ AST แล้วประเมินผลด้วย `Context` และ `FunctionRegistry` รองรับชนิดข้อมูล เช่น `Number`, `String`, `Bool`, `Null`, `Array` และ `Map` รวมถึง access chaining, lambda, higher-order functions, serialization และ formula cache ตามส่วนที่เปิดใช้ในโค้ดปัจจุบัน

```mermaid
flowchart TD
    accTitle: bl1z Workspace Flow
    accDescr: ลำดับการประมวลผลสูตรและการส่งข้อมูลไปยังชั้นแอป
    input_formula["สูตรข้อความ"] --> lexer["Lexer + Span"]
    lexer --> parser["Parser + AST"]
    parser --> evaluator["Evaluator + Context"]
    evaluator --> value["Value"]
    base_layer["base-rs / base-view"] --> evaluator
    value --> mylist["apps/mylist"]
```

## ติดตั้ง

```bash
./scripts/install.sh          # build + ติดตั้ง CLI `bl1z` (Termux → $PREFIX/bin, อื่น ๆ → ~/.cargo/bin)
./scripts/init.sh             # ตั้ง git commit template สำหรับงานรีโปนี้ (Windows: ./scripts/init.ps1)
```

## โครงสร้าง workspace

| Package | หน้าที่ |
| --- | --- |
| [`crates/bl1z`](crates/bl1z) | เอนจินสูตรและ CLI: lexer, parser, evaluator, built-ins, diagnostics, serialization และ cache |
| [`crates/base-rs`](crates/base-rs) | ค่าและฟังก์ชันโดเมน Base/Dataview พร้อม facade `base_rs::formula` ที่ re-export API จาก `bl1z` |
| [`crates/base-view`](crates/base-view) | parser ของ Obsidian `.base`, loader ของ Markdown frontmatter/CSV/TSV, filter, sort, limit และชนิด property โดยไม่มี UI |
| [`crates/mylist-core`](crates/mylist-core) | domain ที่ใช้ร่วมกันของแอป: document store, completion, search, markers, migration และ i18n |
| [`apps/mylist`](apps/mylist) | แอปเดสก์ท็อป GPUI; build ปกติเป็น smoke binary และ GUI เปิดด้วย feature `desktop` |
| [`crates/a2ui-gpui`](crates/a2ui-gpui) | backend renderer ของ A2UI บน GPUI; เปิดใช้ด้วย feature `backend` |

การ parse/evaluate สูตรเป็น ownership ของ `bl1z` เท่านั้น ส่วน `base-rs` ใช้ API เดียวกันผ่าน `base_rs::formula` ไม่คัดลอก evaluator หรือ built-in registry

## ติดตั้งและใช้งาน

ต้องใช้ Rust ตาม `rust-toolchain.toml` (ปัจจุบันระบุ Rust 1.90 ขึ้นไปสำหรับ package ที่กำหนด `rust-version`); ส่วน GUI (`--features desktop`) ใช้ GPUI 0.3 ซึ่งต้องการ Rust 1.100 ขึ้นไป)

```bash
# ตรวจสอบ workspace แบบไม่เปิด GUI หนัก
cargo check --workspace
cargo test --workspace

# ใช้เอนจินสูตรผ่าน CLI
cargo run -p bl1z -- --help
cargo run -p bl1z -- eval '1 + 2 * 3'
cargo run -p bl1z -- repl

# เปิดแอป GUI (ต้องมี system libraries ของ GPUI)
cargo run -p mylist --features desktop
```

บน Debian/Ubuntu สำหรับ GUI ให้ติดตั้ง `libxkbcommon-dev`, `libxkbcommon-x11-dev`, `libwayland-dev`, `libx11-dev`, `libxcb1-dev`, `libfontconfig1-dev`, `libfreetype-dev`, `pkg-config`, `clang` และ `cmake`

## ตรวจคุณภาพ

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

คำสั่ง CI หลักอยู่ใน [`.buildkite/pipeline.yml`](.buildkite/pipeline.yml): format, clippy แบบ all-features และ test แบบ all-features

## ใบอนุญาต

โค้ดใน repository นี้เผยแพร่ภายใต้ [Apache-2.0 License](LICENSE) เว้นแต่ไฟล์หรือ dependency จะระบุเงื่อนไขอื่นไว้
