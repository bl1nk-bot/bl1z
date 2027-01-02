# ปลั๊กอิน

ปลั๊กอินคือโฟลเดอร์ที่มีไฟล์ `plugin.yaml` ช่อง `kind` บอกชนิด

| ช่อง | ความหมาย |
| --- | --- |
| `id` | ชื่อที่ใช้ในคำสั่ง (ไม่ใส่ = `name`) |
| `kind` | `formula` (ค่าเริ่มต้น), `icons`, `theme` |
| `name`, `version` | จำเป็น |
| `description`, `author`, `minEngineVersion` | ใส่หรือไม่ก็ได้ |
| `files` | ไฟล์ที่ต้องดาวน์โหลดเมื่อติดตั้งจาก GitHub หรือ URL |

## สูตร (`formula`)

```yaml
id: csv_tools
name: CSV Tools
version: 0.1.0
runner: node
script: csv_tools.js
functions:
  - name: csv_rows
    params: [path]
```

`runner` เป็น `node`, `deno` หรือ `bun` สคริปต์รับชื่อฟังก์ชันเป็นอาร์กิวเมนต์ รับค่าทาง stdin เป็น JSON array และพิมพ์ผลเป็น JSON
สคริปต์รันด้วยสิทธิ์ของคุณ ติดตั้งเฉพาะปลั๊กอินที่ไว้ใจ

## ชุดไอคอน (`icons`)

```yaml
id: my-icons
kind: icons
name: My Icons
version: 1.0.0
color: true
files: [rocket.svg]
```

ชื่อไฟล์ใช้ `a-z 0-9 _ -` ไม่เกิน 64 KB `color: true` วาดสีตามภาพ ไม่ใส่จะย้อมตามธีม

## ธีม (`theme`)

```yaml
id: ocean
kind: theme
name: Ocean
version: 1.0.0
files: [ocean.json]
```

ไฟล์ `.json` ทุกไฟล์ในโฟลเดอร์คือธีมรูปแบบ Zed แอปอ่านธีมใหม่ตอนเริ่ม

## คำสั่ง

```bash
bl1z plugin link ./my-plugin          # ใช้โฟลเดอร์ในเครื่อง
bl1z plugin install user/repo         # จาก GitHub
bl1z plugins
bl1z plugin:disable id=ocean
bl1z plugin:uninstall id=ocean
```

core ปลั๊กอิน (ชุดไอคอน `color`, `emoji`, `fluent`) ติดมากับแอปและเปิดอยู่เสมอ
