# mylist-core

`mylist-core` คือ domain library ที่ใช้ร่วมกันในแอป `mylist` โดยตั้งใจไม่ถือครอง UI, windowing, renderer หรือ asset

## ดูแลเรื่อง
- document store, completion, search, markers, migration และ i18n
- ไม่ดูแล: UI, window, renderer

## โมดูลและ API

- `DocumentStore` และชนิดเอกสาร/แหล่งข้อมูลสำหรับอ่าน workspace
- `CompletionEngine`, `Symbol` และตัวช่วย completion
- `search`, `VectorIndex`, `cosine` และ `hashing_embed` สำหรับค้นหา
- `Markers` และ `MarkerStore` สำหรับ bookmark/breakpoint
- `migrate_legacy` สำหรับ migration พร้อม report และ error
- `I18n` พร้อม locale ใน `locales/en.yaml` และ `locales/th.yaml`
- `PACKAGE_NAME` เป็นชื่อ package ที่ใช้ใน smoke check

## ตรวจสอบ

```bash
cargo check -p mylist-core
cargo test -p mylist-core
cargo test -p mylist-core --doc
```

โค้ดใน crate นี้ควรคงความเป็น UI-free เพื่อให้แอปหรือ frontend อื่นนำ domain behavior ไปใช้ได้โดยไม่ดึง GPUI
