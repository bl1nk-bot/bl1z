#!/usr/bin/env bash
# ห่อ "แอป" เป็นไฟล์เดียวที่ยกไปเครื่องปิดได้ (ไม่ต้องมี source/เน็ต/docker registry)
#
#   docker/pack.sh                 # version จาก git describe
#   docker/pack.sh 0.4.0           # กำหนด version เอง
#
# ผลลัพธ์:
#   dist/bl1z-<version>-linux-amd64.tar        ← docker load -i ไฟล์นี้ บนเครื่องปลายทาง
#   dist/bl1z-<version>-linux-amd64.tar.sha256
#   dist/bl1z-<version>-windows-amd64.zip      ← ถ้ารันบน Windows (หรือมี cargo ฝั่ง Windows)
#
# ทดสอบบนเครื่องปลายทาง (ไม่มีเน็ตก็ได้):
#   docker load -i bl1z-<version>-linux-amd64.tar
#   docker run --rm -it -v "$PWD/vault:/vault" -v "$PWD/config:/config" bl1z:<version>
#   # ถ่ายภาพโดยไม่ต้องมีจอ (มี Xvfb + lavapipe ใน image):
#   docker run --rm -v "$PWD/out:/out" bl1z:<version> --headless-shot /out/shot.png
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO="$(cd -- "$SCRIPT_DIR/.." && pwd)"
cd "$REPO"

VERSION="${1:-}"
if [ -z "$VERSION" ]; then
    VERSION="$(git describe --tags --always 2>/dev/null || echo 0.0.0-dev)"
    VERSION="${VERSION#v}"
fi

IMAGE="bl1z"
TAG="${VERSION}"
OUT="$REPO/dist"
mkdir -p "$OUT"

echo "→ build image $IMAGE:$TAG (multi-stage: build ข้างใน แล้ว final image มีแต่ binary)"
docker build \
    -f docker/app.Dockerfile \
    --build-arg RUST_IMAGE=rust:1-bookworm \
    -t "$IMAGE:$TAG" \
    -t "$IMAGE:latest" \
    .

case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*)
        # Windows: ส่งมอบเป็น .exe (ไม่ต้องใช้ docker บนเครื่องปลายทาง)
        echo "→ build .exe ด้วย cargo (Windows)"
        cargo build --release --locked -p bl1z-app --features desktop
        zip -j "$OUT/bl1z-$TAG-windows-amd64.zip" target/release/bl1z.exe
        (cd "$OUT" && sha256sum "bl1z-$TAG-windows-amd64.zip" > "bl1z-$TAG-windows-amd64.zip.sha256")
        ls -lh "$OUT" | sed 's/^/  /'
        exit 0
        ;;
esac

ARCHIVE="$OUT/bl1z-$TAG-linux-amd64.tar"
echo "→ docker save → $ARCHIVE"
docker save "$IMAGE:$TAG" -o "$ARCHIVE"
(cd "$OUT" && sha256sum "$(basename "$ARCHIVE")" > "$(basename "$ARCHIVE").sha256")

echo
echo "เสร็จ:"
ls -lh "$OUT" | sed 's/^/  /'
echo
echo "ทดสอบบนเครื่องปลายทาง:"
echo "  docker load -i $(basename "$ARCHIVE")"
echo "  docker run --rm -it -v \"\$PWD/vault:/vault\" -v \"\$PWD/config:/config\" $IMAGE:$TAG"
echo "  docker run --rm -v \"\$PWD/out:/out\" $IMAGE:$TAG --headless-shot /out/shot.png"
