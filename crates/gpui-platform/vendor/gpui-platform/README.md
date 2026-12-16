# gpui-pre-platform (bl1z vendor)

## หน้าที่

crate นี้เป็นจุดเลือก platform ของ GPUI สำหรับแอป `mylist` โดยรวมการเลือก
`Application`, `Platform`, executor และ headless renderer ไว้ที่จุดเดียว
แต่ implementation ของ backend อยู่ใน crate แยก ไม่ได้แทนที่ backend ด้วย facade
จาก crates.io

## Backend ที่เชื่อมใน repository นี้

- Linux: `gpui-pre-linux` พร้อม feature `x11` และ `wayland`
- Linux graphics/offscreen: `gpui-pre-wgpu`
- Windows: `gpui-pre-windows`
- GPUI core และ crate ประกอบยังใช้ package version เดิมของ GPUI ที่ถูก patch ตาม
  `Cargo.toml` ระดับ workspace

## API หลัก

- `application()` — application สำหรับ desktop window
- `headless()` — application สำหรับงานไม่มีหน้าต่าง
- `current_platform(headless)` — เลือก platform ตาม target
- `current_headless_renderer()` — ขอ renderer สำหรับ offscreen เมื่อ target รองรับ
- `linux(allowed_modes)` — เลือกโหมด X11/Wayland ของ Linux อย่าง explicit

## ขอบเขต

crate นี้ยังเป็น source ที่ vendor จาก GPUI upstream snapshot `a36d485` และปรับ
เฉพาะ dependency edge ให้ชี้ local source ของ bl1z งาน Base/link resolution และ
layout อยู่คนละ layer ไม่ควรย้ายเข้ามาใน crate นี้.

benchmark targets ของ upstream ไม่ได้ลงทะเบียนใน manifest ที่ใช้งานจริง เพราะอ้าง
assets และ dependency เฉพาะ Zed workspace เช่น `criterion` และ `bench_metrics`.
source benchmark ยังเก็บไว้เพื่ออ้างอิง upstream แต่ quality gate ของ bl1z ตรวจ
production library และ execution path ของ renderer แทน.
