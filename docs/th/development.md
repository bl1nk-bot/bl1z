# สำหรับผู้พัฒนา

ข้อตกลงของโปรเจกต์อยู่ที่ [AGENTS.md](../../AGENTS.md) การตัดสินใจเชิงสถาปัตยกรรมอยู่ที่ [docs/adr](../adr)

## บิลด์

ต้องใช้ Rust ตาม `rust-toolchain.toml` บน Linux ติดตั้ง system library ของ GPUI ด้วย `scripts/setup-gpui-env.sh --install`

```bash
cargo run -p bl1z-app --features desktop -- --gui   # เปิดแอป
cargo run -p bl1z-app -- help              # CLI อย่างเดียว ไม่ต้องใช้ GPUI
scripts/verify.sh --no-render              # ต้องผ่านก่อน push
```

## โครงสร้าง

| ตำแหน่ง | หน้าที่ |
| --- | --- |
| `apps/bl1z-app` | ไบนารี `bl1z`: หน้าจอ, CLI, TUI |
| `crates/bl1z` | ตัวสูตร |
| `crates/bl1z-core` | ไฟล์ใน vault, ประวัติ, สถานะ, IPC |
| `crates/base-view`, `crates/base-rs` | `.base` และวิว |
| `crates/plugin` | โฮสปลั๊กอิน หนึ่งชนิดต่อหนึ่งโมดูล |
| `crates/doc` | แปลงเอกสาร |
| `crates/app-core` | ชนิดแอปและเอกสาร |

crate ตรรกะห้ามผูกกับ GPUI

## บิลด์ตัวติดตั้ง

ใช้ `scripts/package-linux.sh` และ `scripts/package-macos.sh` ยังไม่มีงาน CI ที่สร้างตัวติดตั้งครบชุด (CircleCI มีงาน Windows exe ตอน tag `app-v*`) (ดู [CI](../CI.md))
