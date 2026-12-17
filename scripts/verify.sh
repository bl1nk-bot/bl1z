#!/usr/bin/env bash
# เกต headless: ไม่มี GUI, GPU หรือ windowing system library
# `just verify` และ step headless ของ Buildkite เรียกสคริปต์นี้
# เกต desktop คือ scripts/verify-desktop.sh และไม่บล็อกเกตนี้
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
bash scripts/tests/gates_test.sh
