# AGENTS.md — กติกาของ repo นี้

ไฟล์นี้เป็นแหล่งความจริงของข้อตกลงในทีม/ agent ทุกตัวที่ทำงานกับ repo นี้
ถ้าคุยกันในแชทแล้วตกลงอะไร ให้เขียนลงไฟล์นี้ทันที (อย่าปล่อยเป็นคำพูด)

## ภาษา
- คอมเมนต์ในโค้ด: **ภาษาไทย กระชับ** — ไม่ต้องมี `# Arguments` / `# Returns` / `# Examples` หรือ doctest รัว ๆ ในคอมเมนต์ที่ไม่ใช่ public API; public API (`pub`) ต้องมีตาม docs/guides/REVIEW.md และ docs/guides/STYLE.md
- เอกสารใน `docs/`: ภาษาไทย
- ข้อความ UI ของแอป: อังกฤษก่อน แล้วค่อย i18n เป็นไทย

## สถาปัตยกรรม
- formula runtime มีเจ้าของเดียว: `crates/bl1z` — ห้ามก๊อป evaluator/value ชุดที่สอง
- core crates ห้ามมี GPUI / window / renderer; GUI อยู่ที่ `apps/bl1z-app` และปิดหลัง feature `desktop`
- search เป็น Query capability ตาม ADR-0001 ไม่ใช่ semantics แยก
- local-first: แอปห้ามพึ่ง cloud service (เช่น mgrep); ใช้ capability ใน repo

## งาน
- commit local ก่อน; push หรือ trigger CI เมื่อได้รับอนุญาต (CI แพง)
- เกต 2 ตัว แยกกัน ไม่บล็อกกัน (เกณฑ์และการวัดอยู่ที่ `docs/PERF.md`):
  - headless: `scripts/verify.sh` (`just verify`) — fmt, check, test, clippy ของ workspace ค่าเริ่มต้น ไม่มี feature `desktop` และไม่มี GPUI; ต้องผ่านก่อนบอกว่าเสร็จ
  - desktop: `scripts/verify-desktop.sh` (`just verify-desktop`) — `bl1z-app --features desktop` และ GPUI renderer; ต้องมี system deps ของ GPUI และรันเป็นงานแยก
  - UI tests ยังไม่มี; เมื่อมีจะเป็นเกตที่ 3 แยกต่างหาก ไม่รวมใน 2 ตัวนี้
  - contract ของเกตอยู่ที่ `scripts/tests/gates_test.sh` (รันโดย headless)
- ติดตั้ง/ตรวจ system deps ของ GPUI: `scripts/setup-gpui-env.sh --check` หรือ `--install`;
  ทาง Docker: `docker compose -f docker/compose.dev.yml run --rm dev`
- host แบบ headless เปิดหน้าต่าง GUI ไม่ได้ — ให้บอกคำสั่ง `cargo run -p bl1z-app --features desktop` แทนการอ้างว่าตรวจด้วยตา

## กติกาแก้ไข
ข้อตกลงที่คุยกันในแชทต้องถูกเขียนไว้ในไฟล์นี้; ถ้าโค้ดไม่ตรงกับข้อตกลง ให้แก้โค้ดหรืออัปเดตไฟล์นี้ทันที
