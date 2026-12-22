#!/usr/bin/env bash
# Quality gate เดียว: `just verify` และ Buildkite เรียก script นี้
# ใช้ `--no-render` เพื่อข้าม GPUI render probe (host ที่ไม่มี graphics adapter)
# บน Linux ที่ไม่มี /dev/dri และไม่มี DISPLAY/WAYLAND_DISPLAY จะข้าม render probe อัตโนมัติ
# probe exit 2 = renderer ใช้ไม่ได้ (ข้ามได้); exit code อื่นที่ไม่ใช่ 0 = fail
set -euo pipefail
run_render=1
if [ "$(uname -s)" = Linux ] && [ ! -e /dev/dri ] && [ -z "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
    run_render=0
fi
for arg in "$@"; do
    case "$arg" in
        --no-render) run_render=0 ;;
        *) echo "unknown argument: $arg" >&2; exit 2 ;;
    esac
done

# รันจาก root ของ repo เสมอ ไม่ว่าเรียกจากโฟลเดอร์ไหน (cargo และ path ใน script อ้างจาก root)
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo fmt --all -- --check
# check ทุก target แล้วกันไม่ให้ crate ไหนคอมไพล์ซ้ำ (ซ้ำแล้วบิ้วช้าลง)
# dev ครอบ build/test, bench ครอบ release (bench สืบจาก release)
for profile in dev bench; do
    cargo check --workspace --all-targets --all-features --profile "$profile" \
        --message-format=json-diagnostic-rendered-ansi \
        | python3 tools/check_duplicate_crates.py
done
# vendored GPUI crates ไม่อยู่ใน workspace members (ดู root Cargo.toml)
# จึงถูกตรวจผ่าน dependency path จริงเท่านั้น
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
# เครื่องมือ release (python): ตรวจว่า bump-versions.sh ยังปฏิเสธ mapping ที่ผิดรูปแบบ
python3 tools/test_bump_versions.py
python3 tools/test_check_duplicate_crates.py
# กัน drift: actions ต้องเป็น SHA, docker ต้องมี digest, toolchain/gpui ต้อง exact
python3 tools/check_pinning.py
if [ "$run_render" = 1 ]; then
    set +e
    cargo run -p base-gpui-thumbnail --features gpui-render --example render_probe
    probe_status=$?
    set -e
    if [ "$probe_status" = 2 ]; then
        echo "ข้าม render probe: ไม่มี renderer/GPU adapter ที่ใช้ได้" >&2
    elif [ "$probe_status" != 0 ]; then
        exit "$probe_status"
    fi
fi
