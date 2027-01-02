#!/usr/bin/env bash
# ติดตั้ง bl1z จาก GitHub Releases (Linux, macOS) โดยไม่ต้องใช้ sudo
#
#   scripts/install.sh                       # release ล่าสุดที่มีไฟล์ของระบบนี้ (รวม prerelease)
#   VERSION=<tag> scripts/install.sh         # ระบุ tag
#   PREFIX=/usr/local scripts/install.sh     # ลง binary ที่อื่น (ค่าเริ่มต้น ~/.local)
#   scripts/install.sh --source              # บิลด์จากซอร์สในรีโพนี้ (เฉพาะ CLI/TUI)
set -euo pipefail

repo="bl1nk-bot/bl1z"
prefix="${PREFIX:-$HOME/.local}"

die() { echo "error: $*" >&2; exit 1; }

if [ "${1:-}" = "--source" ]; then
  cd "$(dirname "$0")/.."
  exec cargo install --path apps/bl1z-app --bin bl1z --root "$prefix" --locked --force
fi
[ $# -eq 0 ] || die "unknown option: $1"

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) asset='linux-amd64\.tar\.gz' ;;
  Linux-aarch64 | Linux-arm64) asset='linux-arm64\.tar\.gz' ;;
  Darwin-arm64) asset='macos-arm64\.zip' ;;
  Darwin-x86_64) asset='macos-x64\.zip' ;;
  *) die "unsupported system: $(uname -s) $(uname -m)" ;;
esac

api="https://api.github.com/repos/$repo/releases"
if [ -n "${VERSION:-}" ]; then api="$api/tags/$VERSION"; else api="$api?per_page=20"; fi
json="$(curl -fsSL "$api")" || die "cannot read releases of $repo"
url="$(printf '%s' "$json" |
  grep -o '"browser_download_url": *"[^"]*"' | cut -d'"' -f4 |
  grep -m1 "/bl1z-[^/]*-$asset\$" || true)"
[ -n "$url" ] || die "no release of $repo has a file for this system yet (build with --source)"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
file="${url##*/}"
curl -fsSL "$url" -o "$tmp/$file" || die "cannot download $url"

# ไม่ติดตั้งไฟล์ที่ตรวจ checksum ไม่ได้
curl -fsSL "$url.sha256" -o "$tmp/sums" 2>/dev/null ||
  curl -fsSL "${url%/*}/SHA256SUMS" -o "$tmp/sums" 2>/dev/null ||
  die "the release has no checksum for $file"
want="$(awk -v f="$file" '$2 == f || $2 == "*" f { print $1 }' "$tmp/sums")"
if command -v sha256sum >/dev/null; then got="$(sha256sum "$tmp/$file")"; else got="$(shasum -a 256 "$tmp/$file")"; fi
[ -n "$want" ] && [ "$want" = "${got%% *}" ] || die "checksum mismatch for $file"

mkdir -p "$prefix/bin"
case "$file" in
  *.tar.gz)
    tar -xzf "$tmp/$file" -C "$tmp" bl1z
    install -m755 "$tmp/bl1z" "$prefix/bin/bl1z"
    apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
    mkdir -p "$apps"
    printf '[Desktop Entry]\nType=Application\nName=bl1z\nExec="%s" --gui\nCategories=Office;\n' \
      "$prefix/bin/bl1z" >"$apps/bl1z.desktop"
    ;;
  *.zip)
    mkdir -p "$HOME/Applications"
    ditto -x -k "$tmp/$file" "$tmp/app"
    rm -rf "$HOME/Applications/bl1z.app"
    mv "$tmp/app/bl1z.app" "$HOME/Applications/bl1z.app"
    ln -sf "$HOME/Applications/bl1z.app/Contents/MacOS/bl1z" "$prefix/bin/bl1z"
    ;;
esac

echo "installed $file -> $prefix/bin/bl1z"
case ":$PATH:" in
  *":$prefix/bin:"*) ;;
  *) echo "add to your shell profile: export PATH=\"$prefix/bin:\$PATH\"" ;;
esac
