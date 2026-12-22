# Mesmer Glass

**Version 0.1.0**

A COSMIC panel applet: a liquid-glass lens for the panel and applet menus. It is a port of
[liquidGL](https://github.com/naughtyduk/liquidGL) (MIT, © naughtyduk) to a libcosmic applet
with wgpu.

## Build

```sh
cargo build --release
```

The build uses libcosmic pinned to `3479b2f` (git dependency), so it needs network access on first build.

## Install (manual)

```sh
install -Dm755 target/release/mesmer-glass-applet ~/.local/bin/mesmer-glass-applet
```

Add `mesmer-glass` to the COSMIC panel's applet list (Settings → Panel → Applets).

## Credits

- liquidGL by naughtyduk (MIT); the shader approach is ported from it.
- libcosmic and COSMIC by System76 and contributors (MPL-2.0 / GPL-3.0, see upstream).

## Licence

MIT. See `LICENSE` and `LICENSE-liquidGL`.
