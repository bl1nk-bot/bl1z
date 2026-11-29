# bl1z integration

- Source repository: https://github.com/bl1nk-bot/bl1z
- Imported source revision: `f82231d`
- Imported package version: `0.2.16`
- Workspace location: `crates/bl1z`
- Workspace packages: `bl1z`, `base-rs`, `base-view`, `markdown-editor`

## Integrated capabilities

The workspace now includes bl1z's lexer, parser, AST, evaluator, formula value model, context, function registry, built-ins, optimizer, cache, diagnostics, serialization, benchmarks, examples, CLI and plugin system.

## Ownership boundary

`bl1z` owns formula parsing and evaluation. `base-rs` owns the typed Base/Dataview value layer and exposes `base_rs::formula` as a facade that re-exports bl1z's engine API. `base-view` owns filesystem-backed views and `markdown-editor` owns in-memory egui editing state.

Formula runtime code must be added to `bl1z` or accessed through `base_rs::formula`; other crates must not introduce a second parser, evaluator, built-in registry or formula cache.

## Verification

The imported crate was first checked standalone, then checked as a workspace member. The workspace quality gate is:

```bash
# All four workspace crates
just verify

# bl1z-only commands
cargo test -p bl1z
cargo test -p bl1z --doc
cargo run -p bl1z --example basic
```

This runs formatting, workspace checking, all tests and clippy with warnings denied.
