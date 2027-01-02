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
| `properties` | ชื่อที่แสดง (`displayName`) |
| `summaries` | สรุปท้ายตาราง ค่าที่ไม่ใช่ตัวเลขถูกข้าม |
| `views` | `type`, `name`, `limit`, `filters`, `groupBy`, `order`, `sort` |

ชนิดวิว: `table`, `cards`, `list`, `kanban`, `map`

ใส่ `order` เสมอเมื่ออยากคุมคอลัมน์ ไม่ใส่จะแสดงทุกคอลัมน์

จากเทอร์มินัล: `bl1z base:query file=Books format=csv`
