# Domain Glossary: mylist workspace

เอกสารนี้เป็น vocabulary กลางของระบบจัดการเอกสารและข้อมูลใน vault

## Document
เอกสารหนึ่งหน่วยใน vault ประกอบด้วย `path`, `filename`, Markdown body, Frontmatter และ links. Document เป็นข้อมูลต้นทางของทุก view และ query ไม่รู้จัก renderer

## Item
คำเรียกเชิง UI ของ Document หนึ่งรายการ/หนึ่งแถว ห้ามสร้างโมเดล Item แยกจาก Document ถ้าไม่มี semantics เพิ่มเติม

## Filename
ชื่อไฟล์จริงของ Document ใช้เป็น property ที่อ่านได้ เช่น `file.name`, `file.basename`, `file.ext`, `file.folder`. Frontmatter `title` เป็น optional property ไม่ใช่สิ่งที่ต้องเขียนซ้ำลงไฟล์

## Frontmatter
ส่วน metadata ของ Markdown ที่เก็บ stored properties ของ Document

## Property
ค่าที่อ่านได้จาก Document แบ่งเป็น stored property จาก Frontmatter, file property จาก path/filename, link property และ computed property จากสูตร

## Property type

ชนิดของ Property เช่น text, number, boolean, date, list, link, `select`, `multi_select`, formula, rollup และชนิดที่จะเพิ่มภายหลัง. `select` เก็บ option เดียว ส่วน `multi_select` เก็บหลาย option; ทั้งคู่ไม่ใช่ View

## Select option

ตัวเลือกของ Property type `select` หรือ `multi_select` ที่มี `id` เป็น identity, `label` เป็นข้อความแสดงผล, `color` เป็น presentation hint และ `position` เป็นลำดับ. Query ต้องอ้าง `id` ไม่ใช้ label เป็น identity

## Dataset
ชุดของ Documents ที่ Query และ ViewDefinition ใช้อ้างอิงร่วมกัน อาจมาจาก vault ทั้งหมด, collection หรือ source ที่กำหนดใน YAML

## Query
กลไกกลางที่อ่าน Dataset และ Property เพื่อทำ search, filter, formula evaluation, computed property, sort, group, limit และ aggregate. Query ไม่รู้จัก GPUI หรือ layout

## Computed property
Property ที่คำนวณจาก Document properties และ Query/formula semantics โดยไม่ต้องเขียนค่ากลับลง Frontmatter

## ViewDefinition
รายการใน `views:` ของ Base file ที่กำหนดวิธีนำเสนอ Dataset เช่น type, order (คอลัมน์), sort, groupBy, limit และ filters ระดับ view. ViewDefinition ไม่เป็นเจ้าของ Document หรือ Property

## Base file
ไฟล์ YAML นามสกุล `.base` ตาม syntax ของ Obsidian Bases: top-level `filters`, `formulas`, `properties`, `summaries`, `views`. แต่ละ view มี `type`, `name`, `limit`, `filters`, `groupBy`, `order`, `sort`, `summaries` — คอลัมน์ของตารางคือรายการใน `order` ส่วน `properties` เก็บแค่ displayName. Base file เป็น declarative spec ไม่ใช่ data store และไม่ผูกกับ renderer ตัวใดตัวหนึ่ง

## View

การนำเสนอ Dataset ผ่าน ViewDefinition เช่น table, list, card, kanban หรือ dashboard

## Kanban

View kind แบบ board ที่จัด rows เป็น columns ด้วย `group_by`. โดยทั่วไปอ้าง `select` หรือ `multi_select` property เพื่อใช้ option เป็น column. `kanban` ไม่ใช่ Property type; `board` เป็นชื่อ alias ที่รับจาก legacy input แล้ว normalize เป็น `kanban`

## Card view

View ที่แสดง row เป็นการ์ดพร้อม title และ properties ที่เลือก. `card` ไม่ใช่ Kanban และ `cards` เป็น legacy alias ที่ normalize เป็น `card`

## Dashboard
View composition ที่ประกอบด้วย query และ widget/view definitions หลายรายการ Dashboard ไม่ใช่ data store และไม่ใช่เจ้าของ formula evaluator

## Projection
ผลลัพธ์ typed จาก Query ที่พอให้ renderer แสดงผล เช่น rows, fields, groups, aggregates และ widget values

## Renderer
โค้ดใน `apps/bl1z-app` ที่แปลง Projection เป็น UI/GPUI. Renderer ไม่อ่าน vault และไม่ประเมินสูตรเอง

## Link
ความสัมพันธ์จาก Document หนึ่งไปยังอีก Document หรือ path. Link เดิมของ mylist ต้องรักษา semantics และนำไปใช้เป็น property/query ได้

## Vault
พื้นที่เก็บ Documents, Frontmatter, ViewDefinition YAML และ metadata. Persistence เป็น adapter ของ domain ไม่ใช่เจ้าของ View
