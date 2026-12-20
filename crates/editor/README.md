# editor

Document model ของ mylist — Universal Document IR + offline converters
(Notion-Flavored Markdown, GitHub Markdown, Obsidian Base, Lark Sheets และ
DOCX/PDF เบื้องหลัง feature flag)

แยกมาจาก [`kept-doc`](https://github.com/billlzzz18/bl1nk-kept/tree/main/crate/kept-doc)
เฉพาะส่วนที่แปลงเอกสารแบบ **offline** ล้วน ๆ: `kept-doc` ตัวเต็มมี Notion API SDK
(`client`, `api`, `sync`, `models`) ที่ลาก `tokio`/`reqwest`/`async-trait` เข้ามา
crate นี้จึงไม่มี network stack อยู่ใน dependency tree เลย

## What is included

| Module | Purpose |
|--------|---------|
| `ir` | `UniversalDocument`, `UniversalBlock`, inline runs, tables, styles, metadata, YAML front-matter |
| `converter::notion_markdown` | Notion-Flavored-Markdown ⇄ IR (hand-written parser, no pulldown-cmark) |
| `converter::github_markdown` | GFM ⇄ IR (inbound reuses the NFM parser) |
| `converter::obsidian_base` | Obsidian Base ⇄ IR |
| `converter::lark_sheets` | Lark Sheet CSV ⇄ IR |
| `converter::filter` | `FilterPipeline`, `MarkdownAlertFilter`, `ThaiSanitizationFilter` |
| `converter::docx` *(feature `docx`)* | DOCX ⇄ IR via `docx-rs` |
| `converter::pdf` *(feature `pdf`)* | PDF → IR via `lopdf` |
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
editor = { path = "../../crates/editor" }
```

```rust
use editor::{FromPlatform, ToPlatform};
use editor::converter::github_markdown::GithubMarkdownConverter;

let doc = GithubMarkdownConverter::from_platform("# Title\n\nhello".to_string()).unwrap();
let md = GithubMarkdownConverter::from_universal(&doc).unwrap();
```

หมายเหตุ: `apps/mylist` มี `mod editor` อยู่แล้ว ถ้าจะใช้ crate นี้ในนั้นให้เขียน
`use ::editor::…` (นำหน้าด้วย `::`) หรือย้าย `apps/mylist/src/editor.rs` ไปเป็น
`src/view/editor.rs` เพื่อไม่ให้ชื่อชนกัน

## Verification

```bash
cargo test -p editor                        # unit tests
cargo test -p editor --features docx,pdf    # + integration
cargo clippy -p editor --all-targets --features docx,pdf
cargo tree -p editor -e normal              # ต้องไม่มี tokio/reqwest/hyper/async-trait
```
