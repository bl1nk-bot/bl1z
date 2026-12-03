## Summary
<!-- อธิบายว่า PR นี้เปลี่ยนอะไร และแก้ปัญหาอะไร -->

## Scope
### Changed
<!-- ไฟล์ โมดูล หรือ behavior สำคัญที่เปลี่ยน -->

### Not changed
<!-- สิ่งที่ตั้งใจไม่เปลี่ยน เพื่อช่วย reviewer ตรวจ scope -->

## Contract and behavior
<!-- public behavior, compatibility, error handling หรือ migration ที่เปลี่ยน -->

## Validation evidence
<!-- ใส่คำสั่งที่รันจริงและผลลัพธ์สำคัญ ไม่ใช่เพียงคำว่า “ผ่าน” -->
- Command:
  ```text
  # เช่น cargo test -p mylist-core --test document_store_contract
  ```
- Result:
  ```text
  # เช่น 46 passed; 0 failed
  ```

## Risk and rollback
- Risk:
- Rollback or recovery plan:

## Reviewer focus
<!-- จุดที่ต้องการให้ reviewer ตรวจเป็นพิเศษ หรือเขียนว่าไม่มี -->

## Checklist
- [ ] PR นี้มี scope เดียวและไม่มีการเปลี่ยนแปลงที่ไม่เกี่ยวข้อง
- [ ] เพิ่มหรือปรับ regression test สำหรับ behavior ที่เปลี่ยนแล้ว
- [ ] รัน formatter, linter และ test ที่เกี่ยวข้องแล้ว
- [ ] อัปเดตเอกสารหรือ schema เมื่อ contract เปลี่ยน
- [ ] ตรวจ diff และไม่มี secret หรือ generated artifact ที่ไม่ตั้งใจ
- [ ] เชื่อมโยง Issue/เอกสารที่เกี่ยวข้อง หรืออธิบายเหตุผลที่ไม่มี

## Related
<!-- Issue, PR, design note หรือ checkpoint ที่เกี่ยวข้อง -->
