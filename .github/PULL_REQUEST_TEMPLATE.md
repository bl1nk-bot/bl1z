# 🔀 PR — <สั้น ๆ ว่าเปลี่ยนอะไร>

> กติกา: **1 PR = 1 เรื่อง** · ถ้าแก้หลายเรื่อง ให้แยก PR (review เร็วขึ้น และ CI ถูกลง)

## 🎯 ทำอะไร / ทำไม
<!-- ปัญหาคืออะไร คนที่ไม่เคยเห็นบริบทควรเข้าใจได้ใน 3 บรรทัด -->

## 🧩 ประเภทการเปลี่ยน
- [ ] `feat` ฟีเจอร์ใหม่
- [ ] `fix` แก้บั๊ก
- [ ] `refactor` โครงสร้าง (พฤติกรรมเดิม)
- [ ] `perf` ความเร็ว/หน่วยความจำ
- [ ] `docs` เอกสารอย่างเดียว
- [ ] `ci`/`chore` pipeline, dependency, เครื่องมือ
- [ ] `test` เทสต์เท่านั้น

## 📦 ขอบเขต
**เปลี่ยน:**
<!-- ไฟล์/โมดูล/behavior สำคัญ -->

**ตั้งใจไม่เปลี่ยน:**
<!-- ช่วย reviewer เห็นว่าไม่ได้ลาม -->

## ✅ หลักฐานว่าใช้ได้ (คำสั่งจริง + ผลจริง)
```bash
./scripts/verify.sh --no-render
cargo test -p bl1z-app --test repo_checks
```
```text
# ผล: เช่น 345 passed / pinning ok
```

**หลักฐานหน้าจอ (ถ้าแตะ UI):**
<!-- ลากภาพมาวาง หรือใช้ tools/demo/shots.sh -->

## ⚠️ ความเสี่ยง / วิธีถอย
- ความเสี่ยง:
- ถอยกลับยังไง (revert commit / ปิด flag / คืนค่า config):

## 👀 อยากให้ reviewer ดูก่อน
<!-- จุดที่กังวล หรือเขียนว่า "ไม่มี" -->

## 🚦 Checklist
- [ ] scope เดียว ไม่มีของแปลกปลอมใน diff (ไม่มี secret / generated artifact)
- [ ] มีเทสต์ครอบ behavior ที่เปลี่ยน (หรืออธิบายว่าทำไมไม่มี)
- [ ] `./scripts/verify.sh --no-render` ผ่านในเครื่อง — CI เป็นด่านสุดท้าย ไม่ใช่ที่หาบั๊ก
- [ ] `cargo test -p bl1z-app --test repo_checks` ผ่าน (ถ้าแตะ actions/docker/toolchain/gpui)
- [ ] ถ้าเพิ่ม dependency: อยู่ใน `Cargo.toml` ที่ถูกต้อง และ `Cargo.lock` อัปเดต
- [ ] ถ้าแตะ CI: งานไม่ซ้ำกับเจ้าอื่น (ดูตารางเจ้าภาพใน `docs/CI.md`)
- [ ] เอกสาร/schema อัปเดตเมื่อ contract เปลี่ยน

## 🔗 ที่เกี่ยวข้อง
<!-- Closes #123 / issue / design note / checkpoint -->
