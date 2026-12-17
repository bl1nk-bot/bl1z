#!/usr/bin/env bash
# ล้าง hash dir ของ cargo ที่เก่า เก็บ dir ล่าสุดของแต่ละ crate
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
    --keep)
      [[ $# -ge 2 ]] || { echo "--keep ต้องมีตัวเลข" >&2; exit 2; }
      KEEP_RAW=$2
      shift
      [[ "$KEEP_RAW" =~ ^[0-9]+$ ]] || { echo "--keep ต้องเป็นตัวเลข" >&2; exit 2; }
      KEEP_NORMALIZED=$(printf '%s' "$KEEP_RAW" | sed 's/^0*//')
      [[ -n "$KEEP_NORMALIZED" ]] || KEEP_NORMALIZED=0
      (( ${#KEEP_NORMALIZED} <= 7 )) || { echo "--keep มีค่ามากเกินไป" >&2; exit 2; }
      KEEP=$((10#$KEEP_NORMALIZED))
      (( KEEP <= 1000000 )) || { echo "--keep มีค่ามากเกินไป" >&2; exit 2; }
      ;;
    --target)
      [[ $# -ge 2 ]] || { echo "--target ต้องมี path" >&2; exit 2; }
      TARGET=$2
      shift
      ;;
    -h|--help) sed -n '2,3p' "$0"; exit 0 ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
  shift
done

TARGET="${TARGET:-${CARGO_TARGET_DIR:-$ROOT/target}}"
[[ -d "$TARGET" ]] || { echo "ไม่พบ target dir: $TARGET" >&2; exit 1; }
[[ ! -L "$TARGET" ]] || { echo "target ต้องไม่เป็น symlink: $TARGET" >&2; exit 1; }
TARGET_REAL=$(realpath -e -- "$TARGET")

if ((DRY == 0 && FORCE == 0)); then
  command -v pgrep >/dev/null 2>&1 || {
    echo "ไม่พบ pgrep — ปฏิเสธการลบเพื่อความปลอดภัย (ใช้ --force ถ้าแน่ใจ)" >&2
    exit 1
  }
  if pgrep -x cargo >/dev/null 2>&1; then
    echo "มี cargo รันอยู่ — หยุดก่อน (ใช้ --force ถ้าแน่ใจ)" >&2
    exit 1
  fi
fi

free_mb() { df -Pm -- "$TARGET_REAL" | awk 'NR==2{print $4}'; }

before=$(free_mb)
freed_kb=0
removed=0

is_hash_dir() { [[ "$(basename "$1")" =~ ^[0-9a-f]{16}$ ]]; }

under_target() {
  local resolved
  resolved=$(realpath -e -- "$1") || return 1
  [[ "$resolved" == "$TARGET_REAL"/* ]]
}

remove_candidate() {
  local path=$1 kb
  under_target "$path" || { echo "พบ path นอก target หรืออ่านไม่ได้: $path" >&2; exit 1; }
  [[ ! -L "$path" ]] || { echo "ปฏิเสธ symlink: $path" >&2; exit 1; }
  kb=$(du -sk -- "$path" | cut -f1)
  if ((DRY == 1)); then
    echo "[dry-run] จะลบ $path ($((kb / 1024))M)"
  else
    rm -rf -- "$path"
  fi
  freed_kb=$((freed_kb + kb))
  removed=$((removed + 1))
}

# รองรับ target/{profile}/build และ target/{triple}/{profile}/build โดยไม่ตาม symlink
while IFS= read -r -d '' builddir; do
  [[ ! -L "$builddir" ]] || { echo "ปฏิเสธ symlink: $builddir" >&2; exit 1; }
  if find -P "$builddir" -mindepth 1 -maxdepth 1 -type l -print -quit | grep -q .; then
    echo "ปฏิเสธ symlink ใน build: $builddir" >&2
    exit 1
  fi

  # Layout ใหม่: build/<package>/<hash>/run เป็น build-script unit
  while IFS= read -r -d '' package; do
    [[ ! -L "$package" ]] || { echo "ปฏิเสธ symlink: $package" >&2; exit 1; }
    if find -P "$package" -mindepth 1 -maxdepth 1 -type l -print -quit | grep -q .; then
      echo "ปฏิเสธ symlink ใน package: $package" >&2
      exit 1
    fi
    mapfile -t hashes < <(
      find -P "$package" -mindepth 1 -maxdepth 1 -type d -printf '%T@ %f\n' |
        sort -nr | awk '$2 ~ /^[0-9a-f]{16}$/ { print $2 }' |
        while IFS= read -r name; do
          [[ -d "$package/$name/run" && ! -L "$package/$name" ]] && printf '%s\n' "$name"
        done
    )
    if ((${#hashes[@]} > KEEP)); then
      for old in "${hashes[@]:KEEP}"; do
        remove_candidate "$package/$old"
      done
    fi
  done < <(find -P "$builddir" -mindepth 1 -maxdepth 1 -type d -print0)

  # Legacy layout: build/<package>-<hash> เป็น directory โดยตรง
  declare -A legacy_kept=()
  while IFS=$'\t' read -r package_name name; do
    [[ -n "$name" ]] || continue
    kept_for_package=${legacy_kept[$package_name]:-0}
    if ((kept_for_package < KEEP)); then
      legacy_kept[$package_name]=$((kept_for_package + 1))
    else
      remove_candidate "$builddir/$name"
    fi
  done < <(
    find -P "$builddir" -mindepth 1 -maxdepth 1 -type d -printf '%T@\t%f\n' |
      awk -F '\t' '$2 ~ /^.+-[0-9a-f]{16}$/ { name=$2; package=name; sub(/-[0-9a-f]{16}$/, "", package); print package "\t" name "\t" $1 }' |
      sort -t$'\t' -k1,1 -k3,3nr -k2,2r |
      cut -f1,2
  )
done < <(find -P "$TARGET_REAL" -type d -name build -print0)

after=$(free_mb)
if ((DRY == 1)); then
  printf 'dry-run: จะลบ %d dir, ประเมิน ~%d MB (ว่าง %d MB) keep=%d target=%s\n' \
    "$removed" "$((freed_kb / 1024))" "$before" "$KEEP" "$TARGET_REAL"
else
  printf 'ลบ %d dir, คืน ~%d MB (ว่าง %d MB -> %d MB) keep=%d target=%s\n' \
    "$removed" "$((freed_kb / 1024))" "$before" "$after" "$KEEP" "$TARGET_REAL"
  if ((after < 3072)); then
    echo "พื้นที่เหลือ < 3G — ถ้ายังไม่พอ ใช้ cargo clean เต็ม (rebuild ทั้งหมด)" >&2
  fi
fi
