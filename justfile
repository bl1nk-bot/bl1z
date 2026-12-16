set shell := ["bash", "-eu", "-o", "pipefail", "-c"]
set positional-arguments

# Run the complete workspace quality gate.
default: verify

# Format all Rust packages.
fmt:
    cargo fmt --all

# Check formatting without changing files.
fmt-check:
    cargo fmt --all -- --check

# Type-check every workspace production package and feature.
check:
    cargo check --workspace --all-features

# Run all tests across the four workspace crates.
test:
    cargo test --workspace --exclude gpui-pre-platform --exclude gpui-pre-linux --exclude gpui-pre-wgpu --exclude gpui-pre-windows

# Run clippy as an error-enforcing quality gate.
clippy:
    cargo clippy --workspace --all-features --exclude gpui-pre-platform --exclude gpui-pre-linux --exclude gpui-pre-wgpu --exclude gpui-pre-windows -- -D warnings

# Run the Base/vault contract tests directly.
base-contract:
    cargo test -p base-view --test dataset_contract
    cargo test -p base-gpui-thumbnail

# Execute the real offscreen GPUI rendering path and create the probe PNG.
embed-probe:
    cargo run -p base-gpui-thumbnail --features gpui-render --example render_probe

# Full quality gate plus the Base/GPUI execution path.
verify-embed: fmt-check check test clippy base-contract embed-probe

# Run formatting, compilation, tests and linting.
verify: fmt-check check test clippy

# Build every workspace production package and feature.
build:
    cargo build --workspace --all-features

# Run the bl1z CLI.
run-bl1z *args:
    cargo run -p bl1z -- "$@"

# Run the base-view desktop application.
run-base-view *args:
    cargo run -p base-view -- "$@"

# Publish only the crates.io package owned by this repository.
publish-bl1z:
    cargo publish -p bl1z

# Create a source archive from tracked files only.
package:
    rm -f bl1z-workspace.zip bl1z-workspace.zip.sha256
    git archive --format=zip --prefix=bl1z-workspace/ --output=bl1z-workspace.zip HEAD
    unzip -tq bl1z-workspace.zip >/dev/null
    sha256sum bl1z-workspace.zip | tee bl1z-workspace.zip.sha256

# Remove Cargo build artifacts.
clean:
    cargo clean
