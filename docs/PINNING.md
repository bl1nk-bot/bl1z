# Pinning: ตรึงเท่าที่จำเป็น

หลักคิด: **ตรึงเฉพาะของที่พังแล้วเจ็บจริง** ที่เหลือปล่อยให้ไหล (ได้ patch/ความปลอดภัย)
ตัวตรวจ: `cargo test -p bl1z-app --test repo_checks` (ตั้ง `BL1Z_PINNING_STRICT=1` สำหรับคนที่อยากเข้ม)

## ตรึง 3 อย่าง (จำเป็น)

| ของ | ตรึงด้วย | ตอนนี้ | ถ้าไม่ตรึง |
|---|---|---|---|
| **GPUI ที่ API ผูกกัน** (`gpui-kit`, `gpui_platform`, `gpui_renderer_wgpu`) | `=x.y.z` | `=1.0.0`, `=0.3.0` | minor bump ครั้งเดียว = แอปพังทั้งตัว ต้องแก้หลายไฟล์ |
| **Cargo dependency ทั้งหมด** | `Cargo.lock` + CI `--locked` | ตรึงแล้ว | `cargo update` เงียบ ๆ เปลี่ยน graph |
| **Rust toolchain** | minor `1.100` | `1.100` | `stable` กระโดดเอง → clippy/คำเตือนใหม่ บางที build พัง |

> toolchain ตรึงระดับ minor (ไม่ใช่ patch): ได้ patch ที่ปลอดภัย แต่ไม่ข้าม minor เอง
> อยากเป๊ะกว่านี้ใช้ `1.100.1` — แต่ต้องอัปเองทุกครั้งที่มี patch

## ไม่ตรึง (ตั้งใจ — ไม่จำเป็น)

| ของ | ตอนนี้ | เหตุผล |
|---|---|---|
| GitHub Actions | `@v4` / `@v5` (tag) | first-party แทบไม่ย้าย + ได้ patch; ถ้าจะเข้มค่อยเปลี่ยนเป็น SHA แล้วใช้ `--strict` |
| Docker base image | `rust:1-bookworm`, `debian:bookworm-slim` (tag) | อยากได้ patch ของ base โดยไม่ต้องแก้ไฟล์; ถ้าต้องเป๊ะ เติม `@sha256:<digest>` |
| dependency ของ `crates/bl1z` ที่ publish | range (`serde = "1"`) | คนใช้ resolve เอง; ตรึง `=` = ไปบังคับทั้ง ecosystem |
| apt packages ใน docker | ไม่ระบุเวอร์ชัน | ตรึงผ่าน base image พอ |
| ฟอนต์ที่ฝัง | git blob | เนื้อไฟล์อยู่ใน commit |
| `cargo-llvm-cov` | `0.9.4` (CircleCI) | ตั้งใจ — เครื่องมือวัด coverage เปลี่ยนรูป output ได้ |

## อัปเดตของที่ตรึง (ขั้นตอนสั้น)

```bash
# GPUI (งานมือ เพราะ API เปลี่ยน): แก้ =1.0.0 → =1.1.0 ใน 3 ไฟล์
#   apps/bl1z/Cargo.toml (2 จุด) + crates/base-gpui-thumbnail/Cargo.toml
cargo check --workspace --all-features && ./scripts/verify.sh --no-render

# toolchain: แก้ channel = "1.100" → "1.101" แล้วรัน gate

# ตรวจว่ายังตรึงครบ
BL1Z_PINNING_STRICT=1 cargo test -p bl1z-app --test repo_checks   # เข้มขึ้น (บังคับ SHA/digest)
```

## คำเตือน

- **ตรึงแล้วไม่ได้รับ patch อัตโนมัติ** — GPUI/toolchain ต้องมีคนอัป (Renovate ตั้ง `enabled:false` ให้ GPUI แล้ว)
- **อย่าตรึง Actions เป็น SHA แบบเหมารวม** ถ้าไม่มีเวลาไล่อัปเดต — จะกลายเป็นของเก่าที่ไม่มีใครกล้าแตะ
- **`Cargo.lock` ต้องถูก commit** และ CI ใช้ `--locked`: lock ไม่ตรง manifest = fail ชัดเจน (ดีกว่าเงียบ)
- ไม่ vendor: `cargo vendor` จะเพิ่มภาระทุกครั้งที่เพิ่ม dep; `Cargo.lock` ให้ผลเท่ากันในทางปฏิบัติ
  (ถ้าต้อง build offline 100% ค่อยเพิ่มเป็นงานแยก)
