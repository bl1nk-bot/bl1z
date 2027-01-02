#!/usr/bin/env bash
# ห่อ binary ที่บิลด์แล้ว (target/release/bl1z) เป็น .tar.gz และ .deb (Ubuntu/Debian)
#   scripts/package-linux.sh 0.1.0
set -euo pipefail
cd "$(dirname "$0")/.."
version="${1:?ต้องระบุ version}"
arch="$(dpkg --print-architecture)"
mkdir -p dist
tar -czf "dist/bl1z-$version-linux-$arch.tar.gz" -C target/release bl1z

root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
install -Dm755 target/release/bl1z "$root/usr/bin/bl1z"
mkdir -p "$root/DEBIAN" "$root/usr/share/applications"
cat > "$root/usr/share/applications/bl1z.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=bl1z
Comment=Tables and notes with formulas
Exec=bl1z --gui
Categories=Office;
DESKTOP
cat > "$root/DEBIAN/control" <<CONTROL
Package: bl1z
Version: ${version/-/\~}
Architecture: $arch
Maintainer: bl1z Team
Depends: libc6, libfontconfig1, libfreetype6, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libx11-6, libx11-xcb1, libxcb1, libvulkan1, libasound2 | libasound2t64, libssl3 | libssl3t64
Recommends: mesa-vulkan-drivers, fonts-noto-color-emoji
Description: Table and note app with formulas
CONTROL
dpkg-deb --root-owner-group --build "$root" "dist/bl1z-$version-$arch.deb"
(cd dist && sha256sum bl1z-* > SHA256SUMS)
ls -lh dist
