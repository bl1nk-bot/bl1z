# gpui-pre-linux (bl1z vendor)

## หน้าที่

implementation ของ platform สำหรับ Linux/FreeBSD ที่ repository นี้ใช้เป็น
window, event, input, clipboard, display, accessibility และ dispatcher layer ของ
GPUI

## Backend

feature default เปิดทั้งสองโหมด:

- `x11` — X11/XCB, XKB และ XIM
- `wayland` — Wayland client, cursor, protocol และ XKB

ทั้งสองโหมดใช้ implementation crate เดียวกัน แต่เลือกเส้นทาง windowing ตอน runtime
ตาม display environment หรือ `WindowingModes` ที่ส่งให้ platform

## ความสัมพันธ์กับ graphics

Linux platform เชื่อม `gpui-pre-wgpu` สำหรับ graphics device และ headless renderer
จึงแยก window system ออกจาก graphics backend อย่างชัดเจน

## ขอบเขต

source นี้ vendor จาก GPUI upstream snapshot `a36d485` และแก้เฉพาะ path/ชื่อ
package ที่จำเป็นต่อ workspace ของ bl1z ไม่ควรใส่ Base parser, link resolver หรือ
domain store ใน crate นี้.
