#!/usr/bin/env bash
# Single quality gate: `just verify` and CI both call this script.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo fmt --all -- --check
cargo check --workspace --all-features
# Vendored GPUI crates are not workspace members (see root Cargo.toml), so they
# are exercised only through their real dependency path below.
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo run -p base-gpui-thumbnail --features gpui-render --example render_probe
