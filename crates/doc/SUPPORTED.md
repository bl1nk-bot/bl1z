# รูปแบบที่รองรับ (contract ของ crate `doc`)

crate นี้มีไว้ทำสิ่งเดียว: **markdown ของ vault → IR → markdown เดิม** ให้หน้า preview
ของแอปเอาไปวาด เอกสารนี้คือสัญญา — อะไรอยู่ในสัญญา อะไรไม่อยู่ และอะไรพังแล้วต้อง error

ถ้าแถวไหนไม่มี "เทสต์" กำกับ = ยังไม่มีการยืนยัน ห้ามถือว่ารองรับ

## 1) ขอบเขต

| มี | ไม่มี (ตัดออกแล้ว) |
|---|---|
| `ir` — Universal Document IR (blocks/inline/table/style/metadata/frontmatter) | DOCX (docx-rs pin `zip` 8.6.0 ที่มีช่องโหว่ critical — คืนเมื่ออัปเป็น zip 9) |
| `converter::notion_markdown` — NFM/GFM-ish ⇄ IR | — (ใช้ปกติ) |
| `converter::pdf` + `converter::export` (feature `pdf`) — PDF → IR/markdown, markdown → PDF พื้นฐาน (heading/bullet/paragraph, ASCII) | DOCX ยังถูกตัดเพราะ docx-rs pin zip 8.6.0 ที่มีช่องโหว่; export ไม่รองรับ Thai/tabel/rูป |
| traits `FromPlatform`/`ToPlatform` + `ConverterError` | `ConverterRegistry` / `Reader`/`Writer` (ไม่มีผู้เรียก — ตัดออก) |
| `DocumentMetadata::raw_frontmatter` — เก็บบล็อก YAML ดิบ | Obsidian Base, Lark Sheet, GitHub adapter, FilterPipeline (ThaiSanitization) |

ที่ตัดเพราะ **ไม่มีใครเรียกใช้** ตามกฎ repo (#122: ไม่มีโค้ดสูญเปล่า) — ไม่ใช่เพราะทำไม่ได้
ของที่ตัดยังอยู่ในประวัติ git และคืนได้เมื่อมีผู้ใช้จริง

## 1a) PDF contract limits

- PDF→IR: lopdf text extraction + heuristic `#` heading; no layout/table/image
  semantics, title is synthesized. PDF→markdown: pdf-inspector page markdown.
- export: ASCII only, heading/bullet/paragraph, pagination; no tables/images/Thai.
- plain `N 0 R` chain/cycle only; generation/whitespace/compressed bypasses remain open; not a full security boundary.

## 2) Block ที่รองรับ

| Block | parse | render | เทสต์ |
|---|---|---|---|
| Heading (`#`..`######`) | ✅ | ✅ | `heading_and_paragraph_become_lines`, `frontmatter_survives` |
| Paragraph | ✅ | ✅ | `heading_and_paragraph_become_lines` |
| Code block (``` lang) | ✅ | ✅ | `code_block_keeps_language_and_text` |
| Quote (`> `) | ✅ | ✅ | fidelity `inline_formatting_survives` (ขาเดียว) |
| Bullet list (`- `) | ✅ | ✅ | `nested_children_of_list_items_are_kept` |
| Ordered list (`1. `, เริ่มเลขเท่าไรก็ได้) | ✅ | ✅ | `ordered_list_numbering_round_trips` |
| Task list (`- [ ]` / `- [x]`) | ✅ | ✅ | `task_list_keeps_checked_state`, fidelity `task_list_survives` |
| ตาราง GFM (`\| a \| b \|` + `\| --- \|`) | ✅ | ✅ | `gfm_table_keeps_header_and_rows`, fidelity `table_survives` |
| ตาราง XML (`<table><tr><td>`) | ✅ | ✅ | (มีในโค้ดเดิม ไม่มีเทสต์ในรอบนี้) |
| Callout (`<callout icon color>`) | ✅ | ✅ | `callout_keeps_icon_and_inner_lines`, fidelity `callout_survives` |
| Toggle (`<details>`) | ✅ | ✅ | (โค้ดเดิม) |
| Columns (`<columns>`) | ✅ | ✅ | (โค้ดเดิม) |
| Page break | ✅ | ✅ | fidelity ทาง `Line::Rule` |
| Mention / Equation (`$`..`$`) | ✅ | ✅ | (โค้ดเดิม) |

**ไม่รองรับ (มองเป็นข้อความธรรมดา ไม่ error):** `<tabs>`, `<synced_block>`

## 3) Inline ที่รองรับ

`**หนา**`, `*เอียง*`, `` `โค้ด` ``, `~~ขีดฆ่า~~`, `<span underline>`, `<span color>`,
ลิงก์ `[ข้อความ](url)` — เทสต์: `inline_styles_survive`, fidelity `inline_formatting_survives`

**Wikilink / embed:** ไฟล์ต้อง **คงรูปเดิมทุก byte** (ไม่ถูก escape/แปลง) — เทสต์: fidelity
`wikilink_survives`, `embed_survives`
บนหน้าจอ: `[[โน้ต|ชื่อ]]` แสดงเป็น "ชื่อ" และ **กดเปิดโน้ตได้** (`Span::wiki_target`) —
เทสต์: `wikilink_is_clickable_not_shown_as_brackets`, `wikilink_becomes_clickable_target_with_alias_label`

## 4) Frontmatter / property — สัญญาชัด ๆ

**crate นี้ไม่ตีความ frontmatter** — มันเก็บบล็อก `---...---` ทั้งบล็อกไว้ใน
`DocumentMetadata::raw_frontmatter` แล้วเขียนกลับทั้งบล็อก → comment, ลำดับ key,
`&anchor`, block scalar คงเดิมทุก byte (เทสต์: fidelity `frontmatter_survives`)

การอ่าน/เขียน property ของ vault เป็นหน้าที่ `mylist_core::DocumentStore` (คนละชั้น):
| ชั้น | เก็บอะไร | ใครใช้ |
|---|---|---|
| `DocumentMetadata::raw_frontmatter` (crate นี้) | ข้อความ YAML ดิบ | render กลับให้เป๊ะ |
| `DocumentStore.frontmatter` (`BTreeMap<String, serde_yaml::Value>`) | ค่าที่ parse แล้ว | search / ตาราง / save |

กติกาของ `DocumentStore` (ผู้ใช้จริง):
- เขียนกลับ **ทั้งบล็อกเดิม** เมื่อค่าที่อ่านได้ยังเท่ากับค่าที่จะเขียน → comment/ลำดับ key ไม่หาย
- เปลี่ยนค่าเมื่อไรจึงประกอบ YAML ใหม่ (พฤติกรรมเดิมของ serde_yaml)
- ไฟล์ frontmatter เสีย = `Corrupt { path, reason }` ไม่ใช่ค่าดีฟอลต์เงียบ ๆ

**ตัดออกแล้ว**: โมดูล typed property แบบ Notion schema (`ir/frontmatter.rs` — `PropertyType`,
`PropertyValue`, `parse_frontmatter_to_properties`) เพราะ **ไม่มีใครเรียกใช้** ในผลิตภัณฑ์
(vault ใช้ YAML ธรรมดา ไม่มี `type:` tag) — คืนได้เมื่อ #110 importer ต้องแปลง property
จาก Notion

## 5) อะไรจะพังถ้าเปลี่ยน converter

`tests/fidelity.rs` คือรั้ว: markdown → IR → markdown ต้องเท่ากันทุก byte ใน 7 เคส
(frontmatter, wikilink, embed, callout, ตาราง, task list, inline) — แดงเมื่อไร = ห้าม merge