# CI: ใช้ทั้ง 3 แพลตฟอร์มให้คุ้ม โดยไม่ทำงานซ้ำ

หลักคิด: **ทุกเจ้ามีโควตาฟรี → ใช้ให้เต็ม แต่หนึ่งงานต้องมีเจ้าภาพเดียว**
งานหนักทำที่เครื่อง/agent ของเราเอง · CI เป็นด่านสุดท้าย ไม่ใช่ที่ทำงาน

## ใครเป็นเจ้าภาพอะไร

| งาน | เจ้าภาพ | รันเมื่อ | เหตุผลที่เลือกเจ้านี้ |
|---|---|---|---|
| fmt / check / clippy / render probe | **Buildkite** (`scripts/verify.sh`) | ทุก PR/push | agent เป็นเครื่องเรา → ไม่กินโควตาใคร |
| Full workspace test (`--all-features`) | **CircleCI** `linux-coverage` | สัปดาห์ละครั้ง | ใช้โควตาฟรี CircleCI ตรวจของที่ต้องมี system lib/GPU stack |
| Coverage (lcov) | **CircleCI** `linux-coverage` | สัปดาห์ละครั้ง | ยังไม่มีที่อื่นทำ + เก็บ artifact ฟรี |
| Windows `mylist.exe` | **CircleCI** `windows-exe` | tag `app-v*` | เครื่อง Windows จริง + นาทีฟรีของเขา (ถูกกว่านาที GitHub) |
| Linux app image + headless screenshot | **GitHub** `app-release` | tag `app-v*` / dispatch | ต้องมี docker + แนบ asset ด้วย token ของ GitHub |
| CodeQL (rust/python/actions) | **GitHub** `codeql` | PR + จันทร์ 1 ครั้ง | ต้องใช้ security-events API ของ GitHub |
| dependency-review | **GitHub** `dependency-review` | PR | ต้องใช้ dependency graph ของ GitHub |
| publish crate `bl1z` + สร้าง Release | **GitHub** `release` | `crates/bl1z/Cargo.toml` เปลี่ยน / dispatch | ต้องใช้ `CRATES_IO_TOKEN` + Release API |
| ภาพโปรโมต/เดโม | **เครื่องเรา** `tools/demo/shots.*` | ครั้งคราว | ไม่ต้องมี CI เลย |

กฎกันงานซ้ำ: **ห้ามมี workflow ที่สองรัน fmt/check/clippy/test ของ workspace เดียวกัน**
ถ้าจะเพิ่ม job ใหม่ ให้ตอบก่อนว่า "มีเจ้าอื่นทำอยู่หรือเปล่า" — ตารางนี้คือคำตอบ

## กฎที่บังคับในไฟล์จริง

1. ทุก workflow มี `concurrency` (Buildkite ใช้ `concurrency_group`) → push รัวไม่จ่ายซ้ำ
2. `release.yml` ผูก `paths: crates/bl1z/Cargo.toml` → publish เฉพาะเมื่อ version เปลี่ยน
3. `codeql.yml` ไม่มี trigger `push/main` (โค้ดเข้า main ผ่าน PR ที่สแกนแล้ว + มีรอบสัปดาห์)
4. CircleCI: Windows ผูก tag เท่านั้น (`branches: ignore: /.*/`), coverage เป็น schedule รายสัปดาห์
5. ไม่มี cron ถี่กว่า 1 ครั้ง/สัปดาห์
6. Cache cargo (registry/target) ทุกที่ที่รัน Rust
7. Build artifact เฉพาะตอน tag — ไม่ build ของส่งมอบทุก commit

## ทำงานในเครื่องก่อนเสมอ (ถูกที่สุด)

```bash
just verify                        # gate เต็ม (fmt/check/test/clippy/render probe)
./scripts/verify.sh --no-render    # เครื่องไม่มี GPU
docker/run.sh cargo test -p mylist-core
```

ด่านในเครื่องต้องเขียวก่อน push — CI ที่เหลือมีไว้กันหลุดเท่านั้น

## ประมาณการต่อเดือน (ต่อ repo)

| ที่ | งาน | ความถี่ | นาที/เดือน |
|---|---|---|---|
| Buildkite | gate + probe | ทุก PR/push | 0 (agent เรา) |
| CircleCI | coverage + full test | 1×/สัปดาห์ | ~30–45 (ในโควตาฟรี) |
| CircleCI | Windows exe | ต่อ tag | ~20–30 (ในโควตาฟรี) |
| GitHub | CodeQL 3 ภาษา | PR + 1×/สัปดาห์ | ~60–120 |
| GitHub | release crate | เมื่อ version เปลี่ยน | ~10–20 |
| GitHub | Linux image | ต่อ tag | ~0–40 |

ตัวเลขนี้จะพังถ้า: เปิด workflow ที่ trigger หลาย event (`repo-assist.lock.yml`), เพิ่ม job ที่ build ทุก commit, หรือลบ `concurrency`

## ของฟรีที่ยังไม่ได้ใช้ (เลือกได้ ไม่จำเป็น)

| บริการ | ใช้ทำอะไร | หมายเหตุ |
|---|---|---|
| Codecov / Coveralls | coverage เป็น badge/PR comment | ฟรีสำหรับ OSS — `lcov.info` ถูกเก็บเป็น artifact แล้ว อัปต่อได้ทันที |
| Renovate | อัปเดต dependency อัตโนมัติ | ช่วยลดจำนวน PR ที่ต้องรัน CI |
| SonarCloud | วิเคราะห์คุณภาพโค้ด | ฟรีสำหรับ public repo |
| Socket.dev | ตรวจ supply-chain ของ dependency ใหม่ | ฟรีสำหรับ OSS |
| Cloudflare Pages / Netlify | โฮสต์ docs | ฟรี ไม่กินนาที CI |
| GitHub Codespaces | 120 core-hours/เดือน | เขียน/รันแทนการ push ไปให้ CI ตรวจ |

กติกา: เพิ่มเจ้าใหม่ได้ **เมื่อมีงานที่ยังไม่มีเจ้าภาพ** และต้องไม่ซ้ำตารางข้างบน
