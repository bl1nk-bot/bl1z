#!/usr/bin/env bash
# ห่อ binary เป็น bl1z.app (ลงลายเซ็นแบบ ad-hoc ไม่ได้ notarize) แล้ว zip
#   scripts/package-macos.sh 0.1.0 arm64
set -euo pipefail
cd "$(dirname "$0")/.."
version="${1:?ต้องระบุ version}"
arch="${2:?ต้องระบุ arch}"
app="dist/bl1z.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp target/release/bl1z "$app/Contents/MacOS/bl1z"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>bl1z</string>
  <key>CFBundleIdentifier</key><string>io.github.bl1nk-bot.bl1z</string>
  <key>CFBundleExecutable</key><string>bl1z</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
codesign --force --deep --sign - "$app"
(cd dist && ditto -c -k --keepParent bl1z.app "bl1z-$version-macos-$arch.zip" && shasum -a 256 "bl1z-$version-macos-$arch.zip" > "bl1z-$version-macos-$arch.zip.sha256")
rm -rf "$app"
ls -lh dist
