# blik

![blik's logo: a cat whose ears are two mountains, with two yellow eyes](crates/blik/assets/blik-128.png)

blik is a fast, keyboard-driven viewer for pictures and videos that also sorts them, for Linux. It was vibecoded: pulec had it
written by Claude Opus 4.8, Claude Fable 5, Claude Fable 5.2, Claude Opus 5.5 and Claude Opus 5.6, following
[llm_slop_rules](https://github.com/Pulecz/llm_slop_rules). The macOS version is by a Mac user, with Claude Opus 5.6. No human
wrote any of it line by line. Treat it as potentially dangerous: it may contain hallucinated code.

Bug reports and pull requests go to https://github.com/Pulecz/blik/issues. For a security problem, which stays private, do
what `SECURITY.md` says.

Supported: Arch Linux on Wayland. There is no release and no package yet, you build it yourself (Install, below). Licence:
GPL-3.0-or-later (`LICENSE`). The design and every decision: `DESIGN.md`; what it defends against, what not, and what nobody
has checked yet: `SECURITY.md`.

blik opens a picture, riffles through its folder, shows the folder as a grid, as rows or as a list
beside a folder tree, and sorts files into folders by single keys, with 100 steps of undo.
Everything it does is in its menus too, with the key beside it. It
plays videos in the same window through libmpv, one or many side by side, compares pictures pane by
pane, and makes smaller, converted or cleaned copies. It is deliberately NOT a raster editor (that is
GIMP/Krita) and NOT a photo-management DAM.

[![Four videos playing side by side in one blik window](docs/media/film.jpg)](docs/media/film.webm)

The film (40 seconds, no sound, a click opens it): from picture to picture, the facts about one, the folder tree, two pictures
sorted into numbered folders and one of them back, the grid, two pictures compared, a video, four videos. The line at the
bottom names each key.

| | |
|---|---|
| ![A castle filling the window under a menu bar and a row of buttons](docs/media/viewer.jpg) One picture, with the toolbar; without it the picture has the whole window. | ![Twenty-two thumbnails beside a folder tree](docs/media/grid.jpg) Enter: the folder as a grid, and t: the folder tree. |
| ![Two folders of the tree carry the numbers 1 and 2; a line says that the last picture was moved](docs/media/sort.jpg) 1 moved the last picture into the folder with that number; u takes it back. | ![The same coast twice, once with a darker sky, under a row of buttons with words](docs/media/compare.jpg) d: two pictures side by side, zoomed and moved together. |
| ![Four videos in one window, the first with its buttons and its time line](docs/media/tiles.jpg) Shift+W: videos side by side, each with its own controls. | ![A list of files with a small picture, name, type, pixels, size, date and stars in each line](docs/media/details.jpg) The folder as a list; a click on a heading sorts by it. |

The pictures and videos in them are CC0 or in the public domain; `bench/sets/SOURCES.toml` and `SOURCES-videos.toml` name
their authors. `just demo` makes all of it again.

**[MANUAL.md](MANUAL.md) is the manual**: every part, every setting, every command and its keys
(installed as `/usr/share/doc/blik/MANUAL.md`). In blik `?` lists the keys of what is on screen and
`:` finds a command by name.

For work on blik itself: DESIGN.md (scope and decisions), ROADMAP.md (the order), TASKS.md (open
work), docs/HISTORY.md (the releases), HANDOFF.md (to get oriented).

Name: Czech "blik", a flash of light.

## Why not swayimg, qView or Geeqie
blik exists for one way of working: riffle through a folder, and send each file to one of nine numbered folders with a single
key. Who wants a viewer that people wrote and read takes one of the others.

XnView MP inspired blik; no code was taken from it.

| | blik | [swayimg](https://github.com/artemsen/swayimg) | [qView](https://github.com/jurplel/qView) | [Geeqie](https://github.com/BestImageViewer/geeqie) |
|---|---|---|---|---|
| a 17.7 MP photo on screen (B-87, 2026-11-24) | 91 ms (0.6.122) | 141 ms (5.7) | 117 ms (7.1) | not measured since 2026-09 |
| the next one (B-87, 2026-11-24) | 29 ms (0.6.122) | 36 ms (5.7) | 35 ms (7.1) | not measured since 2026-09 |
| the first screen of a grid of 10,000 (B-87, 2026-11-24) | 233 ms (0.6.122) | 403 ms (5.7) | no grid | not measured |
| most memory while opening a photo, three PCs (B-30, 2026-10-26) | 222 to 288 MiB (0.6.51) | 211 to 232 MiB (5.6) | not measured | not measured |
| ... a small one or a set of formats (B-30, 2026-10-26) | 233 to 292 MiB (0.6.51) | 114 to 183 MiB (5.6) | not measured | not measured |
| move to a numbered folder | keys 1 to 9, 100 steps of undo (D-018, D-061) | with a Lua script ([CONFIG.md](https://github.com/artemsen/swayimg/blob/master/CONFIG.md)) | no ([source](https://github.com/jurplel/qView)) | a sort bar, one step of undo ([source](https://github.com/BestImageViewer/geeqie/blob/master/src/bar-sort.cc)) |
| videos | in the same window, through libmpv (D-182) | no ([README](https://github.com/artemsen/swayimg)) | no ([source](https://github.com/jurplel/qView)) | a still picture, played by another program ([README](https://github.com/BestImageViewer/geeqie)) |
| on the console, without a compositor | no | yes, DRM ([README](https://github.com/artemsen/swayimg)) | no | no |
| Windows, macOS | no | no | yes ([builds](https://github.com/jurplel/qView/releases)) | macOS ([README](https://github.com/BestImageViewer/geeqie)) |

B-numbers are rows of `BENCHMARKS.md`, with the machine, the command and the raw file of each; D-numbers are decisions in
`DESIGN.md`. All timings are warm medians on one desktop PC. Slower than its neighbours: blik on a network disk loses most
(123 ms, B-87), and its first version was the slowest of seven to open.

## Install
**There is no release and no package yet.** The first one, an alpha, comes after a look for security holes at everything that
is new since 0.7.0 (`SECURITY.md`). Until then blik is built from its source.

blik is made for Wayland. On a desktop with X11 it works too, but videos are decoded by the processor and there is no HDR.

**Arch Linux and what is built on it.** These lines make a package, run its tests and install it. That
took 6 minutes on a PC with 16 cores (0.8.7, 2026-12-31), and it needs 5 GB of disk:

    sudo pacman -S --needed base-devel git just
    git clone --depth 1 https://github.com/Pulecz/blik.git
    cd blik && just dist
    cd dist && makepkg -si

`sudo pacman -R blik` removes it again.

**Nix**, with flakes on: `nix run github:Pulecz/blik -- PICTURE`. On another distribution than NixOS, with Nvidia's own
driver, blik draws with the processor.

**Windows 10 and 11, macOS:** versions to try, not supported ones. How to build them is below.

**Debian, Ubuntu, Fedora, openSUSE:** their packages come with the first release. They are made by the recipes in `pkg/`, which
need a release's tag. Debian 12 and Ubuntu before 26.04 have libraries too old for blik.

## Build / run
- `cargo build --release`, then `target/release/blik <file...|dir>`. `blik --version` names the
  features a build has, `blik --help` the everyday flags and `blik --help all` every one.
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
- On Arch, `just build` makes a package: it stages `dist/` and runs makepkg, then
  `sudo pacman -U dist/blik-*.pkg.tar.zst`. Bare `just` lists the recipes.

  `_preset=` in `dist/PKGBUILD` picks the features and with them what the package needs:

  | `_preset=` | features | needs besides the toolkit |
  |---|---|---|
  | `all` (the default) | turbo avif-out heif libwebp png-squeeze jxl ipc http chrome-icons wasm video comics | libjpeg-turbo, libheif, libwebp, libdeflate, libjxl, mpv, libarchive |
  | `default` | cargo's default: all but heif, libwebp and wasm | libjpeg-turbo, libdeflate, libjxl, mpv, libarchive |
  | `minimal` | none: the pure-Rust viewer | nothing |

  `_features=(...)` lists features exactly and overrides the preset.

## Windows
A version to try, not a supported one. There is no zip to download yet, it comes with the first release. MANUAL.md chapter 20
says what differs. blik.exe is not signed: a PC with Smart App Control on refuses it.

To build it on Windows you need [Rust](https://rustup.rs) with Microsoft's C++ build tools, which its installer
offers. In a copy of this repo:

    cargo build --release -p blik --no-default-features --features chrome-icons,http,video,comics

`target\release\blik.exe` then runs by itself. For videos and comic books put the `lib` folder of the zip beside it. This
build has no HEIC, AVIF or JPEG XL, no lossless JPEG turns and no plugins: they need libraries that Windows does not have.

The whole zip, with that `lib` folder, comes from `bash scripts/windows-zip.sh` on Linux with podman: 24 libraries from
their pinned sources, then blik, all in one container; 10 minutes the first time, about 1 after that.

## macOS
A version to try, not a supported one, and there is no package. MANUAL.md chapter 21 says what differs. With
[MacPorts](https://www.macports.org), in a copy of this repo:

    sudo port install rust cargo pkgconfig libjpeg-turbo libdeflate libjxl libheif webp mpv
    cargo build --release -p blik --features heif,libwebp
    cargo build --release -p blik-jxl

With [Homebrew](https://brew.sh) the first line is `brew install rust pkgconf jpeg-turbo libdeflate jpeg-xl libheif webp mpv`;
GitHub builds and tests blik that way. `target/release/blik` then runs from there; elsewhere it needs
`libblik_jxl.dylib` beside it, for JPEG XL. mpv is for videos and can be left out.

## Known limits
- A picture on a network mount (sshfs, NFS, SMB) opens after its whole file is read (a 7.5 MB photo
  35-49 ms over sshfs here, 1.7 ms from the local disk; B-89). Its folder is not watched.
- A screenshot of a video is mpv's own: under libmpv mpv renders it in software, without HDR tone
  mapping, so an HDR video's screenshot is brighter than the window shows it, and the status line
  says so (D-387; blik's own tone-mapped one is T-410).
- A password in an address (`https://user:password@host/...`) can be read in the list of running programs (`ps`) as long as
  blik runs, and it stands in the log you ask for with `--log-file`, which only you can read. The manual, chapter 12, has
  more.
- On Debian 13 and Ubuntu 26.04 (mpv before 0.42 with ffmpeg before 8.1) a server that gets your `--http-header-fields` for a
  video can send blik on to another server, and that one gets them too.

## Licence
GPL-3.0-or-later (`LICENSE`, D-129). Its dependencies keep their own licences. Built into the program are egui's fonts
(Ubuntu Light under the Ubuntu Font Licence 1.0, Noto Emoji under the OFL 1.1, Hack and emoji-icon-font under the MIT licence)
and the Phosphor icons (MIT); their texts are in `crates/blik/assets/`.
