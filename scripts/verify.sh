#!/usr/bin/env bash
# Headless gate: no GUI, no GPU, no windowing system libraries.
# `just verify` and the Buildkite headless step call this script.
# The desktop gate is scripts/verify-desktop.sh and does not block this one.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
bash scripts/tests/gates_test.sh
