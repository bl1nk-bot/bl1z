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

# Type-check every package and target.
check:
    cargo check --workspace --all-targets

# Run all tests across the four workspace crates.
test:
    cargo test --workspace

# Run clippy as an error-enforcing quality gate.
clippy:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

# Run formatting, compilation, tests and linting.
verify: fmt-check check test clippy

# Build every workspace package and target.
build:
    cargo build --workspace --all-targets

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

# ล้าง hash dir ของ cargo ที่เก่า เก็บ dir ล่าสุดของแต่ละ crate (ป้องกันดิสก์เต็ม)
clean-cache *args:
    scripts/clean-build-cache.sh "$@"
