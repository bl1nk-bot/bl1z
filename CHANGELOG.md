# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `bl1z` CLI and terminal UI following the CLI reference: files, daily notes, search, tasks, tags, links, properties, templates, `.base` queries, bookmarks, file history, themes, plugins and commands that drive the running app. Run `bl1z help`. Sync and Publish (planned Pro features), CSS snippets and the Electron developer commands report `coming soon`. The terminal UI has the documented shortcuts and suggestion mode; `history:open` shows a file recovery view and `dev:screenshot` captures the window (X11).
- **breaking:** plugin manifests are `plugin.yaml` (no more `plugin.json`) with a `kind` field (`formula`, the default, `icons` or `theme`); icon packs and theme plugins (Zed theme JSON files) are installed, enabled and removed with the same plugin commands.
- `ROADMAP.md` (milestone 0.1.0-alpha) and user documentation in `docs/th/`.
- Unfinished things now answer `coming soon` (`paneType=split|window`, JavaScript `eval`, registry installs, the Agent panel, unknown view types); fixed `theme` failing on the default theme, `file=` not finding attachments, and unclear errors for core plugins.
- Fixed: unsaved text is saved when the window closes or the app restarts; one note with broken properties no longer breaks search, rename or tables; `property:set` keeps comments and key order; Bases dates use local time; tag checks work without `#`; link updates are kept in history; app search runs in the background; embedded tables read the vault once.
- Settings open in their own window, with categories on the left.
- `fonts` command and interface/note font pickers in Settings (installed fonts on each OS).
- All crates moved to Rust edition 2024.
- Base embeds in note preview (`![[x.base]]`, `![[x.base#View]]`, ```` ```base ```` blocks); `note.` display names in table headers; kanban cards show the `order` values.
- `.base` formulas: date, text, number and list methods (via `base-rs`), date arithmetic, `.length`, `value`/`acc` in `map`/`filter`/`reduce`, `file.links` / `file.backlinks`; `bl1z open` shows `.base` files as tables; formula errors only count rows that are shown.
- Settings page (gear button) with search and sub-pages; right-click menu in the file tree (rename, icon, move to trash).
- Fixed: panels stacking, search box not focused, no "no matches" message, default themes missing from the list, Enter in any input inserting a newline into the note, keyboard focus on buttons and rows, and `editor.autocomplete` / `editor.font_size` having no effect.
- `scripts/install.sh` / `uninstall.sh` (Linux, macOS) and `install.ps1` / `uninstall.ps1` (Windows) install from GitHub Releases with checksum verification; `install.sh --source` builds the CLI from the repository.
- Packaging for `0.1.0-alpha.1`: Linux and macOS packaging scripts, a Nix flake, a container image and a Helm chart that runs CLI commands against a vault volume. No downloadable builds are published yet.
- Desktop: icon-only toolbars with tooltips, rounder iOS-like surfaces, and an icon picker for notes, folders and tables (right-click in the file tree or click the icon beside the title).
- Icon packs are a plugin kind; the built-in core plugins are Fluent Color, Fluent Emoji and Fluent filled (all MIT). Extra packs are `kind: icons` plugins.
- Desktop: a file and folder sidebar (notes and `.base`/`.csv`/`.tsv` tables), an Open folder button, and the open file's name in the header.
- Desktop: note tabs, saved workspaces, recent files, local file history, a command line interface toggle in the theme panel, and reloading a note changed outside the app.
- Desktop: `Ctrl+Shift+D` opens today's daily note.

### Changed

- **breaking:** `bl1z` with no command opens the terminal UI when run from a terminal or a pipe (it still evaluates formulas); launched from the desktop it opens the window. `bl1z --gui` forces the window.
- **breaking:** `bl1z plugins` moved to the `bl1z-plugins` binary (crate `plugin`); `bl1z eval` no longer loads installed plugins, pass them with `-p`.
- **breaking:** the `bl1z` app and CLI are one binary now (package `mylist`): `bl1z eval|repl|functions|plugin <คำสั่ง>`; running `bl1z` with no command opens the app. The `bl1z` crate is a library only, and the `bl1z-plugins` binary is removed (use `bl1z plugin ...`).

## [0.3.0] - 2026-12-20

### Changed
- **Workspace tooling**: Updated CI, installation, contributor commands and documentation for the four-crate workspace (`bl1z`, `base-rs`, `base-view`, and `markdown-editor`).
- **Publishing**: Release automation now reads the version from `crates/bl1z/Cargo.toml` and publishes only `bl1z` with `cargo publish -p bl1z`.
- **Source archives**: `just package` now creates a tracked-only `git archive` tarball instead of archiving the working tree.

## [0.2.16] - 2026-08-05

### Added
- **CLI Binary**: New `bl1z` binary with `eval`, `repl`, `functions`, and `plugins` subcommands (cargo-style exit codes: 0 = ok, 1 = eval error, 2 = usage error).
- **JSON Plugins**: Manifest-driven function registration via `load_json_plugin` / `JsonPlugin`, with engine-version pinning. Script functions delegate to external interpreters (python3, python3.11-13, node, deno, bun) via JSON on stdin/stdout.
- **Plugin Store**: CLI management of installed plugins (`~/.bl1z/plugins`, overridable with `BL1Z_PLUGINS_DIR`) — `install`, `link`, `list`, `enable`, `disable`.
- **Plugin Contract**: `proto/bl1z_plugin.proto` defines plugin interfaces; runtime consumes plugin JSON directly.
- **Plugin Examples**: `math_extra`, `string_utils`, and `obsidian_like` manifests with Python script functions under `examples/plugins/`.

### Changed
- **Docs**: Thai documentation reorganized into `docs/th/`; learnings archived.
- **CI**: Added crates.io publish workflow; version-bump tooling (`scripts/bump-versions.sh`, `.bump-version.json`).
- **Dependencies**: `jiff` and the rust-dependencies group updated (dependabot #44–#48).

### Removed
- Stale duplicate sources: `src/value_main.rs`, `src/value_pr26.rs`, `src/builtins/higher_order_original.rs`, `acp.yaml`.

## [0.2.15] - 2026-06-17

### Added
- **Lambda & Higher-Order Functions**: Added support for lambda expressions `(x) => x * 2` and functions like `map`, `filter`, `reduce`, `sort`, `group_by`, `unique`.
- **User-Defined Functions**: New syntax `fn name(params) = expression` to define reusable functions within the context.
- **Advanced Data Types**: Native support for `DateTime` (jiff), `Duration`, `Set`, and `Range`.
- **DateTime Literals**: Added `@` operator for date literals (e.g., `@2024-01-01`).
- **Set Operations**: New built-in functions for sets: `set_union`, `set_intersection`, `set_difference`, and `set_in`.
- **Math Extensions**: Added `pi()`, `round()`, `ceil()`, `floor()`, `sqrt()`, `pow()`, `sin()`, `cos()`, `tan()`, and `random()`.
- **String Extensions**: Added `trim()`, `trim_start()`, `trim_end()`, `split()`, `replace()`, and `substring()`.
- **Serialization**: Added `serde` support for `Value`, `Expr`, and `Context` behind the `serialization` feature gate.
- **Context Snapshot**: `Context::to_json()` and `Context::from_json()` for state persistence.
- **Caching**: Added `FormulaCache` for efficient LRU caching of parsed expressions.
- **Plugin SDK**: Foundation for external plugins with `Plugin` trait and `PluginManager`.
- **Sequence Expressions**: Support for multiple expressions separated by semicolons `;`.

### Changed
- **Lexer**: Added tokens for `@`, `=>`, `fn`, `=`, and `;`.
- **Value**: Added variants for `DateTime`, `Duration`, `Set`, and `Range`.
- **Builtins**: Organized into category-specific modules (`math.rs`, `string.rs`, `sets.rs`, `higher_order.rs`).

### Fixed
- **Higher-Order Functions**: Optimized registry passing to prevent unnecessary clones during iteration.
- **Clippy**: Resolved `cloned_ref_to_slice_refs` warnings with `std::slice::from_ref`.

### Changed
- **Date Builtins**: `now()` and `date()` return native `Value::DateTime` instead of `Value::String`.
- **Date Input**: `year()`, `month()`, `day()`, `date_add()`, `date_diff()` accept both `Value::DateTime` and `Value::String`.
- **Error Messages**: All builtins now report expected vs received types (e.g., `abs ต้องการ Number แต่ได้ String`).
- **Version**: Bumped from `0.2.0` to `0.2.15`.

### Optimization (Phase 14)
- **AST Optimizer** (`src/optimizer.rs`): Constant folding, algebraic identities (`x+0`, `x*1`, `x*0`, `--x`), string concat folding, comparison folding.
- **`evaluate_optimized()`**: New entry point that runs the optimizer before evaluation.
- **Benchmarks**: 11 criterion benchmarks covering arithmetic, complex expressions, arrays, nested functions, dates, maps, access chaining, HOF, UDF vs lambda, formula cache, and advanced types.

### Error Recovery (Phase 15)
- **`parse_with_recovery()`**: Collects all parse errors instead of fail-fast, skipping to next semicolon.
- **`EngineConfig`**: Configurable limits — `max_formula_length` (default 10,000), `max_depth` (default 100), `max_time_ms` (optional timeout).
- **`evaluate_with_config()`** and `parse_with_config()`: Config-aware evaluation and parsing.
- **Timeout**: Uses `std::time::Instant` to enforce time limits (checked every 1,000 eval steps).
- **Error Code E901**: Recovery errors for partial parse results.

### Documentation
- **PGO Guide** (`docs/PGO.md`): Profile-Guided Optimization workflow for bl1z.
- **Bilingual Docs**: Thai translations for all project-facing documentation.

## [0.2.0] - 2026-05-18

### Added
- **Access Chaining**: Dot notation (`obj.prop`) and bracket indexing (`arr[0]`) for nested data access
- **Chained Access**: Full support for mixed chains like `users[0].name`, `config.db.host`, `a.b[0].c.d`
- **Context Scoping**: Parent chain variable resolution — child scopes inherit parent variables and can shadow them without mutation
- **Context Utilities**: `Context::with_parent()`, `Context::get_all()`, `Context::depth()` for nested scope management
- **Error Codes**: `E207` (PropertyNotFound), `E208` (IndexOutOfBounds) for access errors
- **Test Infrastructure**: Extracted 169 tests to `src/lib_tests.rs`, renamed to `{subject}_{scenario}_{expected_outcome}` convention
- **pretty_assertions**: Added dev-dependency for diff output on test failures

### Changed
- **Parser**: Replaced string-concatenation dot hack with proper `parse_postfix()` method supporting recursive access chains
- **Evaluator**: Replaced `name.split('.')` hack with dedicated `PropertyAccess`/`IndexAccess` evaluation
- **Context**: Internal storage changed from `HashMap` to `BTreeMap` for deterministic iteration
- **Context**: Now uses `Rc<Context>` for parent chain sharing (clone-safe, zero-copy parent references)
- **FormulaError**: Added `PartialEq` derive for test assertions

### Fixed
- 4 pre-existing test failures: error code mismatch (`E401` → `E501`) for function type errors
- 1 snapshot test: `array_function_wrong_type` snapshot updated to match actual error code

### Breaking Changes
- **Context**: `Context` no longer implements `Default` via derive (uses explicit impl). Clone behavior changed — clones share parent via `Rc`, not deep copy.
- **Internal**: `Expr::Variable` no longer supports dot notation (e.g., `user.score` is now `PropertyAccess`, not `Variable("user.score")`). This only affects code matching on `Expr` variants directly.

## [0.1.0] - 2026-05-07

### Added
- **Core bl1z**: Complete implementation of lexer, parser, AST, and evaluator
- **Data Types**: Support for Number, String, Bool, Null, Array, and Map types
- **Array Literals**: Syntax `[1, 2, 3]` with nested array support
- **Map Literals**: Syntax `{key: "value"}` for object-like data structures
- **Collection Functions**: `sum()`, `avg()`, `min()`, `max()`, `join()`, `count()` for arrays
- **Date/Time Functions**: `now()`, `date()`, `date_diff()`, `year()`, `month()`, `day()` using jiff library
- **String Functions**: `len()`, `upper()`, `lower()`, `contains()`, `starts_with()`, `ends_with()`
- **Math Functions**: `abs()`, `min()`, `max()` for numbers
- **Logic Functions**: `if()` conditional function
- **Performance Tools**: Benchmarking with Criterion, profiling utilities
- **Error Handling**: Comprehensive error reporting with span information and Thai language messages
- **Testing**: Extensive unit tests, integration tests, and snapshot tests for error formatting
- **CI/CD**: GitHub Actions workflow with automated testing, formatting, and linting

### Changed
- **Date Library**: Replaced `chrono` with pure Rust `jiff` library (v0.2) for better performance and no C dependencies
- **Build Optimization**: Added release profile with LTO, codegen-units=1, and stripping for optimal binary size

### Technical Details
- **Zero-cost abstractions** with efficient AST evaluation
- **Extensible architecture** via function registry system
- **Strong type safety** with runtime validation
- **Memory safe** - no unsafe code
- **Performance focused** - <10μs for typical evaluations

### Dependencies
- `jiff = "0.2"` - Pure Rust date/time library
- `criterion = "0.5"` - Benchmarking framework
- `insta = "1.34"` - Snapshot testing

### Compatibility
- **Rust**: 1.70+ (MSRV - Minimum Supported Rust Version)
- **Platforms**: All platforms supported by Rust toolchain
- **No C dependencies** - Pure Rust implementation

---

## Types of changes
- `Added` for new features
- `Changed` for changes in existing functionality
- `Deprecated` for soon-to-be removed features
- `Removed` for now removed features
- `Fixed` for any bug fixes
- `Security` in case of vulnerabilities
