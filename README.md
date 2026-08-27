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
- `cargo build --release`, then `blik <file...|dir>`: one file riffles its folder positioned at it, several
  files are a playlist (mpv-style), a directory opens its images. `--single` opens just one file (no folder
  scan); `--verbose` prints what it opened.
- `cargo build --release --features heif` adds HEIC/AVIF decoding (needs the system `libheif`); the default
  build is pure-Rust and needs no C libraries.
- Package it (Arch): `make build` stages `dist/` and runs makepkg, then
  `sudo pacman -U dist/blik-*.pkg.tar.zst`. Bare `make` lists targets.
- `blik init` writes a complete, commented default config to `~/.config/blik/config.toml` (or
  `$BLIK_CONFIG_HOME`). Editing it is optional - blik runs on the built-in defaults with no config file.
- Keys: arrows / hjkl navigate, +/- or scroll zoom, f fit, r / shift+r rotate, 0-4 scale modes,
  p play/pause, i info overlay, drag to pan, q quit. Rebind under `[keys.viewer]` in the config.

Name: Czech "blik", a flash of light.
