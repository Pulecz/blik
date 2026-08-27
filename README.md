# blik

A fast, keyboard-driven image viewer and light organizer for Linux/Wayland.

blik opens a picture instantly, lets you riffle through a folder (next/previous, lazy-loaded), gives a
grid overview of a directory, does structural quick-edits (crop, rotate, resize, flip, convert), and
culls by moving files into target folders with a keypress. It is deliberately NOT a raster editor
(that is GIMP/Krita) and NOT a photo-management DAM.

Status: v0.1.x in progress. A working viewer exists - fast open + background-prefetch riffle, zoom / pan /
rotate, fixed-scale modes, EXIF orientation, a TOML-configurable command keymap, and SVG (plus optional
HEIF/AVIF). See DESIGN.md for scope and decisions, ROADMAP.md for order, HANDOFF.md to get oriented.

## Build / run
- `cargo build --release`, then `blik <file-or-dir>` (a file opens its folder positioned at that image).
- `cargo build --release --features heif` adds HEIC/AVIF decoding (needs the system `libheif`); the default
  build is pure-Rust and needs no C libraries.
- Keys: arrows / hjkl navigate, +/- zoom, f fit, r rotate, 1-4 scale modes, q quit. Rebind under
  `[keys.viewer]` in `~/.config/blik/config.toml`.

Name: Czech "blik", a flash of light.
