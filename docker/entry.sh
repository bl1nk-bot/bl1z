#!/bin/sh
# guard: /work ต้องมีโค้ดของ repo (mount จากเครื่อง) — ไม่มี = บอกวิธีแก้แล้วหยุด
#
# เคยเจอ: รัน container เปล่า ๆ แล้วได้
# "error: could not find `Cargo.toml` in `/work` or any parent directory"
set -e

if [ ! -f /work/Cargo.toml ]; then
    cat >&2 <<'MSG'
bl1z-dev: /work ยังว่าง — ยังไม่ได้ mount โค้ดจากเครื่อง

image นี้ไม่เก็บสำเนาโค้ด (กันโค้ดสองชุดที่ไม่ตรงกัน) จึงต้อง mount ทุกครั้ง:

  docker/run.sh                                  # เข้า shell
  docker/run.sh cargo test -p mylist-core        # สั่งงานเดียว

หรือถ้าเรียก docker เอง:
  docker run --rm -it -v "$PWD:/work" -v bl1z-cargo:/cargo -v bl1z-target:/target bl1z-dev

mount ต้องชี้ไปที่โฟลเดอร์ที่มี Cargo.toml ของ workspace (bl1z)
MSG
    exit 1
fi

# ไฟล์ที่ container สร้าง (เช่น Cargo.lock ที่ cargo อัปเดต) ควรเป็นเจ้าของเดียวกับ
# ผู้ใช้บนเครื่อง ไม่ใช่ root — เตือนเมื่อ UID ไม่ตรง
if [ -n "$HOST_UID" ] && [ "$(id -u)" != "$HOST_UID" ]; then
    echo "bl1z-dev: คำเตือน — container รันด้วย uid $(id -u) แต่เครื่องคุณคือ $HOST_UID" >&2
    echo "           ไฟล์ที่ถูกสร้างจะถือเจ้าของผิด; ใช้ docker/run.sh เพื่อ map uid ให้ถูก" >&2
fi

exec "$@"
