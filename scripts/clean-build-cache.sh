#!/usr/bin/env bash
# ล้าง build-script/hash dir เก่าใน target/ ของ cargo (เก็บ dir ล่าสุดของแต่ละ crate)
# ใช้: scripts/clean-build-cache.sh [--dry-run] [--keep N] [--target DIR] [--force]
set -euo pipefail

KEEP=1
DRY=0
FORCE=0
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET=""

while (($#)); do
  case "$1" in
    --dry-run) DRY=1 ;;
    --force) FORCE=1 ;;
    --keep) KEEP="${2:?--keep ต้องมีตัวเลข}"; shift ;;
    --target) TARGET="${2:?--target ต้องมี path}"; shift ;;
    -h|--help) sed -n '2,3p' "$0"; exit 0 ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
  shift
done

TARGET="${TARGET:-${CARGO_TARGET_DIR:-$ROOT/target}}"
[[ -d "$TARGET" ]] || { echo "ไม่พบ target dir: $TARGET" >&2; exit 1; }
[[ "$KEEP" =~ ^[0-9]+$ ]] || { echo "--keep ต้องเป็นตัวเลข" >&2; exit 2; }
KEEP=$((10#$KEEP))

if ((DRY == 0 && FORCE == 0)) && pgrep -x cargo >/dev/null 2>&1; then
  echo "มี cargo รันอยู่ — หยุดก่อน (ใช้ --force ถ้าแน่ใจ)" >&2
  exit 1
fi

free_mb() { df -Pm "$TARGET" | awk 'NR==2{print $4}'; }

before=$(free_mb)
freed_kb=0
removed=0

for builddir in "$TARGET"/*/build; do
  [[ -d "$builddir" ]] || continue
  profile=$(basename "$(dirname "$builddir")")
  for pkg in "$builddir"/*; do
    [[ -d "$pkg" ]] || continue
    # เอาเฉพาะ dir ที่ชื่อเป็น hash 16 hex (layout ใหม่: build/<pkg>/<hash>/)
    # ห้ามแตะ out/ output/invoked.timestamp และไฟล์ของ build script
    mapfile -t hashes < <(ls -1t "$pkg" 2>/dev/null | grep -E '^[0-9a-f]{16}$')
    ((${#hashes[@]} > KEEP)) || continue
    for old in "${hashes[@]:KEEP}"; do
      path="$pkg/$old"
      [[ -d "$path" ]] || continue
      kb=$(du -sk "$path" 2>/dev/null | cut -f1)
      if ((DRY == 1)); then
        echo "[dry-run] $profile/$(basename "$pkg")/$old $((kb / 1024))M"
      else
        rm -rf "$path"
      fi
      freed_kb=$((freed_kb + kb))
      removed=$((removed + 1))
    done
  done
done

after=$(free_mb)
printf 'ลบ %d dir, คืน ~%d MB (ว่าง %d MB -> %d MB) keep=%d target=%s\n' \
  "$removed" "$((freed_kb / 1024))" "$before" "$after" "$KEEP" "$TARGET"

if ((after < 3072)); then
  echo "⚠️  พื้นที่เหลือ < 3G — ถ้ายังไม่พอ ใช้ cargo clean เต็ม (rebuild ทั้งหมด)" >&2
fi
