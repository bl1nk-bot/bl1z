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
| เมธอดของวันที่: `.format()`, `.relative()`, ผลต่างวันที่ `.days`, บวกช่วงเวลา `+ "7d"` | ช่องว่างและนับเป็นสูตรที่คำนวณไม่ได้ (`date()`, `today()`, `.year` ใช้ได้) |
| `.toFixed()`, `.title()`, `.length`, `min()`, `max()`, `reduce`, `link()`, `image()`, `icon()`, `html()`, `file()` | ช่องว่าง |
| `file.hasProperty()`, `file.properties`, `file.asLink()` | ช่องว่าง |
| `file.links`, `file.backlinks` | ว่าง (ใช้ `file.outlinks`, `file.inlinks` แทน) |
| regex แบบ `/.../` | ทั้งไฟล์เปิดไม่ได้ |
| `this` | ตัวกรองใช้ไม่ได้ ไม่แสดงแถว |
| `displayName` | หัวตารางยังเป็นชื่อ property |
| `![[x.base]]` และบล็อก ```` ```base ```` ในโน้ต | แสดงเป็นลิงก์หรือโค้ด ไม่แสดงตาราง |
| วิว `map` | แสดงกราฟลิงก์ระหว่างโน้ต ไม่ใช่แผนที่พิกัด |
| วิว `kanban` | การ์ดแสดงแค่ชื่อไฟล์ |
| `bl1z open` กับไฟล์ `.base` | เปิดเป็นข้อความ (คลิกจากต้นไม้ไฟล์จะเป็นตาราง) |

ใช้ได้: `filters` แบบ `and`/`or`/`not`, สูตรคำนวณและ `if`, `sort`, `limit`, `groupBy`, `groupOrder`, สรุปท้ายตารางทั้งสำเร็จรูปและที่เขียนเอง, `file.hasTag`, `file.inFolder`, `file.hasLink`
จำนวน "สูตรที่คำนวณไม่ได้" นับรวมโน้ตที่ถูกกรองออกด้วย
