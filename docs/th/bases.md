# base และวิว

base คือไฟล์ `.base` (YAML รูปแบบเดียวกับ Obsidian Bases) ที่แสดงโน้ตเป็นตาราง แต่ละโน้ตคือหนึ่งแถว property ใน frontmatter คือคอลัมน์

```yaml
filters:
  and:
    - file.hasTag("book")
formulas:
  total: 'price * qty'
properties:
  formula.total:
    displayName: Total
views:
  - type: table
    name: Books
    order:
      - file.name
      - price
      - formula.total
    sort:
      - property: file.mtime
        direction: DESC
```

| ช่อง | ความหมาย |
| --- | --- |
| `filters` | เลือกโน้ต ใช้ `and`, `or`, `not` ใส่ได้ทั้งระดับไฟล์และระดับวิว |
| `formulas` | คอลัมน์ที่คำนวณ อ้างด้วย `formula.<ชื่อ>` |
| `properties` | ชื่อที่แสดง (`displayName`) อ่านได้ แต่หัวตารางยังไม่ใช้ |
| `summaries` | สรุปท้ายตาราง ค่าที่ไม่ใช่ตัวเลขถูกข้าม |
| `views` | `type`, `name`, `limit`, `filters`, `groupBy`, `order`, `sort` |

ชนิดวิว: `table`, `cards`, `list`, `kanban`, `map`

ใส่ `order` เสมอเมื่ออยากคุมคอลัมน์ ไม่ใส่จะแสดงทุกคอลัมน์

จากเทอร์มินัล: `bl1z base:query file=Books format=csv`

## ยังไม่รองรับ (ทดสอบกับรูปแบบของ Obsidian Bases)

| สิ่งที่เขียน | ผลตอนนี้ |
| --- | --- |
| `file()`, `file.properties` แบบอ่านค่าออกมาแสดง | ช่องว่าง |
| regex แบบ `/.../` | ทั้งไฟล์เปิดไม่ได้ |
| `this` | ตัวกรองใช้ไม่ได้ ไม่แสดงแถว |
| `displayName` | หัวตารางยังเป็นชื่อ property |
| `![[x.base]]` และบล็อก ```` ```base ```` ในโน้ต | แสดงเป็นลิงก์หรือโค้ด ไม่แสดงตาราง |
| วิว `map` | แสดงกราฟลิงก์ระหว่างโน้ต ไม่ใช่แผนที่พิกัด |
| วิว `kanban` | การ์ดแสดงแค่ชื่อไฟล์ |

ค่าใน `file.tags` มี `#` นำหน้า ตรวจแท็กให้ใช้ `file.hasTag()`

## ทดสอบ

ไฟล์ `.base` ตัวอย่างพร้อมโน้ตอยู่ที่ `crates/base-view/tests/fixtures/obsidian-vault` และคำตอบที่ถูกอยู่ใน `crates/base-view/tests/obsidian_skill_contract.rs` รันด้วย `cargo test -p base-view` เปิดโฟลเดอร์นั้นในแอปเพื่อดูด้วยตาได้
