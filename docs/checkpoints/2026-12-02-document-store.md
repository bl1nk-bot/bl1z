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
commit: 3fc930d552ee2d2b0a27c7f81e693d266d6fd571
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

การรวมสุดท้ายอยู่ใน commit `111b7a0` และ review-fix commits อยู่ที่ `741e208`, `44100bc`, `274d5d2`, `5732da1`, `2781cee`, `caa523e`, `b0fb1a0`, `3fc930d`; ไม่มี UI หรือ domain semantics จาก `base-view` ถูกคัดลอกเข้า `mylist-core`

## Verification

- `cargo fmt --all -- --check` ผ่านหลัง review fixes
- `git diff --check` ผ่านหลัง review fixes
- `cargo test -p mylist-core --test migration_contract` — 11 ผ่าน
- `cargo test -p mylist-core --test document_store_contract` — 46 ผ่าน
- `cargo test -p mylist-core --test schema_fixture` — 1 ผ่าน
- `python3 tools/test_mylist_schemas.py` — 6 ผ่าน
- `cargo test --workspace` ผ่าน
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` ผ่าน
- `cargo test --workspace --doc` ผ่าน; doctests ที่ถูก ignore ยังคงเป็นรายการเดิมของ repository
- ไม่มี conflict markers ใน source ที่เปลี่ยน
- changed Rust lines ไม่มี `unsafe`

ผลล่าสุดจาก GitHub หลัง push รอบก่อน: PR #69 เปิดอยู่และยังไม่ merge; Cubic review `6143698394` ถูกตรวจและแก้ตาม findings แล้ว โดยมี self-link และ Unicode regression เพิ่มเติมจากการตรวจ diff จริง

Decision ของ repository สำหรับ commit message: Conventional Commits เป็นคำแนะนำเท่านั้น ไม่ใช่ merge gate และจะไม่ rewrite history ของ PR เดิมเพื่อแก้รูปแบบข้อความ. ดังนั้น `commit-lint` ที่ตรวจ commit เก่าย้อนหลังจึงถูกถอดออกโดยตั้งใจ; failure เดิมเป็นข้อจำกัดของ workflow จากแพลตฟอร์ม ไม่ใช่ปัญหาของ DocumentStore และไม่ควรสร้างงาน CI เพิ่มเพื่อบังคับตาม failure นี้

## Gate status

เปิด PR #69 เพื่อ review บน GitHub แล้วและ push review fixes แล้ว แต่ยังไม่ merge เข้า `main` และยังไม่อนุมัติให้เริ่ม PropertyResolver จนกว่า PR จะผ่าน human review, checks ที่เกี่ยวข้อง และตรวจ public contract ของ `DocumentStore` ใน integration branch. Decision เรื่อง commit-lint ถูกปิดแล้ว; human review/merge ยังเป็น gate แยกต่างหาก

ข้อจำกัดที่บันทึกไว้: บน platform ที่ไม่ใช่ Unix ไม่มี directory fsync จึงรับประกัน atomic namespace semantics แต่ไม่อ้าง crash durability ของ directory entry

## Next checkpoint

หลัง PR ผ่าน review ให้แตก `feat/mylist-property-system` จาก commit ที่ผ่าน gate และเพิ่ม `property_contract` โดยให้ formula owner เดียวคือ `bl1z`

Related notes: [[index]], [[../architecture/BRANCH-INTEGRATION-WORKFLOW]], [[../architecture/CODEBASE-DESIGN]], [[../specs/SPEC-document-store]]
