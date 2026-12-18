# AGENTS.md — กติกาของ repo นี้

ไฟล์นี้เป็นแหล่งความจริงของข้อตกลงในทีม/ agent ทุกตัวที่ทำงานกับ repo นี้
ถ้าคุยกันในแชทแล้วตกลงอะไร ให้เขียนลงไฟล์นี้ทันที (อย่าปล่อยเป็นคำพูด)

## ภาษา
- คอมเมนต์ในโค้ด: **ภาษาไทย กระชับ** — ไม่ต้องมี `# Arguments` / `# Returns` / `# Examples` หรือ doctest รัว ๆ ในคอมเมนต์ที่ไม่ใช่ public API; public API (`pub`) ต้องมีตาม REVIEW.md และ STYLE.md
- เอกสารใน `docs/`: ภาษาไทย
- ข้อความ UI ของแอป: อังกฤษก่อน แล้วค่อย i18n เป็นไทย

## สถาปัตยกรรม
- formula runtime มีเจ้าของเดียว: `crates/bl1z` — ห้ามก๊อป evaluator/value ชุดที่สอง
- core crates ห้ามมี GPUI / window / renderer; GUI อยู่ที่ `apps/mylist` และปิดหลัง feature `desktop`
- search เป็น Query capability ตาม ADR-0001 ไม่ใช่ semantics แยก
- local-first: แอปห้ามพึ่ง cloud service (เช่น mgrep); ใช้ capability ใน repo
- ธีมใช้ชื่อคีย์และไฟล์ตามรูปแบบ Zed (schema v0.2.0) เพื่อให้ผู้ใช้ Zed ใช้ธีมของตนได้เลย (VSCode ยังไม่รองรับ); ตัวแปลงอยู่ที่ `mylist-core::zed_theme`

## งาน
- ก่อนบอกว่าเสร็จ ให้รัน: `cargo check -p mylist`, `cargo check -p mylist --features desktop`,
  `cargo check --tests -p mylist --features desktop`, `cargo test -p mylist-core`
- ติดตั้ง/ตรวจ system deps ของ GPUI: `scripts/setup-gpui-env.sh --check` หรือ `--install`;
  ทาง Docker: `docker compose -f docker/compose.dev.yml run --rm dev`
- host แบบ headless เปิดหน้าต่าง GUI ไม่ได้ — ให้บอกคำสั่ง `cargo run -p mylist --features desktop` แทนการอ้างว่าตรวจด้วยตา

## กติกาแก้ไข
ข้อตกลงที่คุยกันในแชทต้องถูกเขียนไว้ในไฟล์นี้; ถ้าโค้ดไม่ตรงกับข้อตกลง ให้แก้โค้ดหรืออัปเดตไฟล์นี้ทันที
