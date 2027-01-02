# สูตร

ตัวสูตร bl1z ใช้ในคอลัมน์ `formulas` ของ base ในช่องคำนวณของแอป และจากเทอร์มินัล

```bash
bl1z eval 'sum([1, 2, 3]) > 5'
bl1z eval -v price=4 'price * 2'
bl1z eval 'map([1, 2, 3], x => x * 2)'
bl1z repl
```

ค่ามีตัวเลข ข้อความ จริง/เท็จ `null` รายการ วันที่ ช่วงเวลา และ lambda (`x => x + 1`)

## ฟังก์ชันในตัว

รายการล่าสุดดูด้วย `bl1z functions`

`abs` `avg` `ceil` `contains` `cos` `count` `date` `date_add` `date_diff` `day` `ends_with` `filter` `floor` `group_by` `if` `join` `len` `lower` `map` `max` `min` `month` `now` `pad` `pi` `pow` `random` `range` `range_to_array` `reduce` `replace` `round` `set` `set_difference` `set_in` `set_intersection` `set_union` `sin` `sort` `sort_with` `split` `sqrt` `starts_with` `substring` `sum` `tan` `to_string` `trim` `trim_end` `trim_start` `unique` `upper` `weekday` `year`

เพิ่มฟังก์ชันได้ด้วย[ปลั๊กอิน](plugins.md)
