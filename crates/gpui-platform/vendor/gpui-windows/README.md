# gpui-pre-windows (bl1z vendor)

## หน้าที่

implementation ของ platform สำหรับ Windows ครอบคลุม window/event loop, input,
keyboard, clipboard, display, DirectWrite, DirectX renderer, accessibility และ
system integration ของ GPUI

## Build-time integration

crate นี้มี `build.rs` ที่คัดลอกมาจาก upstream และเปิดใช้งานจริงใน manifest:

- Debug build ไม่ compile shader ใหม่
- Windows release build ใช้ `fxc.exe` compile shader จาก `src/shaders.hlsl`
- ค้นหา compiler ตามลำดับ `GPUI_FXC_PATH`, `PATH` และ Windows SDK
- สร้าง `OUT_DIR/shaders_bytes.rs` ให้ DirectX renderer include

หากต้องกำหนด path เอง ให้ตั้ง `GPUI_FXC_PATH` เป็น path ของ `fxc.exe`

## ขอบเขต

source vendor จาก GPUI upstream snapshot `a36d485` และคง build pipeline ที่ backend
ต้องใช้ไว้ ไม่ควรย้าย linked-data rendering หรือ domain logic เข้ามาใน crate นี้.
