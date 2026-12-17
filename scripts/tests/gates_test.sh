#!/usr/bin/env bash
# สัญญา (contract) ของเกตคุณภาพ รันด้วย: bash scripts/tests/gates_test.sh
#
# สัญญา:
#   - เกต headless (scripts/verify.sh) ไม่ build โค้ด GUI และไม่รอ desktop
#   - เกต desktop (scripts/verify-desktop.sh) เป็นสคริปต์และ job ของตัวเอง
#   - dependency graph ค่าเริ่มต้นไม่มี crate ของ GPUI / windowing / GPU
#   - CI รันสองเกตเป็น step อิสระ (ไม่มี `wait` และไม่มี `depends_on`)
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
pass() { echo "ok:   $*"; }

HEADLESS=scripts/verify.sh
DESKTOP=scripts/verify-desktop.sh
PIPELINE=.buildkite/pipeline.yml

# 1. เกต headless
if [ -x "$HEADLESS" ]; then pass "$HEADLESS is executable"; else fail "$HEADLESS missing or not executable"; fi
if grep -v '^\s*#' "$HEADLESS" | grep -qE -- '--all-features|--features|desktop'; then
    fail "$HEADLESS commands must not enable features or run desktop"
else
    pass "$HEADLESS enables no features"
fi

# 2. เกต desktop แยกออกจากกัน
if [ -x "$DESKTOP" ]; then pass "$DESKTOP is executable"; else fail "$DESKTOP missing or not executable"; fi
if grep -q -- '--features desktop' "$DESKTOP" 2>/dev/null; then
    pass "$DESKTOP builds the desktop feature"
else
    fail "$DESKTOP must build with --features desktop"
fi

# 3. dependency graph ค่าเริ่มต้นไม่มี crate ของ GUI / GPU / windowing
tree_out="$(cargo tree --workspace -e normal --prefix none 2>/dev/null)" || tree_out=""
if [ -z "$tree_out" ]; then
    fail "cargo tree produced no dependency graph; cannot check for GUI crates"
fi
gui_hits="$(printf '%s\n' "$tree_out" | awk '{print $1}' | sort -u \
    | grep -E '^(gpui|gpui-|wgpu|naga|wayland|x11|xkbcommon|winit|cosmic-text|ashpd)' || true)"
if [ -n "$tree_out" ] && [ -z "$gui_hits" ]; then
    pass "default graph has no GUI crates"
else
    fail "default graph pulls GUI crates: $(echo "$gui_hits" | tr '\n' ' ')"
fi

# 4. CI รันเกตเป็น step อิสระ
if [ -f "$PIPELINE" ]; then
    if grep -v '^\s*#' "$PIPELINE" | grep -qE '^\s*-\s*wait\s*:?\s*(~\s*)?$|^\s*wait\s*:?\s*(~\s*)?$'; then
        fail "$PIPELINE has a wait step (it would block later gates)"
    else
        pass "$PIPELINE has no wait step"
    fi
    if grep -v '^\s*#' "$PIPELINE" | grep -q 'depends_on'; then
        fail "$PIPELINE declares depends_on (gates must not block each other)"
    else
        pass "$PIPELINE declares no depends_on"
    fi
    commands="$(grep -v '^\s*#' "$PIPELINE")"
    printf '%s\n' "$commands" | grep -q 'scripts/verify.sh' && pass "$PIPELINE runs headless gate" || fail "$PIPELINE does not run $HEADLESS"
    printf '%s\n' "$commands" | grep -q 'scripts/verify-desktop.sh' && pass "$PIPELINE runs desktop gate" || fail "$PIPELINE does not run $DESKTOP"
else
    fail "$PIPELINE missing"
fi

# 5. just เปิดให้เรียกเกต desktop ได้
if grep -qE '^verify-desktop:' justfile 2>/dev/null; then
    pass "justfile has verify-desktop"
else
    fail "justfile has no verify-desktop recipe"
fi

echo
if [ "$failures" -eq 0 ]; then
    echo "all gate contracts hold"
else
    echo "$failures gate contract(s) failed"
    exit 1
fi
