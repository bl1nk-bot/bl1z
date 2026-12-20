# รูปแบบที่รองรับ (contract ของ crate `doc`)

crate นี้มีไว้ทำสิ่งเดียว: **markdown ของ vault → IR → markdown เดิม** ให้หน้า preview
ของแอปเอาไปวาด เอกสารนี้คือสัญญา — อะไรอยู่ในสัญญา อะไรไม่อยู่ และอะไรพังแล้วต้อง error

ถ้าแถวไหนไม่มี "เทสต์" กำกับ = ยังไม่มีการยืนยัน ห้ามถือว่ารองรับ

## 1) ขอบเขต

| มี | ไม่มี (ตัดออกแล้ว) |
|---|---|
| `ir` — Universal Document IR (blocks/inline/table/style/metadata/frontmatter) | DOCX (docx-rs pin `zip` 8.6.0 ที่มีช่องโหว่ critical — คืนเมื่ออัปเป็น zip 9) |
| `converter::notion_markdown` — NFM/GFM-ish ⇄ IR | PDF / importer (รออนุมัติเจ้าของ — งาน inbound import) |
| `DocumentMetadata::raw_frontmatter` — เก็บบล็อก YAML ดิบ | Obsidian Base, Lark Sheet, GitHub adapter, FilterPipeline (ThaiSanitization) |

ที่ตัดเพราะ **ไม่มีใครเรียกใช้** ตามกฎ repo (#122: ไม่มีโค้ดสูญเปล่า) — ไม่ใช่เพราะทำไม่ได้
ของที่ตัดยังอยู่ในประวัติ git และคืนได้เมื่อมีผู้ใช้จริง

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

**Wikilink / embed:** `[[โน้ต]]`, `[[โน้ต|ชื่อ]]`, `![[รูป.png]]` **คงรูปเดิมทุก byte**
(ไม่ถูก escape, ไม่ถูกแปลง) — เทสต์: `wikilink_stays_literal`, fidelity `wikilink_survives`, `embed_survives`

## 4) Frontmatter / property — สัญญาชัด ๆ

สองชั้นแยกกัน:

1. **ชั้นไฟล์ (ชั้นที่ผู้ใช้เห็น)**: บล็อก `---...---` ถูกเก็บดิบใน `DocumentMetadata::raw_frontmatter`
   และเขียนกลับ **ทั้งบล็อกเดิม** → comment, ลำดับ key, การอ้างอิง `&anchor`, block scalar คงเดิมหมด
   เทสต์: fidelity `frontmatter_survives`
2. **ชั้น typed property** (`ir::frontmatter`): ใช้เมื่อต้องอ่านค่าเป็นชนิด (`PropertyType`)

| `type:` | ค่าที่รับ | พฤติกรรมเมื่อผิด |
|---|---|---|
| `title` / `rich_text` | string | error `WrongFieldType` |
| `number` | จำนวนเต็ม **±2^53** หรือทศนิยม | เกินช่วง → **error บอกช่วง** ไม่ปัดเงียบ (`integer_beyond_f64_exact_range_is_an_error_not_a_silent_rounding`) |
| `number: null` | null | ได้ `Number { number: None }` (ไม่กลายเป็น 0) |
| `checkbox` | bool | error |
| `date` | `YYYY-MM-DD` หรือ ISO datetime (+`end`, `time_zone`) | `end` ไม่ใช่ string → error (`non_string_date_end_is_rejected`) |
| `select` / `multi_select` | string / list of string | error |
| `url` / `email` | string | error |
| `custom` | YAML อะไรก็ได้ | เก็บดิบใต้ `value:` |

กติกา: **ไม่มี `#[serde(default)]` ที่กลบข้อมูลเสีย** และไม่มีการแปลงที่ทำให้ค่าผิดโดยไม่บอก

## 5) อะไรจะพังถ้าเปลี่ยน converter

`tests/fidelity.rs` คือรั้ว: markdown → IR → markdown ต้องเท่ากันทุก byte ใน 7 เคส
(frontmatter, wikilink, embed, callout, ตาราง, task list, inline) — แดงเมื่อไร = ห้าม merge
