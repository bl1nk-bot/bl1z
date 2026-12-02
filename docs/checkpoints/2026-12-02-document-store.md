---
title: DocumentStore Phase Checkpoint
date: 2026-12-02
tags:
  - mylist
  - checkpoint
  - document-store
  - architecture
status: pr-open
branch: feat/mylist-document-store
commit: 111b7a0edeed9670a82b4c4d8c487561a495f972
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

การรวมสุดท้ายอยู่ใน commit `111b7a0` และไม่มี UI หรือ domain semantics จาก `base-view` ถูกคัดลอกเข้า `mylist-core`

## Verification

- `cargo fmt --all -- --check`
- `git diff HEAD^ HEAD --check`
- `cargo test -p mylist-core`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `cargo test --workspace --doc`
- ไม่มี conflict markers ใน source ที่เปลี่ยน
- working tree สะอาดหลัง implementation

ผลล่าสุดจาก contract tests:

- DocumentStore contract: 33 tests ผ่าน
- Migration contract: 4 tests ผ่าน
- workspace tests และ doctests ผ่าน; doctests ที่ถูก ignore ยังคงเป็นรายการเดิมของ repository

## Gate status

เปิด PR #69 เพื่อ review บน GitHub แล้ว แต่ยังไม่ merge เข้า `main` และยังไม่อนุมัติให้เริ่ม PropertyResolver จนกว่า PR จะผ่าน human review และตรวจ public contract ของ `DocumentStore` ใน integration branch

ข้อจำกัดที่บันทึกไว้: บน platform ที่ไม่ใช่ Unix ไม่มี directory fsync จึงรับประกัน atomic namespace semantics แต่ไม่อ้าง crash durability ของ directory entry

## Next checkpoint

หลัง PR ผ่าน review ให้แตก `feat/mylist-property-system` จาก commit ที่ผ่าน gate และเพิ่ม `property_contract` โดยให้ formula owner เดียวคือ `bl1z`

Related notes: [[index]], [[../architecture/BRANCH-INTEGRATION-WORKFLOW]], [[../architecture/CODEBASE-DESIGN]], [[../specs/SPEC-document-store]]
