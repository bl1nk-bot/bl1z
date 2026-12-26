# 2026-12-06 — mylist app layer

บันทึกสถานะของ `apps/mylist` + `crates/mylist-core` หลังงาน UI layer

## ทำแล้ว
- **theme:** ธีม JSON 21 ชุด (`apps/mylist/themes/`, จาก GPUI Kit), `settings.json` (theme/mode/locale/editor/keymap/workspace), theme picker, chrome อ่าน token จาก `Theme`
- **autocomplete:** symbol จาก `bl1z` + keyword/operator + คำจาก buffer; popup ↑↓/Tab/Enter; `complete::apply_completion`, `cycle_index`, `word_candidates` (TDD)
- **search:** `mylist-core::search` (literal + fuzzy `nucleo-matcher` + `VectorIndex`/`hashing_embed`); Search overlay ใน app
- **markers:** Bookmark/Breakpoint + next/prev wrap; persist ต่อไฟล์ใน `~/.config/mylist/markers.json`
- **dev env:** `scripts/setup-gpui-env.sh` (`--check`/`--install`), `docker/dev.Dockerfile`, `docker/compose.dev.yml`

## สถานะ migration (WIP)
- dependency เปลี่ยนเป็น **GPUI Kit 0.12** (`gpui = { package = "gpui-kit" }`) เพื่อใช้ `LineDecoration`/`GutterMarker`
- `cargo check -p mylist --features desktop` ต้องมี fontconfig/xkbcommon; container headless คอมไพล์ไม่ได้ (ไม่มี root) — ใช้ script หรือ Docker
- gutter ยังไม่ผูก; รอ desktop build ผ่านก่อน

## Verification
- `cargo check -p mylist` = 0
- `cargo test -p mylist-core` = 0 (15 suites: complete, search, markers, symbols, i18n, …)
- desktop: blocked by system libs ใน container

## Commits หลัก
`ab2ab6d` apply_completion · `dea588b` keyword/operator · `03f8de0` Tab · `2466589` ↑↓/Enter · `276f0b0` autocomplete · `5fbfb3a` search · `0977530` markers · `ddf99a9` persist · `ddab032` GPUI Kit WIP · `4677bd9` dev env
