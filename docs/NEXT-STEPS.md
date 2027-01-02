# Next steps (persisted so it isn't forgotten)

## งานรอบถัดไป (เริ่มหลังจบรีวิวรอบนี้)

### 1. จัดโครง crate ใหม่
- แต่ละ crate ทำหน้าที่เดียว มีคำอธิบายหน้าที่ชัดเจน ไม่ปนกัน
- แยก crate ที่ใหญ่หรือทำหลายหน้าที่ รวมหรือตัด crate ที่เล็กจนไม่จำเป็นต้องแยก
- ปรับโครงในแต่ละ crate ให้อ่านง่าย
- `a2ui-gpui`, `app-core` ถูกนำเข้ามาแล้วแต่ไม่มีใครเรียก (`base-rs` ต่อเข้า `base-view` แล้ว): ต้องนำมาใช้งาน (ไม่ใช่ตัดทิ้ง) โดยดูก่อนว่าแต่ละตัวเข้ากับฟีเจอร์ไหน จุดเริ่มที่เห็น
  - `app-core` แยกชนิดเอกสารจากนามสกุลไฟล์: น่าจะใช้กับโหมด Launchpad และต้นไม้ไฟล์
  - `a2ui-gpui` วาดหน้าจอจากข้อความของ agent: น่าจะใช้กับแผง Agent

### 2. ร่างข้อกำหนดการเขียนโค้ด
ร่างจากปัญหาและความไม่เป็นระเบียบที่เอเจนต์รอบก่อน ๆ ทิ้งไว้ ให้ตรวจร่างก่อนนำไปใช้เป็นข้อผูกมัดของโปรเจกต์

### 3. schema ของ settings และคอนฟิกทุกไฟล์
ให้คนอื่นหรือนักพัฒนาปรับได้ง่าย และเป็นแหล่งความจริงของโปรเจกต์

### 4. ฟีเจอร์
- โหมด Launchpad: เปิดและแก้ไฟล์ `md` / `txt` ที่อยู่นอก vault ได้เร็ว โดยไม่เปิด vault
- สลับ vault ได้ง่าย
- เปิด vault ใหม่หรือเปิดจากโฟลเดอร์แล้วทำ index

### 5. branch สำหรับออกแบบและทดลองฟีเจอร์
ทดลองก่อนว่าควรมีหรือไม่ ทำให้ช้าหรือใช้ทรัพยากรเพิ่มแค่ไหน

### 6. ประสิทธิภาพและสภาพแวดล้อม
- vault หลายแสนถึงหลายล้านไฟล์: แสดงรายการ ค้นหา และ index ค้างหรือกระตุกหรือไม่
- ไฟล์ขนาด 100 MB ขึ้นไป
- เครื่องที่ไม่มี GPU
- พฤติกรรมบนแต่ละ OS
- dogfood แบบใช้งานโหด ๆ

### 7. เทสต์
unit test ครอบคลุมทุกส่วนที่มีอยู่ตอนนี้

### 8. ค้างจากรอบนี้
- โฟลเดอร์ยังเปลี่ยนชื่อและลบจากแอปไม่ได้
- การเปลี่ยนภาษาจะเริ่มแอปใหม่
- สวิตช์ CLI สวิตช์ปลั๊กอิน และปุ่มเลือกโฟลเดอร์ ยังไม่ได้กดลอง
- ยังไม่ได้ลองบน Windows และ macOS
- หน้าตั้งค่าและการแก้ UX รอบล่าสุด (commit `2606661`) ยังไม่ผ่านรีวิว ให้รีวิวก่อนเปิด PR

### ความเข้ากันได้ของ `.base`

ทดสอบด้วยไฟล์ที่เขียนตามรูปแบบ Obsidian Bases รายการที่ยังไม่รองรับอยู่ใน [docs/th/bases.md](th/bases.md)
ทางแก้ที่คิดไว้:

| เรื่อง | ทางแก้ |
| --- | --- |
| ฝัง base ในโน้ต | พรีวิวเรียก `base_view::query::run` แล้ววาดด้วยตารางตัวเดิม |
| `displayName` ที่หัวตาราง | ให้ `table.rs` ใช้ชื่อจาก `BaseFile::columns` เหมือนวิวการ์ด |
| การ์ดคัมบังไม่แสดงค่า | ใช้ `order` แบบเดียวกับวิว `cards` |
| `this` | ส่งไฟล์ที่กำลังเปิดเข้า `query::run` |
| regex `/.../` | เพิ่มชนิด literal ใน lexer ของ `bl1z` |
| วิว `map` แบบพิกัด | ต้องตกลงก่อนว่าจะเปลี่ยนจากกราฟลิงก์หรือเพิ่มเป็นอีกวิว |

### ข้อสังเกตจากโค้ด ณ ตอนเขียนโน้ต (ใช้เป็นจุดเริ่มของข้อ 1 และ 2)

จำนวนบรรทัด Rust รวมเทสต์:

| crate | บรรทัด | ใครใช้ |
| --- | --- | --- |
| `apps/bl1z-app` | ~16,700 | (ไบนารี) รวมหน้าจอ CLI TUI IPC การลงทะเบียน ไว้ด้วยกัน |
| `crates/bl1z` | ~11,500 | app, base-rs, base-view, bl1z-core, plugin |
| `crates/base-view` | ~10,300 | app, base-gpui-thumbnail |
| `crates/bl1z-core` | ~8,000 | app รวมไฟล์ใน vault, ประวัติ, สถานะ, IPC, i18n, log, ค้นหา |
| `crates/doc` | ~3,100 | bl1z-core |
| `crates/a2ui-gpui` | ~2,300 | ไม่มี crate ใดใช้ |
| `crates/base-gpui-thumbnail` | ~2,200 | app |
| `crates/base-rs` | ~1,400 | ไม่มี crate ใดใช้ |
| `crates/plugin` | ~750 | app |
| `crates/app-core` | ~150 | ไม่มี crate ใดใช้ และ `Cargo.toml` ไม่มี `description` |

- `apps/bl1z-app/src/editor.rs` ยาวราว 3,200 บรรทัด ถือ state และวาดหน้าจอเกือบทั้งหมด `cli/commands.rs` ราว 1,400 บรรทัด
- ที่เก็บของผู้ใช้กระจายสามที่: `~/.config/bl1z/`, `~/.bl1z/plugins/`, `<vault>/.bl1z/`
- หา home และโฟลเดอร์ตั้งค่าเขียนซ้ำในหลายไฟล์ (`bl1z-core/config.rs`, `bl1z-app/settings.rs`, `plugin/formula`)
- `settings.json` มีช่องที่ประกาศไว้แต่ไม่มีโค้ดอ่าน (เจอแล้วสองช่องคือ `editor.autocomplete` กับ `editor.font_size` ซึ่งต่อให้ทำงานแล้ว ช่องอื่นยังไม่ได้ไล่ตรวจ)
- สแกน vault ทั้งก้อนซ้ำในหลายคำสั่งและหลายหน้าจอ ไม่มี index
- `docs/NEXT-STEPS.md` ด้านล่างมีรายการเก่าที่ยังไม่ได้ตรวจว่าตรงกับปัจจุบันหรือไม่


## done
- PDF import (IR/markdown), MD→PDF export, scanned detection, /Length chain preflight
- `crates/app-core` app/document kind registry
- PR #148 (pdf-features) with review fixes; review threads mostly resolved in code

## open
1. P1: lopdf /Length stack overflow — vendored depth patch did NOT stop the overflow
   (verified with valid chain PDF: exit 127). Options: isolate parsing in a child
   process, or upstream/patch correctly; preflight mitigates plain N 0 R chains; generation/whitespace/compressed bypasses remain open.
2. GUI: open/save PDF in bl1z (document store currently text-only).
3. API server: `hermes -p default gateway restart` to pick up the new
   `API_SERVER_KEY` in `~/.hermes/.env`, then point dsh/orca at 127.0.0.1:8642/v1.
4. GenOffice adaptation: app-core done; engines (docx/xlsx/pptx/pdf), AI panel,
   file search, CLI/MCP are phased.
5. PR #148: resolve remaining review threads / re-run CodeRabbit/CodeX.

## rule
Any promise of "next time" gets a line here and a commit before it is dropped.
