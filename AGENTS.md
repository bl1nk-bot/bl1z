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

## งาน
- commit local ก่อน; push หรือ trigger CI เมื่อได้รับอนุญาต (CI แพง)
- ก่อนบอกว่าเสร็จ ให้รัน: `cargo check -p mylist`, `cargo check -p mylist --features desktop`,
  `cargo check --tests -p mylist --features desktop`, `cargo test -p mylist-core`
- ติดตั้ง/ตรวจ system deps ของ GPUI: `scripts/setup-gpui-env.sh --check` หรือ `--install`;
  ทาง Docker: `docker compose -f docker/compose.dev.yml run --rm dev`
- host แบบ headless เปิดหน้าต่าง GUI ไม่ได้ — ให้บอกคำสั่ง `cargo run -p mylist --features desktop` แทนการอ้างว่าตรวจด้วยตา

## ดิสก์ / build cache
- ดิสก์ workspace มี 25G — ให้ `target/` อยู่ใต้ 8G
- build ด้วยชุดคำสั่งเดิมทุกครั้ง (`just check` / `just test` / `just clippy` หรือ 4 คำสั่งในหัวข้อ "งาน");
  ห้ามเพิ่ม `--features` / `--all-targets` / `RUSTFLAGS` ad-hoc เพราะ cargo สร้าง hash dir ใหม่ต่อ config
  แล้วไม่ลบของเก่า (1 config ≈ 4G; ของเดิมเคยค้าง 3,671 dir)
- เหลือพื้นที่ < 5G ให้รัน `./scripts/clean-build-cache.sh` (เก็บ build-script unit ล่าสุดของแต่ละ crate;
  อาจทำให้ build script รันใหม่รอบหน้า); ดูของที่จะลบก่อนด้วย `--dry-run`
- `cargo clean` เต็ม rebuild ทั้งหมด — ใช้เฉพาะตอนจำเป็นจริง

## กติกาแก้ไข
ข้อตกลงที่คุยกันในแชทต้องถูกเขียนไว้ในไฟล์นี้; ถ้าโค้ดไม่ตรงกับข้อตกลง ให้แก้โค้ดหรืออัปเดตไฟล์นี้ทันที
