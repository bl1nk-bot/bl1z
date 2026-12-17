# a2ui-gpui

`a2ui-gpui` คือ renderer backend สำหรับแปลง component tree ของ A2UI เป็น element tree ของ GPUI และส่ง interaction กลับไปยัง `a2ui-base` เป็น fork ที่ vendored ไว้ใน workspace `bl1z` เพื่อควบคุม dependency และใช้ lockfile ร่วมกัน

## ดูแลเรื่อง
- renderer backend ของ A2UI บน GPUI: walker, components, images และ theme
- ไม่ดูแล: protocol/model ของ A2UI (อยู่ใน `a2ui-base`)
- ปัจจุบันยังไม่มี crate ใน workspace เรียกใช้

## ขอบเขต

- `a2ui-base` เป็น protocol/model/catalog/processor ที่ไม่ผูกกับ UI
- crate นี้เพิ่ม walker, component renderer, image source และ theme สำหรับ GPUI
- API ของ renderer เปิดใช้เฉพาะเมื่อเปิด feature `backend`
- เมื่อไม่เปิด feature จะเป็น shell ขนาดเล็ก เหมาะกับการตรวจ workspace โดยไม่ดึง toolchain GUI

## API หลัก

เมื่อเปิด `backend` จะ re-export `GpuiApp`, `dispatch_event`, `FocusManager`, `apply_event_result` และ `customize` สำหรับ host ที่ต้องการเปิดหน้าต่าง GPUI

## การตรวจสอบ

```bash
cargo check -p a2ui-gpui
cargo check -p a2ui-gpui --features backend
```

การ build `backend` ต้องใช้ system libraries ของ GPUI เช่น X11/Wayland, fontconfig, freetype, clang และ cmake ดูรายการติดตั้งที่ [README หลัก](../../README.md)

## แหล่งที่มาและใบอนุญาต

โค้ดนี้เป็น vendored fork ที่ปรับให้เข้ากับ workspace ของ bl1z และเผยแพร่ภายใต้ MIT ตาม manifest ของ crate
