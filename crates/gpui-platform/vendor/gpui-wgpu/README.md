# gpui-pre-wgpu (bl1z vendor)

## หน้าที่

graphics implementation ของ GPUI บน WGPU สำหรับ Linux และ target ที่ใช้ WGPU
รวมการจัดการ device, texture, atlas, text rasterization และ render path ที่ใช้
ร่วมกับ window platform

## API/ความสามารถสำคัญ

- `WgpuHeadlessRenderer` สำหรับการ render แบบไม่มีหน้าต่างเมื่อ target รองรับ
- graphics path สำหรับ X11 และ Wayland ผ่าน Linux platform crate
- รองรับ feature `font-kit` สำหรับการค้นหาและโหลดฟอนต์ตาม platform
- `test-support` และ `bench-support` สำหรับงานทดสอบ/benchmark ของ GPUI

## บทบาทใน bl1z

crate นี้เป็น graphics layer สำหรับ pipeline thumbnail/cover/offscreen ในอนาคต
มันไม่รู้จัก `.base`, linked data หรือ document store; input ต้องถูกเตรียมเป็น
render input จาก layer ด้านบนก่อน

## ขอบเขต

source vendor จาก GPUI upstream snapshot `a36d485` โดยคง implementation เดิมและ
ปรับ dependency edge ให้ local platform crates ของ repository.

benchmark `layout_line` ของ upstream ไม่ถูกลงทะเบียนเป็น Cargo target ใน vendor
นี้ เพราะอ้างอิง assets และ workspace dependencies ของ Zed ที่ไม่ได้เป็นส่วนหนึ่ง
ของ platform runtime; production library และ headless renderer ยังคง build/test ได้
ด้วย `--all-targets`.
