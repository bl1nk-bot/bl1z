# Pinning: อะไรต้องตรึง ทำไม และแก้ยังไง

เป้าหมาย: build ที่ได้วันนี้ ต้องได้ผลเหมือนเดิมอีก 3 เดือน — ไม่มีอะไร "เลื่อนเอง"
ตัวตรวจ: `python3 tools/check_pinning.py` (รันใน `scripts/verify.sh` แล้ว)

## สรุปว่าตรึงอะไร

| ของ | ตรึงด้วย | ตอนนี้ | ถ้าไม่ตรึงจะเกิดอะไร |
|---|---|---|---|
| **Rust toolchain** | เลขเวอร์ชันใน `rust-toolchain.toml` | `1.100.1` | `stable` เลื่อนเองทุกเดือน → คำเตือน/clippy ใหม่โผล่มา, บางครั้ง build พัง |
| **GPUI ที่ผูก API กัน** (`gpui-kit`, `gpui_platform`, `gpui_renderer_wgpu`) | `=x.y.z` (exact) | `=1.0.0`, `=0.3.0` | caret `1.0.0` รับ `1.1.x` ได้ → API เปลี่ยนแล้วพังทั้งแอป |
| **Cargo ทั้งหมด** | `Cargo.lock` (commit ไว้) + CI ใช้ `--locked` | ตรึงแล้ว | `cargo update` เงียบ ๆ เปลี่ยน dependency graph |
| **GitHub Actions** | commit SHA 40 ตัว | ตรึงแล้วทุกไฟล์ | tag `@v4` ถูกย้ายได้ (supply-chain) และพฤติกรรมเปลี่ยนโดยไม่รู้ตัว |
| **Docker base image** | `@sha256:` digest | `rust:1-bookworm@sha256:ee8a…`, `debian:bookworm-slim@sha256:8fc2…` | tag เดียวกันถูก rebuild → libc/apt เปลี่ยน |
| **CircleCI** | machine image + tool version | `windows-server-2022-gui:current`, `cargo-llvm-cov 0.9.4` | orb/เครื่องมือลอย → ผล coverage ไม่เท่าเดิม |
| **ฟอนต์ที่ฝัง** (`assets/fonts/*.ttf`) | git blob (เนื้อไฟล์อยู่ใน commit) | ตรึงแล้ว | — |

## สิ่งที่ **ไม่** ตรึง (ตั้งใจ)

- **dependency ของ `crates/bl1z`** ที่ publish ขึ้น crates.io — ต้องเป็น range (`serde = "1"`)
  เพราะคนใช้เป็นคน resolve เอง; ถ้าตรึง `=` จะไปบังคับทั้ง ecosystem
- **ระบบ apt ใน Docker** — ตรึงด้วย digest ของ base image แล้ว ไม่ต้องไล่ตรึงทีละแพ็กเกจ
  (ถ้าต้องการ reproducible ระดับ snapshot ค่อยเปลี่ยนไปใช้ image ที่ build เองแล้ว push)
- **Renovate/Codecov config** — เป็นค่าตั้ง ไม่ใช่ dependency

## ต้องระวัง (ข้อเสียของการตรึง)

1. **ไม่ได้รับ security patch อัตโนมัติ** → ต้องมีคนอัปเดต: Renovate ตั้ง `vulnerabilityAlerts`
   เป็น "ทันที" ไว้แล้ว, ส่วน digest ของ docker/actions ให้ Renovate เปิด PR (ตั้ง `pinDigests: true`)
2. **อัปเกรด GPUI ต้องมือ** — ตั้ง `enabled: false` ไว้แล้ว เพราะ API เปลี่ยนบ่อย
   ขั้นตอน: bump `=1.0.0` → `=1.1.0` ใน 3 ไฟล์ → `cargo check --workspace --all-features` → แก้ API ที่พัง → รัน `just verify`
3. **Rust toolchain pin แล้ว `cargo fetch` ใหม่บนเครื่องอื่น** จะโหลด toolchain ตามเลขนั้น (ปกติ)
4. **digest ของ docker ต้องอัปเดตเมื่ออยากได้ base ใหม่** — หรือปล่อย Renovate จัดการ

## วิธีอัปเดตของที่ตรึงไว้

```bash
# 1) toolchain
#    แก้ rust-toolkit.toml → channel = "1.101.0"  (แล้วรัน cargo check/clippy ทั้ง workspace)

# 2) docker digest
docker buildx imagetools inspect rust:1-bookworm | head -3   # เอา Digest: sha256:...
#    แทนค่าใน docker/dev.Dockerfile + docker/app.Dockerfile

# 3) action SHA
gh api repos/actions/checkout/commits/v4 -q .sha

# 4) ตรวจว่ายังตรึงครบ
python3 tools/check_pinning.py
```

## ทำไมไม่ vendor ทั้ง workspace

`cargo vendor` จะเปลี่ยนความสัมพันธ์กับ crates.io (ต้อง mirror ทุกครั้งที่เพิ่ม dep)
สำหรับโปรเจ็คนี้ `Cargo.lock` + `--locked` ให้ผลเท่ากันในทางปฏิบัติ (ตรึง checksum ของทุก crate)
ถ้าต้องการ build แบบ offline 100% (เครื่องปิด) → ค่อยเพิ่ม `cargo vendor` เป็นงานแยก
พร้อม `[source.crates-io] replace-with = "vendored-sources"`
