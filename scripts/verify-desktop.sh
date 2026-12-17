#!/usr/bin/env bash
# Desktop gate: GPUI window code and the GPUI renderer. Needs GPUI system libraries
# (scripts/setup-gpui-env.sh --check). Runs as its own job; it does not gate the headless gate.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo check -p bl1z-app --features desktop
cargo check --tests -p bl1z-app --features desktop
cargo clippy -p bl1z-app --features desktop --all-targets -- -D warnings
cargo test -p base-gpui-thumbnail --features gpui-render

# exit 2 = no graphics adapter on this agent: skip the probe, fail on anything else
set +e
cargo run -q -p base-gpui-thumbnail --features gpui-render --example render_probe
code=$?
set -e
if [ "$code" -eq 2 ]; then
    echo "no graphics adapter on this agent; render probe skipped"
elif [ "$code" -ne 0 ]; then
    exit "$code"
fi
