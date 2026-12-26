#!/usr/bin/env bash
# ที่ทำงาน Rust/GPUI แบบสะอาด: โค้ดอยู่บนเครื่อง (mount) — image มีแค่เครื่องมือ + system lib
#
# ย้ายเครื่อง: ติดตั้ง docker แล้วรันสคริปต์นี้ได้เลย ไม่ต้องลง lib เพิ่ม
# cache (registry + target) อยู่ใน volume จึงไม่กิน repo และไม่ต้องโหลดใหม่ทุกครั้ง
#
# ใช้:
#   docker/run.sh                                   # เข้า shell ที่ /work
#   docker/run.sh cargo check -p mylist --features desktop
#   docker/run.sh cargo test -p mylist-core
set -euo pipefail

IMAGE="${BL1Z_DEV_IMAGE:-bl1z-dev}"
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO="$(cd -- "$SCRIPT_DIR/.." && pwd)"
HOST_UID="$(id -u)"
HOST_GID="$(id -g)"

if [ ! -f "$REPO/Cargo.toml" ]; then
    echo "docker/run.sh: $REPO ไม่ใช่รากของ workspace (ไม่พบ Cargo.toml)" >&2
    exit 1
fi

if ! command -v docker >/dev/null 2>&1; then
    echo "docker/run.sh: ไม่พบคำสั่ง docker" >&2
    exit 1
fi

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
    echo "→ build image $IMAGE (ครั้งแรกครั้งเดียว; context มีแค่ docker/)…" >&2
    docker build -q -t "$IMAGE" -f "$SCRIPT_DIR/dev.Dockerfile" "$SCRIPT_DIR" >/dev/null
fi

# volume ของ cache ต้องเป็นเจ้าของเดียวกับผู้ใช้บนเครื่อง ไม่งั้น cargo เขียนไม่ได้
ensure_volume() {
    local volume="$1"
    docker volume inspect "$volume" >/dev/null 2>&1 || docker volume create "$volume" >/dev/null
    if ! docker run --rm --user 0:0 --entrypoint sh -v "$volume:/v" "$IMAGE" \
        -c '[ "$(stat -c %u /v)" = "'"$HOST_UID"'" ]' >/dev/null 2>&1; then
        echo "→ เตรียม volume $volume ให้เป็นเจ้าของ uid $HOST_UID" >&2
        docker run --rm --user 0:0 --entrypoint sh -v "$volume:/v" "$IMAGE" \
            -c "chown -R $HOST_UID:$HOST_GID /v" >/dev/null
    fi
}
ensure_volume bl1z-cargo
ensure_volume bl1z-target

# -t เฉพาะเมื่อมี terminal จริง (ให้ใช้ในสคริปต์/CI ได้)
tty_flags=()
[ -t 1 ] && tty_flags=(-t)

exec docker run --rm -i "${tty_flags[@]}" \
    --user "$HOST_UID:$HOST_GID" \
    -e HOME=/tmp \
    -e HOST_UID="$HOST_UID" \
    -e CARGO_HOME=/cargo \
    -e CARGO_TARGET_DIR=/target \
    -v "$REPO:/work" \
    -v bl1z-cargo:/cargo \
    -v bl1z-target:/target \
    -w /work \
    "$IMAGE" "$@"
