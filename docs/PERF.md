# เกณฑ์และการวัด

เอกสารนี้เก็บเกณฑ์ของเกต และผลวัดจริง ตัวเลขที่ยังไม่ได้วัดจะไม่ถูกเขียนเป็นเกณฑ์

## การแยกเกต

| เกต | สคริปต์ | ขอบเขต | บล็อกอีกเกตหรือไม่ |
|---|---|---|---|
| headless | `scripts/verify.sh` | fmt, check, test, clippy ของ workspace ค่าเริ่มต้น (ไม่มี GPUI) และ contract ของเกต | ไม่ |
| desktop | `scripts/verify-desktop.sh` | `bl1z-app --features desktop`, clippy ของแอป, test และ render probe ของ `base-gpui-thumbnail` | ไม่ |
| UI | ยังไม่มี | จะเพิ่มเมื่อมี UI test | ไม่ |

สองเกตแรกเป็น step แยกใน `.buildkite/pipeline.yml` ไม่มี `wait` และไม่มี `depends_on` ผลของ contract อยู่ที่ `scripts/tests/gates_test.sh`

## ขนาด build (วัดแล้ว)

วัดด้วยคำสั่งเดียวกันคือ `scripts/verify.sh` จาก `cargo clean`

| การตั้งค่า | ขนาด `target/` |
|---|---|
| ค่าเริ่มต้น (debuginfo ทั้ง workspace และ dependency) | 3.4G |
| `[profile.dev]` เป็น `line-tables-only` และ dependency เป็น `debug = false` | 1.1G |

โหมด desktop ยังไม่ได้วัดขนาดแยก

## เกณฑ์ประสิทธิภาพ

ยังไม่ตั้งตัวเลข เพราะยังไม่มี baseline ของแอปเลย

- **engine (`bl1z`)**: ใช้ [`BENCHMARKS.md`](BENCHMARKS.md) เป็นจุดตั้งต้น แต่ค่าในไฟล์นั้นวัดบนเครื่องอื่น ต้องวัดซ้ำบนเครื่องเดียวกันก่อนเทียบ
- **GUI (`bl1z-app`)**: ต้องวัดให้ครบก่อนตั้งเกณฑ์
  - เวลาตั้งแต่เริ่มโปรเซสถึงเฟรมแรก
  - เวลา render ตารางที่จำนวนแถวที่กำหนด (ยังไม่ได้เลือก N)
  - เวลาตอบสนองของ input
  - วัดด้วย release profile (`[profile.release]` ใน `Cargo.toml` เปิด `lto` และ `codegen-units = 1`) และวัดบนทั้ง X11 และ Wayland
- เมื่อมี baseline แล้ว เกณฑ์คือ baseline บวก 10% ตัวเลขนี้เป็นค่าตั้งต้น ปรับได้เมื่อมีข้อมูลจริง

## สถานะปัจจุบัน

- session ที่ใช้พัฒนาอยู่บน X11 (`DISPLAY` ตั้งอยู่, `WAYLAND_DISPLAY` ไม่ได้ตั้ง) ยังไม่เคยรันแอปบน Wayland
- ยังไม่มีการวัด GUI ใด ๆ
