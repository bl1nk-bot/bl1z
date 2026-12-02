# Capability Map: mylist document workspace

เอกสารนี้แยกขอบเขตที่ทดสอบและส่งมอบได้อย่างอิสระ ก่อนเขียน implementation spec

| Module id | ความรับผิดชอบ | Depends on |
|---|---|---|
| document-store | อ่าน/เขียน Markdown, filename, Frontmatter, links และ Dataset | — |
| property-system | PropertyValue, property type, stored/file/link/computed property | document-store |
| query-engine | search, filter, formula, computed property, sort, group, limit, aggregate | property-system |
| view-schema | Base YAML, ViewDefinition, view kind, widget definition และ compatibility parser | query-engine |
| projection | แปลง QueryResult เป็น row/group/widget projection ที่ renderer ใช้ | query-engine, view-schema |
| app-renderer | GPUI renderer ของ table/list/card/kanban/dashboard และ mutation commands | projection, document-store |

Build order: `document-store → property-system → query-engine → view-schema → projection → app-renderer`

## Rules

`document-store`, `property-system`, `query-engine`, `view-schema` และ `projection` อยู่ใน `crates/mylist-core` โดยไม่มี GPUI. `app-renderer` อยู่ใน `apps/mylist` และไม่อ่านไฟล์หรือประเมินสูตรเอง. `base-view` และ `markdown-editor` เป็น legacy compatibility crates ระหว่าง migration ไม่ใช่ที่อยู่ของ feature ใหม่

สูตรใช้ runtime owner เดิมของ `bl1z`; search behavior เดิมจาก ZIP เป็น compatibility fixture ของ `query-engine` ไม่ใช่ permission ให้สร้าง evaluator ชุดใหม่

## Phase gates

- Gate A: map นี้และ dependency direction ผ่าน review
- Gate B: module specs ระบุ success criteria และ contract ครบ
- Gate C: tasks มี tests/verification ก่อน implementation
- Gate D: implementation เริ่มทีละ module ตาม build order
