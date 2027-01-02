#!/usr/bin/env bash
# Claude Code hook (PreToolUse, Bash): ก่อน git push รัน verify.sh ถ้าไม่ผ่านให้บล็อก (exit 2)
# อ่าน payload ไม่ได้ = บล็อก (ปล่อยผ่านเงียบ ๆ คือช่องโหว่); แยกคำสั่งไม่ออก = ถือว่าอาจเป็น push
block() { echo "บล็อก git push: $1" >&2; exit 2; }

# พิมพ์โฟลเดอร์ที่คำสั่งรันอยู่ (cwd จาก payload) เมื่อคำสั่งมี git push; ไม่ใช่ push พิมพ์ว่าง
# ตัวจับเขียนด้วย Rust (apps/bl1z-app/src/bin/push_gate.rs) เพื่อไม่ต้องพึ่ง Python
root=$(cd "$(dirname "$0")/.." && pwd) || block "หาโฟลเดอร์ repo ของ hook ไม่เจอ"
payload=$(cat)
# build ใหม่เฉพาะตอนซอร์สของตัวจับเปลี่ยน; ทุกคำสั่งที่เหลือใช้ binary เดิมทันที
# CARGO_TARGET_DIR อาจตั้งไว้ (เช่น Docker ที่ /target) และอาจเป็น path สัมพัทธ์ที่อ้างจาก repo
target_dir="${CARGO_TARGET_DIR:-$root/target}"
case "$target_dir" in
    /*) ;;
    *) target_dir="$root/$target_dir" ;;
esac
gate="$target_dir/debug/push-gate"
src="$root/apps/bl1z-app/src/bin/push_gate.rs"
if [ ! -x "$gate" ] || [ "$src" -nt "$gate" ]; then
    (cd "$root" && cargo build -q -p bl1z-app --bin push-gate) >&2 || block "สร้างตัวจับ push ไม่ได้ (cargo build ไม่ผ่าน)"
fi
dir=$(printf '%s' "$payload" | "$gate") || block "อ่านคำสั่งจาก hook ไม่ได้"
[ -n "$dir" ] || exit 0
top=$(git -C "$dir" rev-parse --show-toplevel) || block "หาโฟลเดอร์ repo ของคำสั่งนี้ไม่เจอ"
cd "$top" && scripts/verify.sh --no-render >&2 && exit 0
block "scripts/verify.sh ไม่ผ่าน แก้ให้ผ่านก่อนแล้วค่อย push"
