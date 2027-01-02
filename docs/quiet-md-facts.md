# quiet-md: ข้อเท็จจริงที่ใช้ตัดสินใจ (ฉบับสมบูรณ์ ไม่ต้องเปิดรีโพอีก)

สถานะ: **ร่างรอเจ้าของตรวจ** ยังไม่ได้ commit

ต้นทาง: https://github.com/s1dashu/quiet-md ที่ commit `2ee19b3` (clone ชั่วคราวใน session นี้ ไม่อยู่ใน repo) ทุกข้อด้านล่างอ้างอิงตำแหน่งในรีโพนั้น

ทุกค่าตัวเลขและข้อความที่ยกมา ผ่านการสกัดจากโค้ดแล้ว ยกเว้นข้อที่ระบุว่า "ยังไม่พบ"

## A. สิทธิ์ใช้งาน (license)

- โค้ดหลักใช้ **MIT** (`LICENSE:1-3`, "Copyright (c) 2026 s1dashu")
- โค้ดที่ vendor มา มีสิทธิ์ของตัวเอง:
  - `vendor/gpui`, `vendor/gpui_android`: Apache-2.0
  - `vendor/pdfcraft`: MIT OR Apache-2.0
  - `vendor/pele-rs`: MIT OR Apache-2.0 OR BSD-3-Clause OR 0BSD
  - `vendor/xim-ctext`: MIT
  - `vendor/accesskit_macos`: MIT OR Apache-2.0
- **ไม่พบ GPL ใน `vendor/`** (ผลจากการค้นหาคำว่า gpl คือคำว่า SpringPlayback ซึ่งเป็นผลบวก)
- ใน `THIRD_PARTY.md` มี dependency ที่เป็น GPL หรือ LGPL เป็นทางเลือก (`THIRD_PARTY.md:683` self_cell, `:616-617` r-efi) และบอกว่าไวยากรณ์ไฮไลต์ที่เป็น GPL, MPL หรือไม่ระบุสิทธิ์จะไม่ถูกรวมในไบนารี (`:1170`)
- **ข้อควรทำถ้าคัดลอกโค้ด MIT:** ต้องคงประกาศลิขสิทธิ์และข้อความสิทธิ์ไว้ในไฟล์นั้น (bl1z ใช้ Apache-2.0)

## B. ตัวทำงานแยก (child process) สำหรับ PDF

ไฟล์: `crates/pdf/src/worker.rs` และ `crates/pdf/src/bin/worker.rs`

- **เริ่มโปรแกรมลูก:** `worker.rs:433-436` รัน `Command::new(exe).arg(ARG)` โดย `ARG = "--quiet-pdf-worker"` (`:24`) ตั้งค่า env `QUIET_PDF_WORKER_MEMORY` และเปิด stdin/stdout/stderr เป็นท่อ โปรแกรมลูกจะไม่ทำงานถ้าไม่มีอาร์กิวเมนต์นี้ (`bin/worker.rs:21-27`)
- **จำกัดหน่วยความจำ:** ใช้ `Capped<A>` เป็น global allocator (`worker.rs:75-116`) นับทุกการจัดสรร (`:81-89`) ถ้าเกินเพดาน การจัดสรรคืน null และโปรแกรมลูกเขียน `quiet-pdf-worker: memory cap` ลง stderr (`:86`)
  - เพดานค่าเริ่มต้น: `1usize << 30` (1 GiB) อ่านจาก `QUIET_PDF_WORKER_MEMORY` (`:40`) และ `WorkerLimits` ใช้ `memory: 1 << 30` (`:393`)
  - ตอนขยาย buffer นับทั้งของเก่าและของใหม่ระหว่างคัดลอก สำหรับขนาด 1 MiB ขึ้นไป (`:79`, `:109-115`)
  - ตัวจัดสรรจริงเป็น `big_alloc` ของแอป ผูกด้วย `#[path]` (`bin/worker.rs:5-12`) ถ้าไม่ใช่ Unix ใช้ `System` (`:13-15`)
- **จัดการตอนพัง:** SIGABRT ถูกตั้งให้เรียก `_exit(3)` จึงไม่มีรายงานการพัง (`worker.rs:47-55`) บน Windows ตั้ง `SetErrorMode` (`:56-61`)
- **เวลาสูงสุด:** `WorkerLimits { memory, deadline: 20 วินาที }` (`:382-394`) ถ้าเกินเวลา `wait()` จะ kill โปรแกรมลูกและคืน `Error::TimedOut` (`:541-548`) การหยุดเรนเดอร์ของเครื่องยนต์ตั้งที่ `Limits::time` (`:387-388`)
- **ตายแล้วทำอย่างไร:** ถ้าช่องรับคำตอบปิด จะแปลงเป็น `Error::OutOfMemory` ถ้า stderr มีข้อความ `memory allocation of` หรือ `quiet-pdf-worker: memory cap` (`:453`, `:533-540`) นอกนั้นเป็น `Error::Worker("the worker died")`
- **เริ่มใหม่:** `call()` (`:460-486`) ทิ้งโปรแกรมลูกที่จบแล้ว (`try_wait`, `:465`) เริ่มตัวใหม่ (`:466`) แล้วส่งไฟล์ปัจจุบันไปเปิดใหม่ด้วย `Open` (`:467-473`, `send_file` ที่ `:488-500`) ก่อนส่งคำขอจริง การแก้ไขที่ค้างจะถูกรวมเข้าไปก่อน (`:492-496`)
- **ยกเลิก:** ฝั่งเรียกส่ง `Cancel` ได้ ฝั่งแม่เช็กทุก 20 มิลลิวินาที (`:521-530`) แล้วส่งเฟรม `Request::Cancel(id)` ที่ id 0 (`:528`) ฝั่งลูกตั้งธงการเรนเดอร์ที่กำลังทำ (`:207-217`)
- **รูปแบบข้อความ:** แต่ละเฟรมเป็นความยาว u32 แบบ little-endian ตามด้วย JSON ของ `(id, value)` แล้วความยาวอีกค่าแล้วข้อมูลดิบ (รูปพิกเซล ไฟล์ หรือว่างเปล่า) (`:8-9`, `:174-198`) รายการคำขอ `:118-144` และคำตอบ `:146-172`
- **ค่าที่ส่งกลับ:** `Reply::Failed(e)` กลายเป็น `Err(e)` (`:483`) คำตอบที่ id เก่าถูกทิ้ง (`:532`) สร้างโปรแกรมลูกไม่ได้ได้ `Error::Worker("can't start …")` (`:436`) ท่อขาดได้ `Error::Worker("the worker stopped: …")` (`:499`, `:518`)

## C. ค่าขีดจำกัดของเครื่องยนต์ PDF (`crates/pdf/src/lib.rs`)

ค่าเริ่มต้น (`lib.rs:103-111`):

| ฟิลด์ | ค่า | บรรทัด |
|---|---|---|
| `max_pixels` | 64 << 20 | 77, 108 |
| `max_image_pixels` | 150,000,000 | 79, 108 |
| `max_ops` | 4,000,000 | 81, 108 |
| `max_ink` | 1e8 | 84, 108 |
| `time` | 15 วินาที | 86, 108 |
| `max_child_pixels` | 1 << 30 | 91, 115 |
| `max_layer_tiles` | 6,000,000 | 96, 116 |
| `max_decoded` | 256 << 20 | 100, 114 |

ค่าสำหรับในโปรเซส `Limits::in_process()` (`:122-125`): 24 << 20 พิกเซล, 40,000,000 พิกเซลรูปภาพ, 2,000,000 ops, 4e7 ink, 8 วินาที, 96 << 20 พิกเซลลูก, 2,000,000 layer tiles, 256 << 20 decoded

## D. สภาพแวดล้อมสคริปต์แบบจำกัดสิทธิ์ (`crates/cli/src/js.rs`, `prelude.js`)

- ใช้ rquickjs (QuickJS) (`js.rs:10-11`)
- การเชื่อมต่อจากโค้ดไปยังโฮสต์มีแค่ `__q` (เรียก session), `__print`, `__guide` (`js.rs:45-56`) **ไม่มีการเชื่อมต่อกับไฟล์ เครือข่าย หรือ process** (`crates/cli/Cargo.toml:3` เขียนว่า "QuickJS: no network, no files")
- ขีดจำกัด: heap 512 << 20 (`js.rs:35`), stack 4 << 20 (`:36`), หยุดเมื่อครบเวลา (`:37-40`) เวลาเริ่มต้น 60 วินาที (`lib.rs:687`)
- ข้อความที่พิมพ์ออกมาจำกัดที่ 2 MB (`js.rs:53-54`)
- โหมด sandbox: ตั้ง `session.sandbox = true` ก่อนรันและรีเซ็ตหลังรัน (`js.rs:23`, `:28`) ตรวจที่ `session.rs:891` (ไม่ให้นำรูปเข้า), `library.rs:200` (อ่านไฟล์นอกห้องสมุดไม่ได้), `entries.rs:272`, `entries.rs:430` (เขียนไฟล์นอกห้องสมุดไม่ได้)
- มีเทสต์ `crates/cli/tests/cli.rs:208` ชื่อ `the_sandbox_has_no_files_or_network`
- เครื่องมือที่สคริปต์เรียกได้ (`prelude.js:104-127`): ls, find, doc, create, mkdir, check, trash, untrash, purge, rename, move, remove, pin, lock, duplicate, info, comments, settings, unusedAssets, call

## E. CLI และ MCP ให้ agent ใช้ (`crates/cli/src/mcp.rs`, `session.rs`, `blocks.rs`)

- **โปรโตคอล:** JSON-RPC 2.0 ทีละบรรทัดทาง stdin/stdout รองรับ batch (`mcp.rs:1-5`, `:133-135`) เมธอด: initialize, ping, tools/list, tools/call, resources/list, resources/templates/list, resources/read, prompts/list (`:76-105`) เวอร์ชันโปรโตคอลค่าเริ่มต้น `2025-06-18` (`:83`)
- **เครื่องมือ MCP มีสองตัว:**
  - `quiet` รับ `{args: string[], stdin?}` แล้วรันหนึ่งคำสั่งของ CLI (`mcp.rs:19-25`)
  - `quiet_run` รับ `{code, dry_run?, timeout?}` แล้วรันสคริปต์ timeout ค่าเริ่มต้น 60 วินาที (`mcp.rs:27-34`)
  - ถ้าเปิด `--app` จะมีเครื่องมือเพิ่มสำหรับแผง (`mcp.rs:90`)
- **ผลลัพธ์:** `content` เป็นข้อความ พร้อม `isError` (`mcp.rs:94-95`)
- **ข้อผิดพลาดของ CLI:** รูป JSON เป็น `{"error":{"code","message","hint"}}` (`fail.rs:29`) รูปข้อความอยู่ที่ `fail.rs:31`
- **ลายนิ้วมือของ block:** การอ้างอิงมีรูป `#3.1~k7f2` คือตำแหน่งกับลายนิ้วมือ (`blocks.rs:1-10`) ลายนิ้วมือคือ SHA-1 ของ `kind\0text\0inline-xml` (`crates/core/src/block_ref.rs:36-42`) เอา 4 ไบต์แรกเป็น u32 แบบ big-endian แล้วแปลงเป็น 4 ตัวอักษรจากตัวอักษร `abcdefghijkmnpqrstuvwxyz23456789` ทีละ 5 บิต
- **เมื่อไม่ตรง (`blocks.rs:115-129`):**
  - ถ้า block ที่ตำแหน่งนั้นมีลายนิ้วมือตรง ใช้ block นั้น
  - ถ้าไม่ตรง แต่มี block เดียวที่มีลายนิ้วมือนั้นที่อื่น ใช้ block นั้น เพราะถูกย้ายไปแล้ว (`:121-123`)
  - นอกนั้นคืน `stale_ref` พร้อมข้อความหนึ่งในสามแบบ และคำแนะนำ "the document changed since you read it: run `quiet outline` or `quiet blocks` again"
  - ถ้ามี block ตรงหลายตำแหน่ง ก็ล้มเช่นกัน (`:127`)
- **คู่มือ agent:** ฝังในไบนารีจาก `skills/quiet-md/references/guide.md` ผ่าน `include_str!` (`crates/cli/src/lib.rs:41`) เรียกด้วย `quiet guide` หรือ `quiet skill` รองรับ `--compact` (`lib.rs:630-648`)

## F. การทดสอบสุ่มของตัวแก้ไขเอกสาร (`crates/core/src/editor/fuzz_tests.rs`)

- สุ่มคำสั่งแก้ไขจากเอกสารเริ่มต้น ตรวจ invariant หลังทุกขั้น แล้วทดสอบ save ไป-กลับ และ undo/redo ทั้งหมด ผลลัพธ์กำหนดได้ด้วย seed (`:1-4`)
- **ตรวจหลังทุกขั้น** (`run()` `:1731-1811`):
  - ไม่มี container ว่างเหลือ (`:1751-1754`)
  - generation เพิ่มเมื่อเอกสารเปลี่ยน (`:1756-1758`)
  - หน่วยที่ใกล้เคียงตรงกับหน่วยจริง (`:1762-1766`)
  - การเลือกบล็อกตรงกับรายการ (`:1768-1773`)
  - การคัดลอกตามการเปลี่ยนแปลงให้ผลเหมือนเอกสาร (`:1774-1799`)
  - `check()` ทุกขั้น (`:1803`) และ round trip ทุก 25 ขั้น (`:1806-1810`)
- **`check()`** (`:1544-1596`) ตรวจ: เอกสารไม่ว่าง, ชื่อ/บล็อก/ความเห็นถูกต้อง, การเลือกถูกต้อง, ปลายการเลือกบล็อกมองเห็นได้, `is_hidden` ตรงกับลำดับบล็อก, การเลือกไม่ข้ามขอบตาราง
- **ตอนจบ** (`:1812-1829`): round trip, redo ทั้งหมด, undo ทั้งหมด ถ้า undo น้อยกว่า 500 ครั้ง การ undo ทั้งหมดต้องได้เอกสารเริ่มต้น
- **เมื่อพัง:** panic พร้อม `seed {seed}, step {n}` 12 ขั้นสุดท้าย และเอกสาร (`:1739-1742`) การพังแบบขนานจัดกลุ่มตามชนิดพร้อม seed (`:1834-1890`)
- **วิธีรัน:** เทสต์ `random_edits_keep_the_model_valid` (`:1965-1972`)
  - `FDL_FUZZ_SEEDS` ค่าเริ่มต้น 40 (`:1894-1900`, `:1970`)
  - `FDL_FUZZ_STEPS` ค่าเริ่มต้น 300 (`:1969`)
  - `FDL_FUZZ_SEED=k` รันซ้ำ seed เดียว (`:1894-1896`)
  - `FDL_FUZZ_TRACE=1` พิมพ์ทุกขั้น (`:1800-1802`)
  - เทสต์ปุ่ม vim `random_edits_vim_keys` 40 seed 300 ปุ่ม (`:1954-1963`)
- `scripts/check.py:114-116` รันแบบ release ด้วย 2000 seed CI รันเฉพาะ sync fuzz ด้วย 200 seed (`.github/workflows/ci.yml:126-129`)

## G. บันทึกอัตโนมัติและประวัติเวอร์ชัน

- **หน่วงการบันทึก:** `SAVE_DELAY` 500 มิลลิวินาที (`src/app.rs:67`) ถ้ามีอุปกรณ์อื่นเปิดห้องสมุดอยู่ 300 มิลลิวินาที (`:69`) ขีดจำกัดสูงสุด 2 วินาที (`:70`)
- **ปุ่มเมื่อความขัดแย้ง** (`src/editor/conflict_bar.rs:204-212`): "知道了 / Got it" (เก็บของฉัน), "恢复我的 / Restore mine" (เอาของเขา), "都保留 / Keep both" (เก็บทั้งคู่)
- **ชนิดการเลือก:** `crates/core/src/conflict_record.rs:62` มี Mine, Theirs, Both ทาง CLI: `quiet sync resolve --keep mine|theirs|both` (`crates/cli/src/sync.rs:598-599`)
- **โฟลเดอร์กู้คืน:** `docs/FORMAT.md:345` ระบุ `quiet-md/recovery/<library-id>/` ใน local application data **ยังไม่พบโค้ดที่ใช้โฟลเดอร์นี้** (การค้นหาเจอแค่ "recovery code" ของ cloud e2ee)
- **จำกัดความถี่ของ snapshot:** `crates/core/src/versions.rs:13-14` `MIN_INTERVAL = 300` วินาที snapshot อัตโนมัติของเอกสารเดียวห่างกันอย่างน้อยเท่านี้ (บังคับที่ `:150-152` ถ้าไม่ได้บังคับ) ข้อความเหมือนเดิมไม่เพิ่ม snapshot (`:147-149`)
- **จำนวน snapshot:** `MIN_LIMIT = 1`, `MAX_LIMIT = 30`, `DEFAULT_LIMIT = 20` (`versions.rs:10-12`) เก็บ 20 ต่อเอกสารโดยค่าเริ่มต้น ปรับได้ 1 ถึง 30 ใน Settings › Editing (`docs/FORMAT.md:330`)
- **งบพื้นที่:** `LIBRARY_BUDGET = 200 << 20` (209,715,200 ไบต์) สำหรับทุกไฟล์ใต้ `history/` ต่อห้องสมุด ลบตัวที่เก่าที่สุดก่อน (`versions.rs:15-16`, `:192-208`) เรียกที่ `store.rs:3263`
- **ยูนโด:** `UNDO_STEPS = 500`, `UNDO_BYTES = 256 << 20`, `UNDO_MIN_STEPS = 20` (`crates/core/src/editor/core.rs:529-533`, ตัดที่ `:1498`)

## H. การรวมยูนโดของการพิมพ์

- รวมเมื่อห่างกันน้อยกว่า 700 มิลลิวินาที (`crates/core/src/editor/core.rs:1334`) และ `EditKind::Equation` ไม่รวมเลย (`:1334`)

## I. ตัวตรวจ layer (`tools/dsm/dsm.py`)

- ตรวจเมทริกซ์การพึ่งพาของโมดูลระดับบนสุดใน `crates/core/src` และ `src/` (`dsm.py:1-16`)
- ชั้น LAYERS จากล่างขึ้นบน (`:27-51`) ขอบที่ "ผิด" คือชี้ขึ้นชั้น หรือชี้ไปพี่น้องในชั้นเดียวกัน (`:126-128`, `SIBLINGS` ที่ `:54`)
- มีข้อยกเว้นเดียวใน EXCEPTIONS: `app/editor` ไป `app/table` (`:57-61`)
- วัดเพิ่ม: ขนาดวงจร (Tarjan) (`:130-153`), propagation cost (`:211`), `impl Workspace` นอก shell (`:185-191`), เครื่องหมาย "过渡" (`:194`), GPUI Kit นอก design (`:201-202`), downcast ไป Workspace (`:206-207`)
- **เป็น ratchet:** `--check` ล้มเมื่อค่าเกิน `tools/dsm/baseline.json` (`:258-268`) CEILINGS คงที่ โดย propagation_cost 20 และอื่น ๆ 1 (`:66`, `:261`) `--update` เขียน baseline ใหม่ (`:256-257`)
- รัน: `python3 tools/dsm/dsm.py --check` ใช้ไลบรารีมาตรฐานของ Python เท่านั้น (`:4`) `scripts/check.py:64-67` ห่อไว้ และถูกเรียกที่ `check.py:101` และ `:158` เมื่อ crates หรือ tools/dsm เปลี่ยน

## J. งบประสิทธิภาพ (`docs/performance/gate.md`, `tools/perf/suite.py`)

- กฎ: ค่าแย่กว่า baseline × ตัวคูณ + ค่าเผื่อ ถือว่าล้มเหลว (`gate.md:57`)
  - เวลา: 20% + 25 มิลลิวินาที
  - งานต่อเฟรม: 25% + 1 มิลลิวินาที
  - หน่วยความจำ: 10% + 6 MiB
  - CPU และการตื่นตอนว่าง: 50% บวกเล็กน้อย
  - ค่าการเปิดแอปรายงานอย่างเดียว ไม่ถูกคุม
- ค่าจริงใน `tools/perf/suite.py:109-118`
- กฎพื้น (`gate.md:59`): baseline ขยับได้ไปทางที่เร็วขึ้นเท่านั้น ไม่มีเวอร์ชันใดช้ากว่าการวัด 2026-12-21 โดยไม่ได้รับอนุมัติจากผู้ดูแล
- ฉากทดสอบ: เปิดแอป พิมพ์ เลื่อน หน่วยความจำ ว่าง mermaid ค้นหา (`gate.md:20-30`) รันบนเครื่อง UI เท่านั้น (`:41`) ชุดกลางคืนราว 25 นาที (`:53`)

## K. ไฟล์คำศัพท์ภาษาอื่น (`docs/l10n/`)

- มีแปดไฟล์ หนึ่งไฟล์ต่อหนึ่งภาษา: ar, es, fr, ja, ko, tr, vi, zh_tw
- ภาษาจีนเป็นต้นฉบับ (`glossary-ja.md:3`)
- โครงสร้าง: หัวข้อ H1, คำนำ, "## Conventions" เป็นตาราง Topic | Rule, แล้ว "## Core concepts" เป็นตาราง 中文 | English | ภาษานั้น | Notes (`glossary-ja.md:5-25`)
- ไฟล์สตริง `src/l10n/strings/sync.rs:9-15` มีคำแปลแปดภาษาต่อคีย์ เรียงตาม zh-TW, ja, ko, fr, es, ar, tr, vi

## ความไม่ตรงกันและสิ่งที่ยังไม่รู้

- พาธของโปรแกรมลูก PDF คือ `crates/pdf/src/bin/worker.rs` ไม่ใช่ `src/bin/worker.rs`
- โฟลเดอร์กู้คืนมีแค่ในเอกสาร `docs/FORMAT.md` ไม่มีในโค้ด
- ยังไม่ได้ตรวจว่าโค้ดถูกคอมไพล์และเทสต์ผ่านจริง (ไม่ได้รัน)
- ยังไม่ได้เปิดเอกสาร `docs/adr/0002` และ `0003` ของ quiet-md (ไม่เกี่ยวกับงานนี้)

## หมายเหตุสำหรับ bl1z

- ข้อ B (โปรแกรมลูก) ตรงกับปัญหา P1 ของ bl1z โดยตรง แต่ quiet ใช้ engine คนละตัวและมีตัวจัดสรรหน่วยความจำเอง
- ข้อ D และ E เป็นแนวคิดที่ยังไม่ได้ตัดสิน
- ข้อ F ใช้ได้กับตัวประมวลสูตรของ bl1z โดยต้องเขียนใหม่ เพราะ fuzz ของ quiet ผูกกับโมเดลเอกสาร
