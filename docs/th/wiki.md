# Wiki: bl1z ทำงานอย่างไร

เขียนจากโค้ดบน branch `claude-cloud/awesome-turing-n4zxtr` สำหรับคนที่จะแก้โค้ด คู่มือผู้ใช้อยู่ที่ [README](README.md)

## ภาพรวม

ไบนารีเดียวชื่อ `bl1z` เป็นได้สามอย่าง

| เรียกอย่างไร | เป็นอะไร |
| --- | --- |
| `bl1z --gui` หรือเปิดจากไอคอน | หน้าต่างแอป (GPUI, feature `desktop`) |
| `bl1z` ในเทอร์มินัล | TUI |
| `bl1z <คำสั่ง>` | CLI |

ข้อมูลของผู้ใช้เป็นไฟล์ในโฟลเดอร์ (vault) ไม่มีฐานข้อมูลและยังไม่มี index ทุกครั้งที่ต้องใช้ข้อมูลทั้ง vault จะอ่านไฟล์ใหม่

## ชั้นของโค้ด

```
apps/bl1z-app          หน้าจอ, CLI, TUI, รับคำสั่งผ่าน socket
  ├─ crates/base-view  อ่าน .base, คัดแถว, คำนวณ, จัดกลุ่ม, สรุป
  │    ├─ crates/base-rs  ตรรกะของเมธอด Bases (วันที่ ข้อความ ตัวเลข)
  │    └─ crates/bl1z  ตัวสูตร (เจ้าของ evaluator ที่เดียว)
  ├─ crates/bl1z-core  ไฟล์ใน vault, ประวัติ, สถานะ, IPC, i18n, log, ค้นหา
  │    └─ crates/doc   แปลงเอกสาร (Markdown, PDF, Notion)
  ├─ crates/plugin     ปลั๊กอิน: formula, icons, theme
  └─ crates/base-gpui-thumbnail  ภาพย่อของ base
```

ยังไม่ถูกต่อเข้ากับอะไร: `crates/app-core` (ชนิดเอกสารกับแอปเจ้าของ), `crates/a2ui-gpui` (วาดหน้าจอจาก A2UI)

## เส้นทางของไฟล์ `.base`

1. `base_view::BaseFile::parse` อ่าน YAML
2. `base_view::query::run` อ่านโน้ตทั้ง vault ทำเป็นแถว คำนวณ `formulas` แล้วใช้ `filters` และ `sort`
3. `base_view::layout` เตรียมวิว (table, cards, list, kanban, map)
4. หน้าจอวาดใน `apps/bl1z-app/src/views.rs` และ `table.rs`; CLI `base:query` ใช้ข้อ 1–2 ชุดเดียวกัน

## เส้นทางของคำสั่ง CLI

- ตารางคำสั่งอยู่ที่ `apps/bl1z-app/src/cli/` (`commands.rs`, `extras.rs`, `live.rs`) ใช้ทั้งตรวจพารามิเตอร์ help และ autocomplete
- คำสั่งที่ต้องคุมแอปส่งผ่าน unix socket `<config>/app.sock` หนึ่งบรรทัด JSON แอปรับที่ `editor/remote.rs` (ยังไม่มีบน Windows)
- vault ที่ใช้: `vault=` > โฟลเดอร์ปัจจุบันที่มี `.obsidian` หรือ `.bl1z` (ยกเว้น home) > vault ของแอป > โฟลเดอร์ปัจจุบัน

## ที่เก็บข้อมูล

| ที่ | เก็บอะไร |
| --- | --- |
| `~/.config/bl1z/` | `settings.json`, `vaults.json`, `markers.json`, `workspaces.json`, ธีม |
| `~/.bl1z/plugins/` | ปลั๊กอินที่ติดตั้งและ `state.json` |
| `<vault>/.bl1z/` | ประวัติไฟล์, ไอคอนที่เลือก, ล่าสุด, บุ๊กมาร์ก |
| `<vault>/.trash/` | ไฟล์ที่ลบ |

## ปลั๊กอิน

โฟลเดอร์ที่มี `plugin.yaml` โฮสอยู่ที่ `crates/plugin` หนึ่งชนิดต่อหนึ่งโมดูล ดู [ปลั๊กอิน](plugins.md)
โหมดจำกัดทำให้ไม่โหลดปลั๊กอินของผู้ใช้เลย

## จุดเริ่มอ่านโค้ด

| อยากแก้ | เริ่มที่ |
| --- | --- |
| หน้าจอหลัก | `apps/bl1z-app/src/editor.rs` |
| หน้าตั้งค่า | `editor/settings_page.rs` |
| ต้นไม้ไฟล์และเมนูคลิกขวา | `editor/files.rs`, `editor/file_menu.rs` |
| สูตร | `crates/bl1z/src/parser.rs`, `crates/base-view/src/functions.rs` |
| การเขียนไฟล์อย่างปลอดภัย | `crates/bl1z-core/src/document_store.rs` |

## ตรวจก่อน push

`scripts/verify.sh --no-render` (fmt, check, test, clippy)
