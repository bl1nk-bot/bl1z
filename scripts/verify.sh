#!/usr/bin/env bash
# Quality gate เดียว: `just verify` และ Buildkite เรียก script นี้
# ใช้ `--no-render` เพื่อข้าม GPUI render probe (host ที่ไม่มี graphics adapter)
# ถ้าไม่มี /dev/dri และไม่มี DISPLAY/WAYLAND_DISPLAY จะข้าม render probe อัตโนมัติ
set -euo pipefail
run_render=1
if [ ! -e /dev/dri ] && [ -z "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
    run_render=0
fi
for arg in "$@"; do
    case "$arg" in
        --no-render) run_render=0 ;;
        *) echo "unknown argument: $arg" >&2; exit 2 ;;
    esac
done

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo fmt --all -- --check
cargo check --workspace --all-features
# vendored GPUI crates ไม่อยู่ใน workspace members (ดู root Cargo.toml)
# จึงถูกตรวจผ่าน dependency path จริงเท่านั้น
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
if [ "$run_render" = 1 ]; then
    cargo run -p base-gpui-thumbnail --features gpui-render --example render_probe
fi
