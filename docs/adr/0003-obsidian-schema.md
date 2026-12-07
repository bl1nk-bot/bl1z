# ADR 0003 — `.base` ใช้สคีมาของ Obsidian ตามต้นฉบับ

## สถานะ
Accepted (2026-12-06)

## บริบท

 repo เคยมี `schemas/mylist-*.schema.json` ซึ่งนิยาม `.base` แบบของเราเอง
(`version`, `id`, `source.include/exclude`, `properties.<name>.type|options`,
`query.filter|sort`, `views[].kind|columns|query|card|widgets`) ขณะที่ไฟล์
`.base` ที่ผู้ใช้มีอยู่มาจาก Obsidian Bases ซึ่งใช้คีย์ชุดอื่น
(`filters`, `formulas`, `properties.<name>.displayName`, `summaries`,
`views[].type|order|sort|groupBy|limit`)

สองสคีมานิยาม concept เดียวกัน (Base file / ViewDefinition) คนละหน้าตา —
ไฟล์ของ Obsidian เปิดกับสคีมาเราไม่ได้ และการมีสองโมเดลทำให้เกิด drift

## การตัดสินใจ

1. **คีย์ของ `.base` ต้องตรงกับ Obsidian Bases** — ชื่อคีย์ ตำแหน่ง และ casing
   ใช้ตามสเปก Obsidian: <https://obsidian.md/help/bases/syntax>
2. **ไม่มีคีย์เสริมของเรา** ในไฟล์ `.base` เว้นแต่จะตัดสินใจเป็นรายคีย์
   (ต้องมีเหตุผลว่าคุ้มและบันทึกไว้) — `BaseFile`, `GroupBy`, `Sort`,
   `PropertyConfig` จึงใช้ `deny_unknown_fields` และรายงาน error เมื่อเจอคีย์นอกสเปก
   แทนที่จะเงียบ
   - **ข้อยกเว้นที่ตัดสินใจแล้ว:** ใน `views[]` คีย์เสริมถูกเก็บไว้ใน
     `View::extra` (flatten) เพราะ Obsidian อนุญาตให้ view type ของ plugin
     มี key ของตัวเอง — เราเก็บโดยไม่ตีความ และยัง reject คีย์นอกสเปกใน
     `groupBy`/`sort` และระดับไฟล์
3. ค่า/ข้อมูลส่วนเกิน (ปริมาณ, จำนวน view, จำนวน property) ไม่จำกัด —
   ข้อจำกัดอยู่ที่ "ชื่อคีย์" ไม่ใช่ปริมาณ
4. สคีมา legacy (`schemas/mylist-*.schema.json`, `docs/specs/SPEC-view-base-schema.md`,
   `tools/test_mylist_schemas.py`) **ถูกลบออกจาก tree** — ประวัติอยู่ใน git;
   ไม่เก็บโมเดลเก่าไว้ให้สับสน
5. Semantics ที่รันได้เป็น subset ก่อน (table, `order`, `sort`, `limit`;
   `groupBy` เป็น schema ที่ parse ได้แต่ deferred ใน renderer; filter/formula
   ที่ map ลง `bl1z` ได้) — ตัวที่ยังไม่รองรับ
   ต้องรายงานว่า unsupported ไม่เดาเงียบ ๆ

## ผลที่ตามมา

- `crates/base-view::obsidian` เป็น parser หลัก (`BaseFile`, `View`, `GroupBy`,
  `Sort`, `PropertyConfig`) พร้อม `deny_unknown_fields`
- ต้องมีชั้น map expression ของ Obsidian → `bl1z` (ฟังก์ชันที่ไม่มี = unsupported)
- CI ไม่มี step schema แยกแล้ว (Buildkite เหลือ fmt/clippy + tests)
