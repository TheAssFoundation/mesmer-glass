# Mesmer Glass

**Version 0.5.0**

A COSMIC panel applet that sets the glass of the Mesmerize desktop. The Mesmerize compositor draws the
glass, so every change shows on the desktop itself. (The test preview of 0.1 to 0.2.1, a wgpu port of
[liquidGL](https://github.com/naughtyduk/liquidGL), was removed in 0.2.2; it is in the Git history.)

- **Material**: the 48 materials of Mineral Glass in seven groups by look. A click changes the glass
  at once. The three animated ones (Slime, Riptide, Retro) are not ported yet and are greyed.
  With LabradoriteGL chosen, "Play sweep" lets its flash travel by itself (store key `sweep`, on by default).
- **Lens**: refraction (up to 0.300), magnify (0.5 to 2), colour fringe, tilt, reveal and shadow are kept in the shared store
  `net.mesmerize.Glass` (cosmic-config, version 1), which the Mesmerize compositor reads.
  Magnify needs compositor mz28 or later (mz24 to mz27 always enlarge twice). Solid stones (granite, basalt,
  malachite and the like) let nothing through, so refraction and magnify do not show on them.
- **Frost** and **Glass opacity** are COSMIC's own values, the same ones as in Settings → Appearance
  (`frosted` and `alpha_map` of the dark and the light theme). The applet and Settings move each other;
  there is no second copy.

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

- liquidGL by naughtyduk (MIT): the LiquidGL look and its parameters come from it.
- libcosmic and COSMIC by System76 and contributors (MPL-2.0 / GPL-3.0, see upstream).

## Licence

MIT. See `LICENSE` and `LICENSE-liquidGL`.
