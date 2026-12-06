# mylist

`mylist` คือแอปเดสก์ท็อปของ workspace สำหรับแก้ไขเอกสารและดูตารางจาก Obsidian Bases โดยใช้ GPUI เป็น UI และใช้ `mylist-core` เป็น domain layer

## โหมด build

ค่าเริ่มต้นไม่มี GUI เพื่อให้ workspace check/test ทำงานได้โดยไม่ต้องติดตั้ง system libraries ของ windowing:

```bash
cargo run -p mylist
```

คำสั่งนี้พิมพ์คำแนะนำให้เปิด feature `desktop` หากต้องการหน้าต่างจริง:

```bash
cargo run -p mylist --features desktop
```

feature `desktop` จะเปิด GPUI, asset, settings, editor, autocomplete, search, find/replace และ table view

## Table view

ตั้งค่า `workspace.root` ให้เป็นโฟลเดอร์ vault และ `workspace.table` ให้เป็น path สัมพัทธ์ของไฟล์ตารางภายใน vault เช่น `root = "/vault"` และ `table = "project.base"` (รองรับ `.base`, `.csv` และ `.tsv`) จากนั้นใช้ action `toggle_table` หรือ `Ctrl+T` เพื่อสลับตาราง แอปจะใช้ `base-view` โหลดข้อมูลและประยุกต์ filter, sort และ limit ของ view แรกใน `.base`

## ตรวจสอบ

```bash
cargo check -p mylist
cargo test -p mylist
cargo check -p mylist --features desktop
```

การตรวจสองคำสั่งหลังต้องมี dependency ของ GPUI เช่น X11/Wayland และ font libraries ตาม [README หลัก](../../README.md)
