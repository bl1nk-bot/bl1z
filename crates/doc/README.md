# editor

Document model ของ mylist — Universal Document IR + offline converters
(Notion-Flavored Markdown, GitHub Markdown, Obsidian Base, Lark Sheets และ
DOCX/PDF เบื้องหลัง feature flag)

แยกมาจาก [`kept-doc`](https://github.com/billlzzz18/bl1nk-kept/tree/main/crate/kept-doc)
เฉพาะส่วนที่แปลงเอกสารแบบ **offline** ล้วน ๆ: `kept-doc` ตัวเต็มมี Notion API SDK
(`client`, `api`, `sync`, `models`) ที่ลาก `tokio`/`reqwest`/`async-trait` เข้ามา
crate นี้จึงไม่มี network stack อยู่ใน dependency tree เลย

สัญญาว่ารองรับอะไร/ไม่รองรับอะไร อยู่ที่ [SUPPORTED.md](SUPPORTED.md)

## What is included

| Module | Purpose |
|--------|---------|
| `ir` | `UniversalDocument`, `UniversalBlock`, inline runs, tables, styles, metadata, YAML front-matter |
| `converter::notion_markdown` | Notion-Flavored-Markdown ⇄ IR (hand-written parser, no pulldown-cmark) |
| `converter` | `Reader`/`Writer`, `FromPlatform`/`ToPlatform`, `ConverterRegistry`, errors |

## What was left out (and why)

- `client.rs`, `api/*`, `sync/*`, `models/*` — Notion API SDK + sync engine;
  they need `tokio`/`reqwest`/`async-trait` and a network.
- `converter/markdown.rs` — its GFM inbound path delegates to
  `api::markdown::parse_markdown` and bridges `models::block::Block`.
- `converter/markdown_frontmatter.rs` — coupled to `api::markdown_frontmatter`.
  (The pure front-matter *types* in `ir/frontmatter.rs` **are** kept; only the
  API-side detection is gone.)
- `converter/notion.rs` — native Notion block ⇄ IR needs `client`/`models`/`sync`.
- `Source` / `Sink` async traits — removed from `converter.rs` because they
  referenced `NotionClient` and `ChangeSet`.

## Usage

```toml
[dependencies]
doc = { path = "..", features = ["pdf"] }
```

```rust
use doc::converter::PdfAdapter;
use doc::converter::export::markdown_to_pdf;

let _pdf = markdown_to_pdf("# Title").expect("pdf");
").expect("pdf");

```

แปลง markdown อื่น ๆ อยู่ที่ `converter::notion_markdown` (ดู [SUPPORTED.md](SUPPORTED.md))

## Verification

```bash
cargo test -p doc                           # unit tests
cargo test -p doc --features pdf    # + integration
cargo clippy -p doc --all-targets --features pdf
cargo tree -p doc -e normal                 # ต้องไม่มี tokio/reqwest/hyper/async-trait
```
