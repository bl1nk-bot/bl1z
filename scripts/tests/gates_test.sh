#!/usr/bin/env bash
# Contract tests for the quality gates. Run: bash scripts/tests/gates_test.sh
#
# Contract:
#   - headless gate (scripts/verify.sh) never builds GUI code and never blocks on desktop
#   - desktop gate (scripts/verify-desktop.sh) is its own script and job
#   - the default dependency graph contains no GPUI / windowing / GPU crates
#   - CI runs the two gates as independent steps (no `wait`, no `depends_on`)
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
pass() { echo "ok:   $*"; }

HEADLESS=scripts/verify.sh
DESKTOP=scripts/verify-desktop.sh
PIPELINE=.buildkite/pipeline.yml

# 1. headless gate
if [ -x "$HEADLESS" ]; then pass "$HEADLESS is executable"; else fail "$HEADLESS missing or not executable"; fi
if grep -v '^\s*#' "$HEADLESS" | grep -qE -- '--all-features|--features|desktop'; then
    fail "$HEADLESS commands must not enable features or run desktop"
else
    pass "$HEADLESS enables no features"
fi

# 2. desktop gate is separate
if [ -x "$DESKTOP" ]; then pass "$DESKTOP is executable"; else fail "$DESKTOP missing or not executable"; fi
if grep -q -- '--features desktop' "$DESKTOP" 2>/dev/null; then
    pass "$DESKTOP builds the desktop feature"
else
    fail "$DESKTOP must build with --features desktop"
fi

# 3. default dependency graph has no GUI / GPU / windowing crates
gui_hits="$(cargo tree --workspace -e normal --prefix none 2>/dev/null \
    | awk '{print $1}' | sort -u \
    | grep -E '^(gpui|gpui-|wgpu|naga|wayland|x11|xkbcommon|winit|cosmic-text|ashpd)' || true)"
if [ -z "$gui_hits" ]; then
    pass "default graph has no GUI crates"
else
    fail "default graph pulls GUI crates: $(echo "$gui_hits" | tr '\n' ' ')"
fi

# 4. CI runs the gates as independent steps
if [ -f "$PIPELINE" ]; then
    if grep -qE '^\s*-\s*wait\s*$|^\s*wait\s*:?\s*$' "$PIPELINE"; then
        fail "$PIPELINE has a wait step (it would block later gates)"
    else
        pass "$PIPELINE has no wait step"
    fi
    if grep -v '^\s*#' "$PIPELINE" | grep -q 'depends_on'; then
        fail "$PIPELINE declares depends_on (gates must not block each other)"
    else
        pass "$PIPELINE declares no depends_on"
    fi
    grep -q 'scripts/verify.sh' "$PIPELINE" && pass "$PIPELINE runs headless gate" || fail "$PIPELINE does not run $HEADLESS"
    grep -q 'scripts/verify-desktop.sh' "$PIPELINE" && pass "$PIPELINE runs desktop gate" || fail "$PIPELINE does not run $DESKTOP"
else
    fail "$PIPELINE missing"
fi

# 5. just exposes the desktop gate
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
