#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo fmt --all -- --check
# Vendored GPUI benchmark/test targets belong to the upstream Zed workspace and
# require assets and dev-dependencies that are intentionally not vendored here.
cargo check --workspace --all-features
cargo test --workspace \
  --exclude gpui-pre-platform \
  --exclude gpui-pre-linux \
  --exclude gpui-pre-wgpu \
  --exclude gpui-pre-windows
cargo clippy --workspace --all-features \
  --exclude gpui-pre-platform \
  --exclude gpui-pre-linux \
  --exclude gpui-pre-wgpu \
  --exclude gpui-pre-windows \
  -- -D warnings
cargo run -p base-gpui-thumbnail --features gpui-render --example render_probe
