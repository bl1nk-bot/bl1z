# Domain Docs

วิธีที่ engineering skills อ่าน domain docs ของ repo นี้

## Before exploring, read these

- **`docs/GLOSSARY.md`** — vocabulary ของ repo (single-context)
- **`docs/adr/`** — ADR ที่เกี่ยวกับพื้นที่ที่จะแก้

ถ้าไฟล์ไม่มี ให้เงียบไว้ ไม่ต้องเตือนหรือสร้างล่วงหน้า (`/domain-modeling` สร้างเมื่อจำเป็นจริง)

## File structure

Single-context:

```
/
├── docs/
│   ├── GLOSSARY.md
│   └── adr/
│       ├── 0001-document-property-query-view.md
│       └── 0002-schema-authority.md
└── apps/ · crates/
```

## Use the glossary's vocabulary

ชื่อ concept ใน issue/refactor/test ต้องตรงกับ `docs/GLOSSARY.md`; ถ้ายังไม่มีคำนั้น ให้ถือเป็นสัญญาณว่าอาจประดิษฐ์ภาษาใหม่ หรือเป็นช่องว่างให้ `/domain-modeling`

## Flag ADR conflicts

ถ้าขัดกับ ADR ที่มีอยู่ ให้ระบุตรง ๆ:

> _Contradicts ADR-0001 (…), but worth reopening because…_
