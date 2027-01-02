#!/bin/sh
# entrypoint ของ image แอป (bl1z)
#
#   docker run --rm -it -v "$PWD/vault:/vault" -v "$PWD/config:/config" bl1z:VERSION
#       → เปิดแอปจริง (ต้องมี DISPLAY จากเครื่อง หรือใช้ --headless-shot)
#
#   docker run --rm -v "$PWD/out:/out" bl1z:VERSION --headless-shot /out/shot.png
#       → รันแบบไม่มีจอ (Xvfb + lavapipe) แล้วจับภาพหน้าจอเป็น PNG
#       ใช้ทดสอบ/ทำภาพโปรโมตในเครื่องปิดที่ไม่มีเน็ต/ไม่มี GPU
set -e

if [ "$1" = "--headless-shot" ]; then
    shot="${2:?ต้องระบุ path ปลายทาง เช่น /out/shot.png}"
    wait_seconds="${BL1Z_SHOT_WAIT:-6}"
    export DISPLAY=:99
    Xvfb :99 -screen 0 "${BL1Z_SHOT_SIZE:-1280x800x24}" >/tmp/xvfb.log 2>&1 &
    xvfb_pid=$!
    trap 'kill "$xvfb_pid" 2>/dev/null || true' EXIT
    sleep 1

    # lavapipe = Vulkan แบบ software: ใช้ได้แม้ไม่มี GPU
    if [ -d /usr/share/vulkan/icd.d ]; then
        export VK_ICD_FILENAMES="$(ls /usr/share/vulkan/icd.d/lvp_icd.*.json 2>/dev/null | head -1)"
    fi

    bl1z --gui >/tmp/bl1z.log 2>&1 &
    app_pid=$!
    sleep "$wait_seconds"

    if ! kill -0 "$app_pid" 2>/dev/null; then
        echo "bl1z: แอปปิดตัวเอง — ดู log:" >&2
        tail -40 /tmp/bl1z.log >&2 || true
        exit 1
    fi

    xwd -root -display :99 | xwdtopnm 2>/dev/null | pnmtopng > "$shot"
    kill "$app_pid" 2>/dev/null || true

    if [ ! -s "$shot" ]; then
        echo "bl1z: จับภาพไม่ได้ (ไฟล์ว่าง)" >&2
        tail -40 /tmp/bl1z.log >&2 || true
        exit 1
    fi
    echo "เขียนภาพแล้ว: $shot"
    exit 0
fi

# คำสั่ง CLI (เช่น `files`, `base:query`) ไม่ต้องมีจอ
if [ "$#" -gt 0 ] && [ "$1" != "--gui" ]; then
    exec bl1z "$@"
fi

# โหมดปกติ: ต้องมีจอ ถ้าไม่มีบอกให้ชัด
if [ -z "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
    cat >&2 <<'MSG'
bl1z: ไม่พบจอ (DISPLAY/WAYLAND_DISPLAY ว่าง)

บน Linux: ส่งจอเข้า container
  docker run --rm -it -e DISPLAY="$DISPLAY" -v /tmp/.X11-unix:/tmp/.X11-unix bl1z:VERSION

บน Windows: ใช้ WSLg (มี DISPLAY ให้อัตโนมัติ) หรือรัน .exe แทน

ถ้าต้องการภาพหน้าจอโดยไม่ต้องมีจอ:
  docker run --rm -v "$PWD/out:/out" bl1z:VERSION --headless-shot /out/shot.png
MSG
    exit 1
fi

# ไม่มีอาร์กิวเมนต์ = เปิดหน้าต่าง (รันใน -it จะกลายเป็น TUI ถ้าไม่ระบุ)
[ "$#" -eq 0 ] && set -- --gui
exec bl1z "$@"
