#!/usr/bin/env bash
# ถ่ายภาพหน้าจอของ Mylist แบบ headless (ไม่ต้องมีจอ/X server) — ใช้ทำภาพเดโม/โปรโมต
#
# ตัวอย่าง:
#   tools/demo/shots.sh                        # ภาพชุดมาตรฐาน 3 ภาพ (preview/edit) ที่ 2x
#   tools/demo/shots.sh --scale 3 --size 1600x1000
#   tools/demo/shots.sh --vault ~/notes --note "ยินดีต้อนรับ.md"
#   tools/demo/shots.sh --shots preview-th,preview-en,edit-th
#   tools/demo/shots.sh --theme "Tokyo Night" --mode dark   # ภาพธีมอื่น/โหมดสว่าง
#
# ต้องมี: cargo + ระบบที่สร้าง GPU adapter แบบ headless ได้
#   Linux: mesa-vulkan-drivers (lavapipe)  → sudo apt install mesa-vulkan-drivers
#   macOS: ใช้ Metal ได้เลย
set -euo pipefail

OUT="demo/shots"
VAULT=""
NOTE=""
SCALE="2"
SIZE="1400x900"
SHOTS="preview-th,preview-en,edit-th"
DLOPEN_FONTCONFIG="0"
KEEP_PPM="0"
THEME=""
MODE=""

while [ $# -gt 0 ]; do
  case "$1" in
    --out) OUT="$2"; shift 2 ;;
    --vault) VAULT="$2"; shift 2 ;;
    --note) NOTE="$2"; shift 2 ;;
    --scale) SCALE="$2"; shift 2 ;;
    --size) SIZE="$2"; shift 2 ;;
    --shots) SHOTS="$2"; shift 2 ;;
    --theme) THEME="$2"; shift 2 ;;
    --mode) MODE="$2"; shift 2 ;;
    --dlopen-fontconfig) DLOPEN_FONTCONFIG="1"; shift ;;
    --keep-ppm) KEEP_PPM="1"; shift ;;
    -h|--help) sed -n '2,14p' "$0"; exit 0 ;;
    *) echo "ไม่รู้จัก option: $1" >&2; exit 2 ;;
  esac
done

WIDTH="${SIZE%x*}"
HEIGHT="${SIZE#*x}"

# ---------- 1) vault ตัวอย่าง (สร้างให้ถ้าไม่ได้ระบุ) ----------
if [ -z "$VAULT" ]; then
  VAULT="$(mktemp -d)"
  trap 'rm -rf "$VAULT"' EXIT
  cat > "$VAULT/ยินดีต้อนรับ.md" <<'MD'
---
title: ยินดีต้อนรับ
tags:
  - mylist
  - เดโม
status: draft
---

# ยินดีต้อนรับสู่ Mylist

โน้ตทั้งหมดเป็นไฟล์ **Markdown ธรรมดา** บนเครื่องคุณ — ไม่มี cloud ไม่มีบัญชี
ลิงก์ไป [[โปรเจกต์]] และ [[โปรเจกต์|โครงการแรก]]

<callout icon="💡" color="yellow_bg">
	<p>หนึ่งบรรทัดคือหนึ่งบล็อก — แก้ในไฟล์ได้ตรง ๆ</p>
</callout>

| งาน | สถานะ |
| --- | --- |
| Preview | เสร็จ |
| บันทึกด้วย Ctrl+S | เสร็จ |

- [x] เปิด vault จากโฟลเดอร์
- [ ] เขียนโน้ตแรกของวันนี้
MD
  cat > "$VAULT/โปรเจกต์.md" <<'MD'
---
title: โปรเจกต์
owner: bl1nk
due: 2026-01-15
---

# โปรเจกต์

ตาราง property อยู่บน frontmatter ของไฟล์นี้เอง
MD
fi
[ -n "$NOTE" ] || NOTE="ยินดีต้อนรับ.md"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
[ -d "$VAULT" ] && VAULT="$(cd "$VAULT" && pwd)"

# ---------- 2) ตัวแปลงภาพ ----------
to_png() {
  local ppm="$1" png="$2"
  if command -v magick >/dev/null 2>&1; then magick "$ppm" "$png"
  elif command -v convert >/dev/null 2>&1; then convert "$ppm" "$png"
  elif command -v pnmtopng >/dev/null 2>&1; then pnmtopng "$ppm" > "$png"
  elif command -v sips >/dev/null 2>&1; then sips -s format png "$ppm" --out "$png" >/dev/null
  else return 1
  fi
}

# ---------- 3) ถ่ายทีละภาพ ----------
[ -n "${CARGO_HOME:-}" ] || export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
[ "$DLOPEN_FONTCONFIG" = "1" ] && export RUST_FONTCONFIG_DLOPEN=1

IFS=',' read -r -a list <<< "$SHOTS"
built=0
for shot in "${list[@]}"; do
  case "$shot" in
    preview-th) PREVIEW=1; LOCALE=th ;;
    preview-en) PREVIEW=1; LOCALE=en ;;
    edit-th)    PREVIEW=0; LOCALE=th ;;
    edit-en)    PREVIEW=0; LOCALE=en ;;
    *) echo "ข้าม shot ที่ไม่รู้จัก: $shot" >&2; continue ;;
  esac

  ppm="$OUT/$shot.ppm"
  png="$OUT/$shot.png"

  # build ครั้งแรกครั้งเดียว (ครั้งถัดไป cargo ใช้ของเดิม)
  if [ "$built" = "0" ]; then
    echo "→ build (ครั้งแรกจะนานหน่อย)…"
    cargo build -p mylist --features desktop >/dev/null
    built=1
  fi

  echo "→ ถ่ายภาพ: $shot (${WIDTH}x${HEIGHT} @${SCALE}x, locale=$LOCALE, preview=$PREVIEW)"
  env_args=(
    "MYLIST_SCREENSHOT=$ppm"
    "MYLIST_SHOT_VAULT=$VAULT"
    "MYLIST_SHOT_NOTE=$NOTE"
    "MYLIST_SHOT_LOCALE=$LOCALE"
    "MYLIST_SHOT_WIDTH=$WIDTH"
    "MYLIST_SHOT_HEIGHT=$HEIGHT"
    "MYLIST_SHOT_SCALE=$SCALE"
  )
  [ "$PREVIEW" = "1" ] && env_args+=("MYLIST_SHOT_PREVIEW=1")
  [ -n "$THEME" ] && env_args+=("MYLIST_SHOT_THEME=$THEME")
  [ -n "$MODE" ] && env_args+=("MYLIST_SHOT_MODE=$MODE")
  set +e
  env "${env_args[@]}" \
    cargo test -p mylist --features desktop-test \
      screenshot_tests::screenshot_writes_ppm_when_asked -- --nocapture >/dev/null
  status=$?
  set -e

  if [ ! -f "$ppm" ]; then
    echo "✗ ไม่ได้ไฟล์ภาพ (cargo test exit=$status) — เครื่องนี้ยังเรนเดอร์ headless ไม่ได้" >&2
    echo "  Linux: sudo apt install mesa-vulkan-drivers   (แล้วลองใหม่)" >&2
    exit 1
  fi

  if to_png "$ppm" "$png"; then
    [ "$KEEP_PPM" = "1" ] || rm -f "$ppm"
    printf '  ✓ %s (%s)\n' "$png" "$(du -h "$png" | cut -f1)"
  else
    printf '  ✓ %s (ไม่พบตัวแปลง ppm→png; ใช้ไฟล์ ppm นี้)\n' "$ppm"
  fi
done

echo
echo "เสร็จ — ภาพทั้งหมดอยู่ที่ $OUT"
ls -1 "$OUT" 2>/dev/null | sed 's/^/  /'
