# blik

A fast culling viewer for pictures and videos, keyboard-driven, for Linux/Wayland (D-181).

blik opens a picture, riffles through its folder, shows the folder as a grid beside a folder tree,
and sorts files into target folders by single keys, with an undo that goes all the way back. It
plays videos in the same window through libmpv, one or many side by side, compares pictures pane by
pane, and makes smaller, converted or cleaned copies. It is deliberately NOT a raster editor (that is
GIMP/Krita) and NOT a photo-management DAM.

**[MANUAL.md](MANUAL.md) is the manual**: every part, every setting, every command and its keys
(installed as `/usr/share/doc/blik/MANUAL.md`). In blik `?` lists the keys of what is on screen and
`:` finds a command by name.

What it costs, measured: against six other viewers blik 0.4.1 opened slowest and used the most
memory, and tied for the fastest next image. BENCHMARKS.md has the numbers since, the raw CSV and
the charts are in bench/.

For work on blik itself: DESIGN.md (scope and decisions), ROADMAP.md (the order), TASKS.md (open
work), docs/HISTORY.md (the releases), HANDOFF.md (to get oriented).

Name: Czech "blik", a flash of light.

## Build / run
- `cargo build --release`, then `target/release/blik <file...|dir>`. `blik --version` names the
  features a build has, `blik --help` every flag.
- `cargo build --release --features heif,libwebp` adds HEIC/AVIF decoding (the system `libheif`)
  and lossy WebP output (the system `libwebp`); the default build has lossless JPEG edits
  (libjpeg-turbo), AVIF output (`avif-out`), JPEG XL viewing (`jxl`, the system libjxl), the IPC
  socket (`ipc`), http:// pictures (`http`) and the toolbar's icons (`chrome-icons`, the Phosphor
  font; words without it). `--no-default-features` is the minimal pure-Rust build.
- JPEG XL goes through blik's own module `libblik_jxl.so` (in /usr/lib/blik, or beside a dev
  build's binary; `cargo build --release -p blik-jxl` builds it), opened at the first JPEG XL, so
  blik itself links no libjxl: when a libjxl upgrade moves its library, JPEG XL pictures say
  "JPEG XL paused: ... (a blik rebuild brings it back)" and `--version` adds `jxl-paused`, while
  everything else runs. Comic archives need the system libarchive, opened at the first book.
- Package it (Arch): `just build` stages `dist/` and runs makepkg, then
  `sudo pacman -U dist/blik-*.pkg.tar.zst`. Bare `just` lists the recipes.

  | `dist/PKGBUILD` `_preset=` | features | needs besides the toolkit |
  |---|---|---|
  | `all` (the default) | turbo avif-out heif libwebp png-squeeze jxl ipc http chrome-icons wasm video comics | libjpeg-turbo, libheif, libwebp, libdeflate, libjxl, mpv, libarchive |
  | `default` | cargo's default: all but heif, libwebp and wasm | libjpeg-turbo, libdeflate, libjxl, mpv, libarchive |
  | `minimal` | none: the pure-Rust viewer | nothing |

  `_features=(...)` lists features exactly and overrides the preset.

## Known limits
- A picture on a network mount (sshfs, NFS, SMB) opens after its whole file is read (a 7.5 MB photo
  35-49 ms over sshfs here, 1.7 ms from the local disk; B-89). Its folder is not watched.
- A screenshot of a video is mpv's own: under libmpv mpv renders it in software, without HDR tone
  mapping, so an HDR video's screenshot is brighter than the window shows it, and the status line
  says so (D-387; blik's own tone-mapped one is T-410).

## Licence
GPL-3.0-or-later (`COPYING`, D-129). Its dependencies keep their own licences.
