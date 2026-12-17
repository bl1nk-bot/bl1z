# ADR-0002: แยก schema ของ plugin ออกจาก schema ของ Mylist workspace

- สถานะ: Superseded by ADR-0003 (Obsidian `.base` เป็น canonical; `schemas/` ถูกถอดออก)
- วันที่: 2026-12-02
- ขอบเขต: `bl1z` plugin ecosystem และ `mylist` desktop workspace

## Context

รีโพมี `crates/bl1z/proto/bl1z_plugin.proto` อยู่จริง แต่ไฟล์นี้กำหนดเฉพาะสัญญาของ plugin ecosystem ได้แก่ `Plugin`, `PluginStoreState`, `PluginEntry` และ `ScriptCall` เท่านั้น ตัว proto ระบุเองว่า engine ใช้ JSON wire format โดยตรง และไม่ได้กำหนด Document, Frontmatter, Property, Dataset, Query, Base หรือ ViewDefinition

แผนงานเดิม (ลบแล้ว) ที่ระบุว่า schema JSON สามชุด (`manifest`, `store`, `protocol`) generate จาก proto จึงหมายถึง schema ของ plugin ใน Phase 16 ไม่ใช่ schema ของ Mylist workspace ปัจจุบันไม่พบ generated schema JSON เหล่านั้นใน working tree และไม่ควรตีความข้อความนี้ว่า proto เดิมเป็น domain schema ของ desktop app

Mylist ต้องมี schema กลางสำหรับ Base/ViewDefinition, Property และ Query เพื่อให้ YAML ใน vault validate ได้ และเพื่อให้เพิ่ม property type/view kind ได้โดยไม่เปลี่ยน Document storage

## Decision

1. `crates/bl1z/proto/bl1z_plugin.proto` เป็น **canonical source of truth เฉพาะ plugin contracts**:
   - plugin manifest
   - plugin store state
   - plugin script wire protocol
2. ห้ามเพิ่ม Document/Property/Query/ViewDefinition ของ Mylist ลงใน `bl1z_plugin.proto` เพียงเพื่อ reuse รูปแบบไฟล์ เพราะจะทำให้ ownership ของ plugin runtime กับ workspace domain ปะปนกัน
3. Mylist ใช้ **JSON Schema Draft 7 เป็น canonical validation schema ของ domain/config** โดยเก็บ schema ใน `schemas/` และใช้กับ data model ที่ serialize เป็น JSON หรือ YAML:
   - `schemas/mylist-base.schema.json`
   - `schemas/mylist-property.schema.json`
   - `schemas/mylist-query.schema.json`
4. YAML เป็นรูปแบบที่ผู้ใช้แก้ไขสำหรับ Base/ViewDefinition และเป็นการแทนค่าเดียวกับ instance ที่ JSON Schema ตรวจสอบได้ ไม่ใช่ source of truth เพิ่มอีกชุด
5. Markdown Document และ Frontmatter เป็น source of truth ของเอกสาร/ค่าที่เก็บจริง ส่วน JSON Schema ตรวจเฉพาะรูปแบบของ Base, Property declaration และ Query config ไม่ตรวจและไม่ย้าย Document state
6. Generated plugin schemas ถ้าจะนำกลับมาในภายหลัง ต้องมี generator command ที่ระบุชัดและห้ามแก้ generated output ด้วยมือ; กฎนี้ไม่ทำให้ plugin schema กลายเป็น Mylist domain schema
7. `jsonbin` ไม่เป็น source of truth ของ schema/config ในระยะนี้ เพราะระบบกำหนดเป็น offline-first vault และ canonical files อยู่ในรีโพ/ไฟล์ระบบเพื่อให้ version control, migration และ validation ทำซ้ำได้

## Domain vocabulary ที่ล็อก

- `select` และ `multi_select` = **Property type** ที่มี option identity, label และสีที่เลือกได้
- `kanban` = **View kind แบบ board** ที่จัดกลุ่ม rows เป็น columns
- `board` = legacy alias ที่อ่านได้และ normalize เป็น `kanban`
- `card` = card view ของ row; `cards` = legacy alias ของ `card`
- Kanban ใช้ `group_by` อ้างถึง `select`/`multi_select` property เป็นค่าเริ่มต้น แต่ contract ยังเปิดให้ group property ชนิดอื่นได้เมื่อ resolver ให้ค่าเป็นกลุ่มได้
- Kanban ไม่สร้าง property ชนิดใหม่และไม่เก็บ rows/columns ที่คำนวณแล้วไว้ใน YAML

## Consequences

- ผู้ดูแล plugin อ่าน proto และเอกสาร plugin เดิมต่อได้โดยไม่ต้องเปลี่ยน contract
- ผู้ดูแล Mylist มี schema ที่ validate ได้และ review diff ได้โดยไม่ต้องใช้ protoc
- ต้องมี compatibility normalizer จาก `dashboard.yaml` ของ ZIP: `type: board` → `kind: kanban`, `type: cards` → `kind: card`, `groupBy` → `group_by`, `displayName` → `display_name`
- ต้องเพิ่ม contract tests สำหรับ schema examples ก่อนเริ่ม implementation ของ parser/normalizer
- ห้ามสร้าง schema JSON อีกชุดที่มี Document/Property/Query semantics ซ้ำกับ `schemas/`

## Rejected alternatives

- ใช้ `bl1z_plugin.proto` เป็น schema หลักของ Mylist: ขอบเขตไม่ตรงและไม่มี message ที่จำเป็น
- สร้าง proto domain ใหม่ทันที: เพิ่ม IDL และ codegen ทั้งที่ consumer ปัจจุบันเป็น local YAML และยังไม่มี round-trip/codegen requirement
- ให้ `jsonbin` เป็น source of truth: ขัดกับ offline-first vault, local migration และ reproducible checkout
- ใช้ JSON Schema ที่ generate จาก proto โดยไม่มี generator/round-trip proof: ทำให้ ownership และการตรวจความถูกต้องไม่ชัด
