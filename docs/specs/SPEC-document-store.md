# Spec: document-store และ filesystem scheme

## Objective

ทำให้ vault เป็นพื้นที่เก็บ Document แบบ Markdown ที่ portable, offline-first และอ่านได้โดยเครื่องมืออื่น โดยรักษา filename, Frontmatter, links, migration, atomic write และ trash/restore จาก ZIP

## Canonical filesystem scheme

```text
<workspace-vault>/
├── notes/ หรือโฟลเดอร์ผู้ใช้/
│   └── *.md                         # Document source of truth
├── .mylist/
│   ├── bases/
│   │   └── *.base.yaml              # ViewDefinition/Base schema
│   ├── workspace.json                # open documents, selected base/view
│   ├── app.json                      # app-local window/mode settings
│   ├── types.json                    # optional property type declarations
│   ├── backlinks.json                # rebuildable relationship index
│   ├── search-index/                 # rebuildable cache; ไม่ใช่ source of truth
│   ├── themes/                       # optional workspace themes
│   ├── icons/                        # optional workspace icons
│   └── plugins/                      # manifests only; runtime loading out of scope
├── .trash/                           # recoverable deleted files + metadata
└── collection.json                   # compatibility source จาก ZIP; migrate เมื่อจำเป็น
```

ไฟล์เอกสารของผู้ใช้ไม่ถูกย้ายเข้า `.mylist/`. `collection.json` และ root-level `dashboard.yaml`, `workspace-desktop.json`, `types.json` จาก ZIP ต้องอ่านได้ใน compatibility mode และมี migration ที่ไม่ทับข้อมูลเดิม; schema ใหม่ใช้ `.mylist/bases/*.base.yaml`

## Document contract

```text
Document {
  path: RelativePath,       # identity ภายใน vault
  filename: String,         # basename พร้อม extension
  body: String,             # Markdown หลัง Frontmatter
  frontmatter: Map<String, PropertyValue>,
  links: Vec<Link>,
}
```

`title` ไม่ใช่ field บังคับของ Document. Property resolver ให้ `file.name`, `file.basename`, `file.ext`, `file.folder`, `file.path` จาก path และใช้ `title` เป็น stored property เมื่อมีเท่านั้น

## Read/write rules

การอ่านต้องแยก `missing`, `valid`, `corrupt` และ `unsafe path`. การเขียน Document ต้อง preserve body และ Frontmatter ที่ยังไม่รู้จักเมื่อทำได้, ใช้ atomic write, ไม่เขียนทับ corrupt source อัตโนมัติ และ reject absolute/parent-traversal/symlink escape

การ rename เป็น mutation ของ `path` และต้องเป็นจุดที่ backlink policy ทำงาน ไม่ให้ renderer แก้ path ตรง ๆ

## Compatibility mapping

| ZIP เดิม | สัญญาใหม่ |
|---|---|
| `collection.json` / `SavedItem` | compatibility dataset หรือ migration input |
| `dashboard.yaml` | legacy Base input ที่ normalize เป็น `ViewDefinition` |
| `workspace-desktop.json` | `.mylist/workspace.json` |
| `types.json` | `.mylist/types.json` |
| `backlink.json` | `.mylist/backlinks.json` |
| `.trash/` | คงไว้และเพิ่ม metadata ที่ตรวจสอบได้ |

## Commands

```text
cargo test -p mylist-core --test document_store_contract
cargo test -p mylist-core --test migration_contract
cargo test -p mylist-core
```

## Success criteria

- สร้าง/อ่าน Document จาก Markdown ที่มีและไม่มี Frontmatter ได้
- filename แสดงได้โดยไม่ต้องมี `title`
- Frontmatter values อ่านเป็น typed PropertyValue
- migration จาก `dashboard.yaml`, `workspace-desktop.json`, `types.json` ไม่ทำข้อมูลเดิมหาย
- atomic write, corrupt protection, trash/restore และ path safety มี contract tests
- Query layer ไม่ต้องรู้ filesystem layout ภายใน
