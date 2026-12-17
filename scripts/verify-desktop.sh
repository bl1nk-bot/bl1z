#!/usr/bin/env bash
# เกต desktop: โค้ดหน้าต่าง GPUI และ GPUI renderer ต้องมี system library ของ GPUI
# (scripts/setup-gpui-env.sh --check) รันเป็น job แยก และไม่บล็อกเกต headless
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo check -p bl1z-app --features desktop
cargo check --tests -p bl1z-app --features desktop
cargo clippy -p bl1z-app --features desktop --all-targets -- -D warnings
cargo test -p base-gpui-thumbnail --features gpui-render

# exit 2 = ไม่มี graphics adapter บน agent นี้: ข้าม probe, ล้มเหลวกรณีอื่นทั้งหมด
set +e
cargo run -q -p base-gpui-thumbnail --features gpui-render --example render_probe
code=$?
set -e
if [ "$code" -eq 2 ]; then
    echo "no graphics adapter on this agent; render probe skipped"
elif [ "$code" -ne 0 ]; then
    exit "$code"
fi
