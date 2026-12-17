# Contributing to bl1z

## Setup

Requires Rust 1.90 or newer (`rust-version` in `Cargo.toml`).

```bash
git clone https://github.com/bl1nk-bot/bl1z.git
cd bl1z
scripts/verify.sh   # headless gate; same as `just verify` if you have just
```

The desktop app needs GPUI system libraries. Check or install them with `scripts/setup-gpui-env.sh --check` (or `--install`), then run `scripts/verify-desktop.sh`.

## Gates

| Gate | Command | Blocks merge |
|---|---|---|
| headless | `scripts/verify.sh` | yes |
| desktop | `scripts/verify-desktop.sh` | separate job, does not block headless |

Criteria and measurements are in [docs/PERF.md](docs/PERF.md). Rules for agents and contributors are in [AGENTS.md](AGENTS.md).

## Changes

- Record every user-visible change in [CHANGELOG.md](CHANGELOG.md) under `[Unreleased]`.
- Add or update tests for behavior you change.
- Run the headless gate before you open a pull request.
- Commit messages: Conventional Commits are recommended (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`), but wording is not a merge gate. Do not rewrite a PR history only to match this.

## Pull requests

Use [.github/PULL_REQUEST_TEMPLATE.md](.github/PULL_REQUEST_TEMPLATE.md). Include the commands you ran and their results, and say what you did not verify.

## Code

- `rustfmt` and `clippy -D warnings` must pass.
- `pub` items need doc comments with `# Arguments`, `# Returns` and `# Examples` as described in [docs/guides/REVIEW.md](docs/guides/REVIEW.md) and [docs/guides/STYLE.md](docs/guides/STYLE.md). Private items do not need them.
- Comments say why, not what. Do not add decorative separators.

## Issues and security

- Bugs and feature requests: GitHub Issues on `bl1nk-bot/bl1z`.
- Vulnerabilities: do not open a public issue. See [SECURITY.md](SECURITY.md).
