# Themes

ธีม JSON 21 ชุด ดึงจาก [GPUI Kit](https://github.com/longbridge/gpui-kit) โฟลเดอร์ `themes/` (Apache-2.0)
schema เป็น `ThemeSet` ของ gpui-component — โหลดผ่าน `ThemeRegistry` ตาม `settings.json`
ชื่อ/สี/ผู้เขียนของแต่ละธีมดูได้จาก `author`/`url` ในไฟล์นั้น ๆ

วางไฟล์ธีมรูปแบบ Zed (schema v0.2.0) ในโฟลเดอร์ `<config>/mylist/themes/` ได้เลย แอปแปลงให้เอง (`mylist-core::zed_theme`); สีที่ธีมไม่กำหนดจะใช้สีพื้นหลังหลักแทน
