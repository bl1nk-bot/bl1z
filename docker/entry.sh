#!/bin/sh
# guard ของ dev image: ถ้า /work ไม่มี Cargo.toml ให้บอกวิธีแก้ ไม่ปล่อยให้ cargo ฟ้องดิบ ๆ
#
# เคสที่เคยเจอ: `docker run --rm bl1z-dev` บน image รุ่นเก่าที่ไม่ได้ COPY โค้ด
# แล้วได้ "error: could not find `Cargo.toml` in `/work` or any parent directory"
set -e

if [ ! -f /work/Cargo.toml ]; then
    cat >&2 <<'MSG'
bl1z-dev: /work ไม่มี Cargo.toml — ยังไม่ได้ใส่โค้ดเข้า container

เลือกทางใดทางหนึ่ง:
  1) ใช้โค้ดในเครื่อง (แนะนำ):
       docker run --rm -v "$PWD:/work" bl1z-dev
  2) ใช้โค้ดที่ COPY ไว้ใน image (ต้อง build image รุ่นใหม่ก่อน):
       docker build -f docker/dev.Dockerfile -t bl1z-dev .
       docker run --rm bl1z-dev
  3) ผ่าน compose (mount + cache registry ให้แล้ว):
       docker compose -f docker/compose.dev.yml run --rm dev

ตรวจว่า mount ถูกโฟลเดอร์: โฟลเดอร์ที่ mount ต้องมี Cargo.toml ของ workspace (bl1z)
MSG
    exit 1
fi

exec "$@"
