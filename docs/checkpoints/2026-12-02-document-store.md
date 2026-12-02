---
title: DocumentStore Phase Checkpoint
date: 2026-12-02
tags:
  - mylist
  - checkpoint
  - document-store
  - architecture
status: pr-open-review-fixes-pushed
branch: feat/mylist-document-store
commit: 5732da12bc77df9c4d04dd66bdb6dd1f01811c4a
pull_request: https://github.com/bl1nk-bot/bl1z/pull/69
---

# DocumentStore Phase Checkpoint

## Scope

เมื่อวันที่ 2026-12-02 ได้ปิด implementation รอบ DocumentStore บน branch `feat/mylist-document-store` โดยยังไม่เริ่ม `PropertyResolver`, `QueryEngine`, `ViewSchema`, `ProjectionEngine` หรือ GPUI renderer

## Implemented

- Markdown `Document` พร้อม filename, body, Frontmatter และ links
- Read ที่แยก missing, corrupt และ unsafe path
- Write แบบ atomic พร้อม parent symlink safety และ no-frontmatter body-only policy
- Recursive deterministic listing ผ่าน `SourceSpec` และ `Dataset`
- Rename ที่รักษา bytes และอัปเดต internal Markdown/Wikilinks ผ่าน policy เดียวใน `DocumentStore`
- Trash/restore ผ่าน `.trash/` พร้อม metadata และ `RestoreReceipt`/`CleanupStatus`
- Migration จาก legacy `workspace-desktop.json`, `types.json`, `backlink.json` และ `dashboard.yaml`
- Preserve legacy source และไม่ overwrite canonical output ที่มีอยู่แล้ว

## Parallel work

งานถูกแบ่งเป็น worktree/branch อิสระ แล้วรวมตามลำดับ dependency:

1. `list`
2. `rename`
3. `trash/restore`
4. `migration`
5. write path hardening
6. link parsing/backlink policy
7. restore failure outcomes

การรวมสุดท้ายอยู่ใน commit `111b7a0` และ review-fix commits อยู่ที่ `741e208`, `44100bc`, `274d5d2`, `5732da1`; ไม่มี UI หรือ domain semantics จาก `base-view` ถูกคัดลอกเข้า `mylist-core`

## Verification

- `cargo fmt --all -- --check` ผ่านหลัง review fixes
- `git diff --check` ผ่านหลัง review fixes
- `cargo test -p mylist-core --test migration_contract` — 10 ผ่าน
- `cargo test -p mylist-core --test document_store_contract` — 37 ผ่าน
- `cargo test -p mylist-core --test schema_fixture` — 1 ผ่าน
- `python3 tools/test_mylist_schemas.py` — 6 ผ่าน
- `cargo test --workspace` ผ่าน
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` ผ่าน
- `cargo test --workspace --doc` ผ่าน; doctests ที่ถูก ignore ยังคงเป็นรายการเดิมของ repository
- ไม่มี conflict markers ใน source ที่เปลี่ยน
- changed Rust lines ไม่มี `unsafe`

ผลล่าสุดจาก GitHub หลัง push: PR #69 เปิดอยู่, head เป็น `5732da12bc77df9c4d04dd66bdb6dd1f01811c4a`, mergeable เป็น `true` และ bot reviews เดิมอ้างถึง commits ก่อนหน้า (`3e6dec1`/`b309ddc`) ไม่ใช่ review run ของ head ใหม่

GitHub มี check บางรายการยัง pending และ `Lint Commit Message` ยัง fail จาก commit เก่าที่อยู่นอก review-fix รอบนี้ (`docs: establish mylist schema authority and contracts`, merge commit และ `fix: make trash restore persistence outcomes explicit`); จึงไม่แก้ประวัติ branch โดยพลการในรอบนี้

## Gate status

เปิด PR #69 เพื่อ review บน GitHub แล้วและ push review fixes แล้ว แต่ยังไม่ merge เข้า `main` และยังไม่อนุมัติให้เริ่ม PropertyResolver จนกว่า PR จะผ่าน human review, checks ที่เกี่ยวข้อง และตรวจ public contract ของ `DocumentStore` ใน integration branch

ข้อจำกัดที่บันทึกไว้: บน platform ที่ไม่ใช่ Unix ไม่มี directory fsync จึงรับประกัน atomic namespace semantics แต่ไม่อ้าง crash durability ของ directory entry

## Next checkpoint

หลัง PR ผ่าน review ให้แตก `feat/mylist-property-system` จาก commit ที่ผ่าน gate และเพิ่ม `property_contract` โดยให้ formula owner เดียวคือ `bl1z`

Related notes: [[index]], [[../architecture/BRANCH-INTEGRATION-WORKFLOW]], [[../architecture/CODEBASE-DESIGN]], [[../specs/SPEC-document-store]]
