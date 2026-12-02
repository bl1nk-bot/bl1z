# Branch และ integration workflow ของ Mylist

งาน Mylist จะไม่รวมทุก subsystem ลง branch เดียวจนกว่าจะเสร็จ แต่จะแยกเป็น branch ต่อ phase โดย branch ถัดไปแตกจาก branch ที่ผ่าน verification แล้ว และ merge กลับตามลำดับ dependency

## Branch chain

```text
feature/mylist-desktop
  └── refactor/mylist-workspace-layout
        └── feat/mylist-document-store
              └── feat/mylist-property-system
                    └── feat/mylist-query-engine
                          └── feat/mylist-view-schema
                                └── feat/mylist-projection
                                      └── feat/mylist-app-renderer
```

`feature/mylist-desktop` เป็น integration branch ของงานนี้ ส่วน `refactor/mylist-workspace-layout` เป็น branch ปัจจุบันสำหรับจัดโครงสร้างเท่านั้น. Branch ถัดไปต้องแตกจาก commit ที่ผ่าน gate ของ branch ก่อนหน้า ไม่แตกจาก `main` โดยตรง เพื่อให้ dependency ที่ตรวจแล้วต่อเนื่องกัน

## ขอบเขตแต่ละ branch

| Branch | ขอบเขต | ห้ามทำใน branch นี้ | Gate ก่อน merge |
|---|---|---|---|
| `refactor/mylist-workspace-layout` | เพิ่ม `apps/mylist` และ `crates/mylist-core`; ปรับ workspace membership | ห้ามย้าย business logic หรือใส่ GPUI ใน core | `cargo test --workspace`, app smoke test, ตรวจ dependency graph |
| `feat/mylist-document-store` | Document, Markdown/Frontmatter, filesystem adapter และ Dataset input | ห้ามทำ Property resolver หรือ renderer | document-store และ migration contract tests |
| `feat/mylist-property-system` | PropertyValue/type/resolver รวม select/multi_select | ห้ามสร้าง evaluator ใหม่ | property contract + legacy mapping tests |
| `feat/mylist-query-engine` | search/filter/formula/sort/group/aggregate ผ่าน owner เดิม | ห้ามให้ view รู้จัก GPUI | query/search/formula parity tests |
| `feat/mylist-view-schema` | Draft 7 validation, YAML normalize, aliases `board`/`cards` | ห้ามเก็บ Document rows ใน YAML | base schema and legacy normalization tests |
| `feat/mylist-projection` | table/list/card/kanban/dashboard projections | ห้ามวาง renderer/UI ใน crate | projection contract tests |
| `feat/mylist-app-renderer` | GPUI lifecycle, input, themes, renderer และ app wiring | ห้ามย้าย domain semanticsกลับเข้า app | app smoke/build/manual preview |

## กติกา integration

ทุก branch ต้องมี commit ขนาดเล็กตาม concern เดียว, test ต้องเขียนก่อน implementation สำหรับ behavior ใหม่, และต้องรัน verification ของ branch ปัจจุบันรวมกับ baseline ก่อน merge. ห้าม merge branch ที่มี failing test แล้วหวังให้ branch ถัดไปแก้ทีหลัง

การย้าย `base-view` และ `markdown-editor` จะทำหลังมีผู้ใช้จริงของ `mylist-core` ใน branch ที่เกี่ยวข้องแล้วเท่านั้น. ระหว่าง migration ให้ถือเป็น legacy compatibility crates และห้ามคัดลอก `ViewKind`, evaluator หรือ property model เข้า core/app เป็นชุดที่สอง

## Code review ที่ต้องทำซ้ำทุก phase

ก่อนเริ่ม phase ถัดไป reviewer ต้องตรวจ ownership, dependency direction, public contract, test surface, compatibility behavior และสิ่งที่ถูกทิ้งไว้ใน legacy crate. ผล review ต้องถูกบันทึกใน commit/PR ของ phase ถัดไป ไม่ใช่ตรวจเฉพาะตอนเปิด app เสร็จ
