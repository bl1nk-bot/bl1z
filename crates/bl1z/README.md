# bl1z

`bl1z` is the formula engine and CLI package in the repository's four-crate Cargo workspace. It provides tokenization, parsing, AST evaluation, formula values, contexts, built-in functions, optimization, caching, diagnostics, serialization, and the plugin system.

## Use as a library

Add the published package to your application:

```toml
[dependencies]
bl1z = "0.2.16"
```

For a local workspace dependency:

```toml
[dependencies]
bl1z = { path = "../bl1z" }
```

The public library API includes `tokenize`, `parse`, `evaluate`, `Context`, `FunctionRegistry`, and `Value`.

## CLI

From the repository root:

```bash
cargo run -p bl1z -- --help
cargo run -p bl1z -- eval '1 + 2 * 3'
cargo run -p bl1z -- repl
cargo run -p bl1z -- functions
```

Install the binary into Cargo's bin directory with:

```bash
./scripts/install.sh
# or
cargo install --path crates/bl1z --root "$HOME/.cargo" --force
```

## Package-specific development commands

```bash
cargo check -p bl1z --all-targets
cargo test -p bl1z
cargo test -p bl1z --doc
cargo run -p bl1z --example basic
cargo run -p bl1z --example advanced
cargo bench -p bl1z
```

The workspace-wide quality gate covers all four packages:

```bash
just verify
```

## Workspace ownership

- `bl1z` owns formula parsing and evaluation, including the built-in registry and formula cache.
- `base-rs` owns typed Base/Dataview values and exposes a `base_rs::formula` facade.
- `base-view` owns filesystem-backed views and its editor adapter.
- `markdown-editor` owns in-memory egui editing state.

See [`../../docs/bl1z-integration.md`](../../docs/bl1z-integration.md) and [`../../docs/function-ownership.md`](../../docs/function-ownership.md) for the integration boundary.
