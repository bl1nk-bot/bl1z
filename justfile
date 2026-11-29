set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

# Run the complete quality gate.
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

# Run all workspace tests.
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

# Run the base-view desktop application.
run-base-view *args:
    cargo run -p base-view -- {{args}}

# Run the bl1z formula engine CLI.
run-bl1z *args:
    cargo run -p bl1z -- {{args}}

# Remove Cargo build artifacts.
clean:
    cargo clean

# Create a source archive and its SHA-256 checksum.
package:
    rm -f base-rs-workspace.zip base-rs-workspace.zip.sha256
    zip -qr base-rs-workspace.zip . -x '.git/*' 'target/*' '*.swp' '*.swo'
    unzip -t base-rs-workspace.zip
    sha256sum base-rs-workspace.zip | tee base-rs-workspace.zip.sha256
