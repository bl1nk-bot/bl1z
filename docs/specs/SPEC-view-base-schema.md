# Spec: Base YAML, ViewDefinition และ view kinds

> **Legacy (ดู ADR 0002):** สคีมาในเอกสารนี้เป็น dialect เดิมของ repo
> ไม่ตรงกับ Obsidian Bases และห้ามใช้กับไฟล์ `.base` ใหม่ — คีย์ของ `.base`
> ยึดตาม <https://obsidian.md/help/bases/syntax>

## Objective

กำหนด schema ที่ทำให้ Base/YAML เป็นโครงสร้างของ Dataset, Query และ View โดยไม่เก็บ Document state และทำให้เพิ่ม property type, view type และ widget ได้โดยไม่เปลี่ยน persistence ของเอกสาร

## Canonical file

ไฟล์ canonical คือ `<vault>/.mylist/bases/<base-id>.base.yaml`. ชื่อไฟล์เป็น identity ของ Base; field `name` เป็น label ที่แก้ได้ ไม่บังคับให้ตรงชื่อไฟล์

ไฟล์เดิม `<vault>/dashboard.yaml` อ่านได้เป็น legacy input และ normalize เป็น schema นี้ โดยไม่เขียนทับจนกว่าจะมี explicit migration

## Canonical schema

```yaml
version: 1
id: project-overview
name: ภาพรวมโปรเจกต์
source:
  include: ["notes/**/*.md"]
  exclude: ["archive/**", ".mylist/**"]

properties:
  status:
    type: select
    display_name: สถานะ
    options:
      - {id: todo, label: ต้องทำ, color: gray, position: 0}
      - {id: done, label: เสร็จแล้ว, color: green, position: 1}
  priority:
    type: number
    display_name: ความสำคัญ
  tag_count:
    type: formula
    expression: 'len(file.tags)'
    result_type: number

query:
  search:
    mode: hybrid
    fields: [file.name, body, file.tags]
  filter: 'status != "archived"'
  sort:
    - property: priority
      direction: desc

views:
  - id: all-items
    name: ทั้งหมด
    kind: table
    columns: [file.name, status, priority, tag_count]
    query:
      limit: 30

  - id: by-status
    name: ตามสถานะ
    kind: kanban
    group_by:
      property: status
      direction: asc
      empty_column: true
    card:
      title: file.name
      properties: [priority, file.tags]

  - id: summary
    name: สรุป
    kind: dashboard
    widgets:
      - id: active-count
        kind: count
        query:
          filter: 'status == "active"'
      - id: status-chart
        kind: chart
        query:
          group_by: [{property: status, direction: asc}]
        value: count
```

## Schema rules

`version`, `id`, `source`, `properties`, `query` และ `views` เป็น top-level fields. `views[].kind` เป็น extensible concept ใน domain แต่ canonical Draft 7 schemaจะ validate built-in kinds ได้แก่ `table`, `list`, `card`, `kanban`, `dashboard`; extension kind ต้องผ่าน extension schema/version ที่กำหนดภายหลัง ไม่แก้ Document storage

`select`/`multi_select` เป็น property type ใน `properties`. `kanban` เป็น board-style view ใน `views`; `board` เป็น legacy input alias เท่านั้น. `card` เป็น card view ของแต่ละ row และ `cards` เป็น legacy aliasของ `card`, ไม่ใช่ Kanban

`columns` อ้าง property names เท่านั้น. `query` ของ view merge กับ base query แบบ deterministic โดย view override เฉพาะ field ที่ระบุ. `widgets[].query` ใช้ Query เดียวกับ view อื่นและคืน aggregate/projection

Dashboard ไม่เก็บ rows/items จริง. Kanban ไม่เก็บ column state ที่คำนวณแล้วใน YAML; `group_by` คำนวณจาก property ของ Dataset. ถ้า group property เป็น `select` ให้สร้าง columns จาก option order และนำ group values ที่พบแต่ไม่มี option declaration ต่อท้ายด้วย stable ordering. ถ้า `empty_column` เป็นจริงให้แสดง column `(empty)`; ถ้าเป็นเท็จให้เก็บ rows ที่ไม่มีค่าไว้ใน diagnostics/overflow ตาม renderer contract แต่ห้ามทิ้ง row เงียบ ๆ

## Legacy normalization

| Legacy | Canonical |
|---|---|
| `properties.*.displayName` | `display_name` |
| `formulas.name` | `properties.name.type=formula` |
| `filters` | `query.filter` |
| `views[].type` | `views[].kind` |
| `type: board` | `kind: kanban` |
| `type: kanban` | `kind: kanban` |
| `type: cards` หรือ `kind: cards` | `kind: card` |
| `groupBy.property/direction` | `group_by.property/direction` |
| `order` | `query.sort` |
| `limit` | `query.limit` |

parser ต้องรับ camelCase/legacy fieldsเพื่อ compatibility แต่ writer ใช้ canonical snake_case และ canonical kind names

## View projection contracts

| View kind | ต้องการ projection | layout owner |
|---|---|---|
| table | ordered rows + fields + columns | app renderer |
| list | ordered rows + title + summary | app renderer |
| card | rows + title + selected properties | app renderer |
| kanban | ordered board columns + ordered rows per column | app renderer |
| dashboard | widget projections + diagnostics | app renderer |

## Kanban contract

Kanban เป็น view บน QueryResult เดียวกัน ไม่ใช่ Dataset ใหม่และไม่ใช่ Property type. `group_by.property` ต้องอ้าง property ที่ resolver ได้; ในกรณี board ทั่วไปควรเป็น `select` หรือ `multi_select`. สำหรับ `select` หนึ่ง row อยู่หนึ่ง column; สำหรับ `multi_select` row อาจปรากฏในหลาย columns ตาม semantics ที่ประกาศไว้ และต้องไม่ถูกนับซ้ำใน aggregate โดยไม่ระบุ policy

Column order ใช้ option `position` ของ select declaration ก่อน ตามด้วย group values ที่พบแต่ไม่มี declaration แล้ว tie-break ด้วย stable string. `direction` มีผลกับกลุ่มที่ไม่ได้กำหนด option position. ค่า missing ใช้ `(empty)` ตาม `empty_column`. การ์ดใช้ `card.properties`; title fallback เป็น `title` เมื่อมีค่า จากนั้น `file.name` และสุดท้าย `path`. Rows ในแต่ละ column ต้องรักษา query sort และใช้ path เป็น deterministic tie-break

## Validation

strict validation ต้องรายงาน path ของ field ที่ผิด เช่น `views[1].group_by.property`. unknown property ใน columns เป็น diagnostic; unknown view kind parse ได้เป็น extension kind เมื่อ compatibility mode เปิด แต่ renderer ต้องแสดง unsupported state แทน panic. `type: board` และ `type: cards` รับได้เฉพาะ input legacy และ writer ห้ามสร้าง alias เหล่านี้

## Schema authority

รูปแบบ Base/ViewDefinition ตรวจด้วย `schemas/mylist-base.schema.json` และอ้าง property/query schemas ใน `schemas/`. JSON Schema เป็น validation contract; YAML เป็น authoring format ที่ normalize เป็น data model เดียวกัน. Base schema ไม่เก็บ Document rows หรือ Frontmatter values

## Success criteria

- canonical Base YAML parse/serialize แบบ deterministic
- legacy `dashboard.yaml` ของ ZIP normalize ได้ครบ 5 views เดิม
- `type: kanban` และ `type: board` ให้ผลเป็น board view เดียวกัน; `type: cards` ให้ผลเป็น card view
- select options สร้าง Kanban columns ได้ตาม identity/order โดยไม่ใช้ label เป็น key
- view เปลี่ยน columns/filter/sort/group ได้โดยไม่แก้ Markdown
- dashboard widgets และ kanban ใช้ Query/Property semantics เดียวกับ table/list
- เพิ่ม view kind/property type ได้โดยไม่แก้ Document schema
- malformed YAML และ invalid references ให้ diagnostics ที่อ่านเข้าใจได้
