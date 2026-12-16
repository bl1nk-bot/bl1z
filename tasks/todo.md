# Task list: mylist schema and engine

- [x] Review and approve `docs/adr/0002-schema-authority.md`
- [x] Review and approve `docs/architecture/CONTRADICTION-MATRIX.md`
- [x] Verify Draft 7 schemas and canonical/legacy fixtures before parser implementation
- [x] Review and approve `docs/specs/mylist-capability-map.md`
- [x] Review and approve `docs/specs/SPEC-document-store.md`
- [ ] Review and approve `docs/specs/SPEC-property-system.md`
- [ ] Review and approve `docs/specs/SPEC-query-engine.md`
- [x] Implement document-store contracts with failing tests first
- [ ] Implement property-system contracts with failing tests first
- [ ] Implement query-engine and ZIP search compatibility fixtures
- [ ] Implement Base YAML parser/normalizer and ViewDefinition validation
- [ ] Implement shared projections including Kanban and dashboard widgets
- [ ] Wire GPUI renderer only after core gates pass
- [x] Run workspace verification and update the living specs

## Checkpoint 2026-12-02

- [x] DocumentStore implementation integrated on `feat/mylist-document-store`
- [x] Migration contract added and verified
- [x] Parallel agent worktrees reviewed and merged; cleanup หลังยืนยัน push
- [x] Full workspace verification passed after Cubic review fixes (`3fc930d`)
- [x] GitHub PR #69 updated with Cubic review fixes through head `3fc930d`
- [x] Cubic review `6143698394` findings inspected, regression-tested, fixed, and pushed
- [x] Record repository decision: commit-lint is not a merge gate; do not rewrite existing PR history for old commit messages
- [ ] Human review and merge of the GitHub PR
- [ ] Review public DocumentStore contract before branching `feat/mylist-property-system`

## Next iteration

- [ ] ลง asset ชุดใหญ่สำหรับระบบแสดงผล: emoji และ Fluent icons; ยังไม่เริ่มในงานนี้ ([issue #98](https://github.com/bl1nk-bot/bl1z/issues/98), [issue #99](https://github.com/bl1nk-bot/bl1z/issues/99))
- [ ] ทำ code review รอบถัดไปของ automatic metadata และ link display policy ก่อนต่อ view renderer ([issue #101](https://github.com/bl1nk-bot/bl1z/issues/101))
