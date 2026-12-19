#!/usr/bin/env bash
# Quality gate เดียว: `just verify` และ Buildkite เรียก script นี้
# ใช้ `--no-render` เพื่อข้าม GPUI render probe (host ที่ไม่มี graphics adapter)
set -euo pipefail
run_render=1
for arg in "$@"; do
    case "$arg" in
        --no-render) run_render=0 ;;
        *) echo "unknown argument: $arg" >&2; exit 2 ;;
    esac
done

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

# GPUI 0.3 (all-features) ใช้ API ที่เสถียรตั้งแต่ Rust 1.100; ต่ำกว่านั้นจะล้มที่
# gpui-macros ด้วย error ที่อ่านไม่ออก จึงหยุดตรงนี้พร้อมบอกวิธีแก้
# ตรวจคอมไพเลอร์ตัวเดียวกับที่ cargo จะใช้ (cargo เคารพ RUSTC ถ้าตั้งไว้)
min_minor=100
rustc_version="$("${RUSTC:-rustc}" --version)"
minor="$(echo "$rustc_version" | sed -E 's/^rustc 1\.([0-9]+)\..*/\1/')"
if ! [ "$minor" -ge "$min_minor" ] 2>/dev/null; then
    echo "verify.sh ต้องใช้ Rust 1.${min_minor} ขึ้นไป (GPUI 0.3) แต่เจอ: ${rustc_version}" >&2
    echo "แก้: rustup update stable หรือตั้ง RUSTUP_TOOLCHAIN เป็นเวอร์ชันที่ใหม่กว่า" >&2
    exit 1
fi

cargo fmt --all -- --check
cargo check --workspace --all-features
# vendored GPUI crates ไม่อยู่ใน workspace members (ดู root Cargo.toml)
# จึงถูกตรวจผ่าน dependency path จริงเท่านั้น
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
if [ "$run_render" = 1 ]; then
    cargo run -p base-gpui-thumbnail --features gpui-render --example render_probe
fi
