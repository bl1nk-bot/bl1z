# นโยบาย CI — ประหยัดนาทีและไม่ทำงานซ้ำ

เป้าหมาย: โปรเจ็คยังไม่มีรายได้ → **นาที CI ต้องไม่โตตามจำนวน commit**
หลักคิด: งานหนักทำที่เครื่องเรา (หรือ agent เรา) · CI เป็น "ด่านสุดท้าย" ไม่ใช่ที่ทำงาน

## ใครทำอะไร (แบ่งตามจุดแข็ง)

| งาน | ที่รัน | ทำไมที่นั่น |
|---|---|---|
| fmt / check / test / clippy / GPUI render probe | **Buildkite** (`scripts/verify.sh`) | agent เป็นเครื่องเราเอง → ไม่กินนาทีใคร; งานนี้กิน CPU มากที่สุด |
| Linux app image + headless screenshot proof | **GitHub Actions** `app-release` (tag/dispatch) | ต้องมี docker + แนบไฟล์เข้า Release ด้วย token ของ GitHub |
| `mylist.exe` (Windows) | **CircleCI** `windows-exe` (tag เท่านั้น) | เครื่อง Windows จริง + ใช้นาทีฟรีของ CircleCI แทนนาที GitHub |
| CodeQL | **GitHub Actions** (PR + รายสัปดาห์) | เป็นเจ้าของ engine/ผลสแกน (security-events API) |
| dependency-review | **GitHub Actions** (PR) | ต้องใช้ dependency graph ของ GitHub |
| publish crate `bl1z` + สร้าง Release | **GitHub Actions** (เมื่อ version เปลี่ยน) | ต้องใช้ `CRATES_IO_TOKEN` + Release API |
| ภาพโปรโมต/เดโม | **เครื่องเรา** (`tools/demo/shots.*`) | งานครั้งคราว ไม่ต้องมี CI เลย |

**ไม่มีงานไหนถูกทำสองที่** — ถ้าจะเพิ่ม job ใหม่ ให้ถามก่อนว่า "มีเจ้าอื่นทำอยู่แล้วหรือเปล่า"

## กฎที่บังคับใช้ในไฟล์จริง

1. **Buildkite = gate เดียวของโค้ด** (`verify.sh`) ไม่มี workflow อื่นรัน fmt/test/clippy ซ้ำ
2. **ทุก workflow มี `concurrency` + `cancel-in-progress`** → push รัว ๆ ไม่จ่ายซ้ำ
3. **Release/แท็กเท่านั้นที่ build ของส่งมอบ** — ไม่ build artifact ในทุก push
4. **`release.yml` ผูกกับ `crates/bl1z/Cargo.toml`** → publish เฉพาะเมื่อ version เปลี่ยน (เดิมรันทุก push main)
5. **CodeQL ไม่รันตอน push ไป main** → PR + รายสัปดาห์พอ (ลด 3 job-รันต่อการ merge)
6. **ไม่มี cron ถี่** — มีแค่ CodeQL สัปดาห์ละครั้ง
7. **Cache cargo** ใน workflow ที่เหลือ (registry/target) — เวลาคือเงิน
8. **CircleCI รันเฉพาะ tag `app-v*`** (`branches: ignore: /.*/`) → push ปกติไม่กินนาที

## ทำงานในเครื่องก่อนเสมอ (นี่คือที่ประหยัดที่สุด)

```bash
just verify                 # gate เต็ม (fmt/check/test/clippy/render probe)
./scripts/verify.sh --no-render   # เครื่องไม่มี GPU
docker/run.sh cargo test -p mylist-core   # ใน container สะอาด
```

ด่านในเครื่องควร "เขียว" ก่อน push — CI ที่เหลือมีไว้กันหลุดเท่านั้น ไม่ใช่ที่ค้นหาบั๊ก

## ประมาณการนาทีต่อเดือน (ต่อโปรเจ็ค)

| ที่ | งาน | ความถี่ | นาที/เดือน (ประมาณ) |
|---|---|---|---|
| GitHub | CodeQL (rust+python+actions) | PR + 1 ครั้ง/สัปดาห์ | 60–120 |
| GitHub | release crate | เมื่อ version เปลี่ยน | 10–20 |
| GitHub | app-release Linux image | ต่อ tag | 0–40 |
| CircleCI | Windows exe | ต่อ tag | 0 (นาทีฟรี) |
| Buildkite | gate + render probe | ทุก PR/push | 0 (agent เรา) |

ตัวเลขนี้จะพังทันทีถ้า: เปิด `repo-assist.lock.yml` (ยิงหลาย event + schedule), เพิ่ม workflow ที่รันทุก push, หรือ build artifact ทุก commit

## งานที่ยังไม่ได้ต่อ (ทำเมื่อจำเป็น)

- **coverage** (`cargo llvm-cov`): ยังไม่มี — ถ้าจะเปิด ให้รันบน Buildkite agent (ฟรี) ไม่ใช่ GitHub
- **Buildkite**: ต้องมี agent ผูกกับ repo; ถ้าไม่มี ใช้ `gh workflow disable` ปิด GH ที่ซ้ำแทน
- **`repo-assist.lock.yml`**: workflow แบบ agent อัตโนมัติ (trigger หลายแบบ + schedule) — ถ้าไม่ใช้จริงปิดด้วย
  ```bash
  gh workflow disable repo-assist.lock.yml
  ```
