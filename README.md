# blik

A fast, keyboard-driven image viewer and light organizer for Linux/Wayland.

blik opens a picture instantly, lets you riffle through a folder (next/previous, lazy-loaded), gives a
grid overview of a directory, does structural quick-edits (crop, rotate, resize, flip, convert), and
culls by moving files into target folders with a keypress. It is deliberately NOT a raster editor
(that is GIMP/Krita) and NOT a photo-management DAM.

Status: v0.2 released; v0.3 (grid) built. A fast viewer exists - background-prefetch riffle, zoom / pan /
rotate, fixed-scale modes, EXIF orientation, SVG (plus optional HEIF/AVIF) - alongside keystroke CULL (trash
/ move / copy into target bins, marks + batch + single-level undo) and a virtualized thumbnail GRID overview
(Enter toggles it; keyboard cursor nav + cull from the grid). All keys are a TOML-configurable command map.
See DESIGN.md for scope and decisions, ROADMAP.md for order, HANDOFF.md to get oriented.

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
- Keys: arrows / hjkl navigate, +/- or scroll zoom, f fit, 0 / shift+0 cycle scale mode, r / shift+r rotate,
  p play/pause, i info overlay, drag to pan, Enter grid overview, q quit. Cull: Delete trash (u undo),
  1-9 move the current/marked image into target bin N (shift+1-9 copy), m mark. Rebind under `[keys.viewer]`
  / `[keys.grid]`; tune the grid decode pool under `[perf]` in the config.

Name: Czech "blik", a flash of light.
