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
| อัป coverage ขึ้น Codecov | **CircleCI** (step ใน job เดิม) | สัปดาห์ละครั้ง | ต่อจาก job ที่มี lcov อยู่แล้ว = **ไม่มีนาทีเพิ่ม** |
| อัปเดต dependency (Renovate) | **Renovate hosted app** | เดือนละครั้ง (หน้าต่าง 06:00 วันแรก) | ไม่ใช้ compute ของเราเลย — แค่เปิด PR |
| ภาพโปรโมต/เดโม | **เครื่องเรา** `tools/demo/shots.*` | ครั้งคราว | ไม่ต้องมี CI เลย |

กฎกันงานซ้ำ: **ห้ามมี workflow ที่สองรัน fmt/check/clippy/test ของ workspace เดียวกัน**
ถ้าจะเพิ่ม job ใหม่ ให้ตอบก่อนว่า "มีเจ้าอื่นทำอยู่หรือเปล่า" — ตารางนี้คือคำตอบ

## dependency updates (Renovate) + coverage (Codecov) — แบ่งกันแบบนี้

**Renovate ทำอะไรได้กับ Rust:** `matchManagers: ["cargo"]` อ่าน `Cargo.toml` + `Cargo.lock`
(รวม workspace members, `[patch.crates-io]`, feature flags) และอัปเดตเป็น PR ได้
— ไม่ใช่แค่ TS; ยังรองรับ `github-actions` และ `dockerfile` ในไฟล์เดียว (`renovate.json`)

**แต่ระวังงานซ้ำ:** repo นี้มี `.github/dependabot.yml` (cargo + actions รายสัปดาห์) อยู่ก่อนแล้ว
ถ้าเปิดทั้งคู่ = **dependency PR สองชุด = รัน CI สองรอบต่อการอัปเดต 1 ครั้ง**
→ จึงลบ `dependabot.yml` ออก และให้ Renovate เป็นเจ้าภาพเดียว
(ส่วน "Dependabot alerts" เปิดได้ใน Settings โดยไม่ต้องมีไฟล์ config — ฟรีและไม่เปิด PR เอง)

**ควบคุมค่า CI ของ Renovate** (ตั้งไว้ใน `renovate.json` แล้ว):
| ตั้งค่า | ค่า | ผล |
|---|---|---|
| `schedule` | 06:00 วันแรกของเดือน | PR กระจุกเดือนละครั้ง ไม่ใช่ทุกสัปดาห์ |
| `prConcurrentLimit` / `prHourlyLimit` | 2 / 1 | จำนวน PR พร้อมกันจำกัด → จำนวนรอบ CI จำกัด |
| grouping | patch+minor รวมเป็น PR เดียว, major แยก | 1 PR แทน 10 PR |
| `automerge` | cargo patch/minor, dev-deps, github-actions | merge เองเมื่อ CI เขียว (ต้องตั้ง required checks) |
| GPUI pins | `enabled: false` | กัน Renovate ไปขยับ rev ที่ API เปลี่ยน |
| `vulnerabilityAlerts` | ทันที | ช่องโหว่ไม่ต้องรอรอบเดือน |

**Codecov ไม่มีต้นทุนนาทีเพิ่ม** เพราะไม่ได้สร้าง job ใหม่: เป็น step ต่อท้าย job
`linux-coverage` ที่สร้าง `lcov.info` อยู่แล้ว (ถ้าไม่มี `CODECOV_TOKEN` จะข้ามและเก็บ artifact แทน)

## Buildkite conventions (ที่ใช้อยู่)

- **emoji ใน label** บอกชนิดงานด้วยภาพ ไม่ต้องอ่านชื่อยาว:
  `:rust:` toolchain/compile · `:test_tube:` test · `:frame_with_selector_rulers:` render/ภาพ · `:warning:` ข้ามเพราะ environment · `:x:` fail
- **annotation แทนการอ่าน log**: `.buildkite/verify.sh` เก็บ log ลง `verify.log` แล้ว `buildkite-agent annotate`
  สรุปเฉพาะบรรทัดที่บอกสาเหตุ (`error[`, `test result: FAILED`, `panicked at`, `-->`) ขึ้นหัวหน้า build
  → คนเปิด build เห็นสาเหตุทันที ไม่ต้องเลื่อนหา
- **artifact**: `verify.log` และ `base-gpui-thumbnail-probe.png` ถูกเก็บไว้ดูย้อนหลัง
- **group + depends_on**: `Gate (Linux)` มี `verify` → `probe` ตามลำดับ
- **retry** เฉพาะ `exit_status -1/255` (agent หลุด/เน็ต) เท่านั้น — ไม่ retry โค้ดพัง (จะกลบปัญหา)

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
