# Spec: property-system

## Objective

กำหนด Property เป็นข้อมูลที่ Document และ Query ใช้ร่วมกัน โดยแยกค่าที่เก็บใน Frontmatter ออกจากค่าที่คำนวณหรือมาจาก filename/link และเปิดทางให้เพิ่ม property type โดยไม่เปลี่ยน Document storage หลัก

## Property value types

| Type | รูปแบบค่า | ตัวอย่าง | ใช้ใน |
|---|---|---|---|
| null | ไม่มีค่า | `null` | missing/empty |
| text | string | `status: draft` | search/filter/display |
| number | integer/float | `priority: 2` | compare/sort/aggregate |
| boolean | true/false | `done: false` | filter/formula |
| date | ISO date | `due: 2026-12-02` | compare/group |
| datetime | ISO timestamp | `updated: ...` | sort/filter |
| duration | numeric + unit | `2h` | arithmetic/display |
| list | ordered values | `tags: [rust, ui]` | contains/filter |
| link | target + display | `related: [[notes/a.md]]` | backlinks/query |
| select | option id เดียว | `status: todo` | filter/sort/group/Kanban |
| multi_select | option id หลายค่า | `tags: [rust, ui]` | contains/filter/group |
| formula | expression + result type | `overdue = due < today()` | computed property |
| rollup | aggregate over links | `count(related)` | computed/aggregate |

`formula` และ `rollup` เป็น property definitions ที่คำนวณผล ไม่ใช่ Frontmatter value ที่เขียนกลับโดยอัตโนมัติ ส่วน `select` และ `multi_select` เป็นชนิดของ stored property ที่ค่าใน Frontmatter อ้าง option ด้วย `id`

## Select option contract

`select` เก็บ option เดียว ส่วน `multi_select` เก็บ list ของ option ids โดยทั้งสองชนิดใช้ option declaration รูปแบบเดียวกัน:

```yaml
status:
  type: select
  display_name: สถานะ
  options:
    - id: todo
      label: ต้องทำ
      color: gray
      position: 0
    - id: doing
      label: กำลังทำ
      color: blue
      position: 1
    - id: done
      label: เสร็จแล้ว
      color: green
      position: 2
```

`id` เป็น identity ที่ stable สำหรับ filter/query/migration; `label` เป็นข้อความแสดงผลและเปลี่ยนภาษาได้; `color` เป็น presentation hint; `position` เป็นลำดับเริ่มต้นของ option เมื่อมีค่าเท่ากันหรือเมื่อสร้าง column อัตโนมัติ. ห้ามใช้ label เป็น identity และห้ามให้ renderer เปลี่ยนค่าที่เก็บโดยตรง

Kanban ไม่ใช่ Property type. Kanban คือ `ViewDefinition.kind: kanban` แบบ board view และโดยทั่วไปใช้ `group_by.property` อ้าง `select` หรือ `multi_select` เพื่อสร้าง board columns จาก option values. `select` กำหนดค่า/ตัวเลือกของข้อมูล ส่วน Kanban กำหนดวิธีจัดกลุ่มและแสดงข้อมูล. ถ้าไม่มีค่าให้เก็บแถวไว้ใน `(empty)` ตาม view contract

## Property sources

```text
StoredProperty   ← Frontmatter
FileProperty     ← path/filename/filesystem metadata
LinkProperty     ← parsed Markdown links/frontmatter links
FormulaProperty  ← Query + formula runtime
RollupProperty   ← linked Dataset + aggregate
```

## Base property declaration

```yaml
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
  overdue:
    type: formula
    expression: 'status != "done" && due < today()'
    result_type: boolean
  related:
    type: link
    target: document
    multiple: true
```

Property declaration เป็น schema/display/query hint. ค่าจริงของ stored property ยังอยู่ใน Frontmatter ของแต่ละ Document; option declaration อยู่ใน Base และใช้ตรวจ/แสดงค่า ไม่ใช่การย้ายค่าออกจาก Document

## Resolver contract

```text
resolve(document, property_name, context) -> ResolvedProperty

ResolvedProperty {
  name: String,
  value: PropertyValue,
  source: stored | file | link | formula | rollup,
  type: PropertyType,
  error: optional EvaluationError,
}
```

สำหรับ `select` resolver ต้องคืน typed value ที่รักษา option `id` และให้ display layer resolve label/color จาก declaration. สำหรับ `multi_select` ต้องรักษาลำดับหรือ canonical ordering ตาม contract ของ property. unknown property คืน `null` หรือ typed error ตาม query mode ที่เรียกใช้; ต้องไม่ panic และต้องบอก source เมื่อแสดงผลเพื่อวิเคราะห์ปัญหาได้

## Compatibility

- `PropValue::Str/Num/Bool/List/Null` map เป็น text/number/boolean/list/null ก่อน normalize ตาม declaration ของ Base
- `file.name`, `file.basename`, `file.folder`, `file.tags`, `kind`, `done`, `starred`, `category`, `mins`, `exp` ต้องคงชื่ออ่านได้จาก dashboard เดิม
- `formula.*` จาก ZIP normalize เป็น FormulaProperty แต่ไม่บันทึกผลลง `Doc`
- link เดิมของ mylist map เป็น LinkProperty และใช้ใน query ได้
- legacy `displayName` normalize เป็น `display_name`
- legacy `type: kanban` และ `type: board` normalize เป็น view kind `kanban`; ไม่ normalize เป็น property type

## Schema authority

รูปแบบ JSON/YAML ของ property declaration ตรวจด้วย `schemas/mylist-property.schema.json` ซึ่งเป็น JSON Schema Draft 7. Schema นี้กำหนด `select`/`multi_select` options แต่ไม่กำหนด rows ของ Document; Document state ยังอยู่ใน Markdown/Frontmatter ตาม `SPEC-document-store.md`

## Success criteria

- property resolver คืนค่า typed และระบุ source
- `select` และ `multi_select` ตรวจ option identity ได้โดยไม่ผูกกับ label
- Kanban group ตาม select/multi_select option ได้ และไม่ถูกตีความเป็น property type
- formula property ใช้เป็น column/filter/sort/group/widget input ได้
- computed property ไม่ถูกเขียนกลับ Frontmatter
- เพิ่ม type ใหม่ได้โดยไม่เพิ่ม field ใน Document ทุกครั้ง
- conversion จาก legacy `PropValue` มี regression tests
