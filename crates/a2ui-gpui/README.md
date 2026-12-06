# a2ui-gpui (vendored fork)

Our own pinned copy of the A2UI GPUI renderer, vendored from
[`Liangdi/a2ui`](https://github.com/Liangdi/a2ui) `crates/gpui`. It lives inside
the bl1z workspace on purpose: upstream ships it as a **standalone workspace**
with its own `Cargo.lock` because `gpui 0.2.2` pins `cocoa =0.26.0`, which
conflicts with `dioxus`. bl1z has no dioxus, so we take ownership, drop the
standalone `[workspace]`, and share the single bl1z lockfile.

## Layers

- `a2ui-base` (crates.io) — A2UI v1.0 protocol/model/catalog/processor. **No GUI
  dependency**; safe for core crates.
- this crate — the GPUI renderer. Depends on `gpui` + `gpui-component` +
  `a2ui-image`, all behind the `backend` feature.

## Build

The renderer is behind the `backend` feature:

```sh
cargo check -p a2ui-gpui --features backend
```

GPUI needs system windowing/dev libraries. On Debian/Ubuntu:

```sh
sudo apt-get install -y \
  libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev wayland-protocols \
  libx11-dev libxcb1-dev \
  libfontconfig1-dev libfreetype-dev \
  pkg-config clang cmake
```

A headless container without these cannot build this crate; build it on a
desktop/CI image that has them. Without `--features backend` the crate compiles
as an empty shell (only `a2ui-base` is pulled in).
