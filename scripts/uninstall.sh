#!/usr/bin/env bash
# ถอน bl1z ที่ติดตั้งด้วย install.sh (ใช้ PREFIX เดียวกับตอนติดตั้ง)
#
#   scripts/uninstall.sh           # เอาโปรแกรมออก เก็บการตั้งค่าไว้
#   scripts/uninstall.sh --purge   # ลบการตั้งค่าและปลั๊กอินด้วย (ไม่แตะ vault)
set -euo pipefail

prefix="${PREFIX:-$HOME/.local}"
purge=0
case "${1:-}" in
  "") ;;
  --purge) purge=1 ;;
  *) echo "error: unknown option: $1" >&2; exit 1 ;;
esac

rm -f "$prefix/bin/bl1z" "${XDG_DATA_HOME:-$HOME/.local/share}/applications/bl1z.desktop"
rm -rf "$HOME/Applications/bl1z.app"
if [ "$purge" -eq 1 ]; then
  rm -rf "${XDG_CONFIG_HOME:-$HOME/.config}/bl1z" "$HOME/.bl1z/plugins"
  echo "removed bl1z, settings and plugins"
else
  echo "removed bl1z (settings kept, use --purge to delete them)"
fi
