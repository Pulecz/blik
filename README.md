# blik

![blik's logo: a cat whose ears are two mountains, with two yellow eyes](docs/media/logo.svg)

blik is a fast, keyboard-driven viewer for pictures and videos that also sorts them, for Linux. It was vibecoded: pulec had it
written by Claude Opus 4.8, Claude Fable 5, Claude Fable 5.2, Claude Opus 5.5 and Claude Opus 5.6, following
[llm_slop_rules](https://github.com/Pulecz/llm_slop_rules). The macOS version is by a Mac user, with Claude Opus 5.6. No human
wrote any of it line by line. Treat it as potentially dangerous: it may contain hallucinated code.

Mirror: [git.pulec.foo](https://git.pulec.foo/blik)

Bug reports and pull requests go to https://github.com/Pulecz/blik/issues. For a security problem, which stays private, do
what [SECURITY.md](.github/SECURITY.md) says.

Supported: Arch Linux on Wayland; there are packages for other systems too (Install, below). Licence: GPL-3.0-or-later
(`LICENSE`). The design and every decision: `DESIGN.md`; what it defends against and what not:
[SECURITY.md](.github/SECURITY.md).

Nobody outside this project has reviewed blik yet: the audits that SECURITY.md speaks of were made by Claude too.

blik opens a picture, riffles through its folder, shows the folder as a grid, as rows or as a list
beside a folder tree, and sorts files into folders by single keys, with 100 steps of undo.
Everything it does is in its menus too, with the key beside it. It
plays videos in the same window through libmpv, one or many side by side, compares pictures pane by
pane, and makes smaller, converted or cleaned copies. It is deliberately NOT a raster editor (that is
GIMP/Krita) and NOT a photo-management DAM.

[![Four videos playing side by side in one blik window](docs/media/film.webp)](docs/media/film.webm)

The film (40 seconds, no sound): from picture to picture, the facts about one, the folder tree, two pictures
sorted into numbered folders and one of them back, the grid, two pictures compared, a video, four videos. The line at the
bottom names each key.

| | |
|---|---|
| ![A castle filling the window under a menu bar and a row of buttons](docs/media/viewer.jpg) One picture, with the toolbar; without it the picture has the whole window. | ![Twenty-two thumbnails beside a folder tree](docs/media/grid.jpg) Enter: the folder as a grid, and t: the folder tree. |
| ![Two folders of the tree carry the numbers 1 and 2; a line says that the last picture was moved](docs/media/sort.jpg) 1 moved the last picture into the folder with that number; u takes it back. | ![The same coast twice, once with a darker sky, under a row of buttons with words](docs/media/compare.jpg) d: two pictures side by side, zoomed and moved together. |
| ![Four videos in one window, the first with its buttons and its time line](docs/media/tiles.jpg) Shift+W: videos side by side, each with its own controls. | ![A list of files with a small picture, name, type, pixels, size, date and stars in each line](docs/media/details.jpg) The folder as a list; a click on a heading sorts by it. |

**The same frame of two to six encodes.** `blik --clip-screens LIST` plays copies of one video in step and stops all of
them on the same frame. A zoom shows the same pixels in each, and as long as `b` is held the original lies over the copy
you look at. With `--clips-by-time` the copies may have other sizes, lengths and frame rates. So far it starts from the
command line alone ([MANUAL.md](MANUAL.md), chapter 11). For one picture split by a slider, the difference of two, or
measured quality take [video-compare](https://github.com/pixop/video-compare).

![One frame four times, enlarged: the original, H.264, H.265 and AV1; H.264 has blocks in the dark](docs/media/clips.jpg)

The pictures and videos in all of these are CC0 or in the public domain; `bench/sets/SOURCES.toml` and
`SOURCES-videos.toml` name their authors. `just demo` makes all of it again.

**[MANUAL.md](MANUAL.md) is the manual**: every part, every setting, every command and its keys
(installed as `/usr/share/doc/blik/MANUAL.md`). In blik `?` lists the keys of what is on screen and
`:` finds a command by name.

For work on blik itself: [DESIGN.md](DESIGN.md) (scope and decisions), [ROADMAP.md](docs/ROADMAP.md) (the order),
[TASKS.md](TASKS.md) (open work), [TODO_human.md](TODO_human.md) (what waits for pulec), [HISTORY.md](docs/HISTORY.md)
(the releases), [HANDOFF.md](docs/HANDOFF.md) (to get oriented), [docs/research](docs/research) (what other viewers do).
These are working notes, dense and full of numbers; nobody needs them to use blik.

Name: Czech "blik", a flash of light.

## Why not swayimg, qView or Geeqie
blik exists for one way of working: riffle through a folder, and send each file to one of nine numbered folders with a single
key. Who wants a viewer that people wrote and read takes one of the others.

XnView MP inspired blik; no code was taken from it.

| | blik | [swayimg](https://github.com/artemsen/swayimg) | [qView](https://github.com/jurplel/qView) | [Geeqie](https://github.com/BestImageViewer/geeqie) |
|---|---|---|---|---|
| the first screen of a grid of 10,000 (B-104) | 412 ms | 1302 ms | no grid | not measured |
| move to a numbered folder | keys 1 to 9, 100 steps of undo (D-018, D-061) | with a Lua script ([CONFIG.md](https://github.com/artemsen/swayimg/blob/master/CONFIG.md)) | no ([source](https://github.com/jurplel/qView)) | a sort bar, one step of undo ([source](https://github.com/BestImageViewer/geeqie/blob/master/src/bar-sort.cc)) |
| videos | in the same window, through libmpv (D-182) | no ([README](https://github.com/artemsen/swayimg)) | no ([source](https://github.com/jurplel/qView)) | a still picture, played by another program ([README](https://github.com/BestImageViewer/geeqie)) |
| on the console, without a compositor | no | yes, DRM ([README](https://github.com/artemsen/swayimg)) | no | no |
| Windows, macOS | to try, not supported (below) | no | yes ([builds](https://github.com/jurplel/qView/releases)) | macOS ([README](https://github.com/BestImageViewer/geeqie)) |

B-numbers are rows of [BENCHMARKS.md](docs/BENCHMARKS.md), with the machine, the command and the raw file of each;
D-numbers are decisions in `DESIGN.md`.

## How fast
blik 0.8.13 beside twelve other viewers, on 2027-01-02 (B-104). The clock runs from the start of the program, or from the key
press, until the picture is on the screen, and another program watches the screen for it. Each number is the middle one of ten
runs, with the photos already in memory.

| viewer | a camera photo | the next one | a small photo | most memory |
|---|---|---|---|---|
| **blik** | 232 ms | 110 ms | 200 ms | 192 MiB |
| qimgv | 258 ms | 228 ms | 161 ms | 177 MiB |
| qView | 261 ms | 122 ms | 171 ms | 391 MiB |
| imv | 267 ms | 196 ms | 179 ms | 207 MiB |
| swayimg | 306 ms | 114 ms | 193 ms | 236 MiB |
| oculante | 318 ms | 268 ms | 197 ms | 371 MiB |
| nsxiv | 335 ms | 302 ms | 159 ms | 97 MiB |
| nomacs | 388 ms | 124 ms | 267 ms | 353 MiB |
| XnView MP | 407 ms | 264 ms | 186 ms | 187 MiB |
| feh | 508 ms | 286 ms | 93 ms | 99 MiB |
| Loupe | 550 ms | 110 ms | 395 ms | 462 MiB |
| pqiv | 798 ms | 113 ms | 288 ms | 536 MiB |
| Geeqie | 1220 ms | 291 ms | 933 ms | 393 MiB |

Where blik is behind:
- **A small photo:** ninth of thirteen. blik needs about 200 ms to start, however small the picture is.
- **From one large photo to a larger one** (12 to 24 megapixels): 142 ms. qView needs 115, Loupe 121, nomacs 126, swayimg 130.
- **Memory:** nsxiv and feh take half of blik's.
- **A network disk** costs blik more than the others: opening a photo went from 91 to 123 ms, qView from 117 to 126, swayimg
  from 141 to 145 (version 0.6.122 on another PC, B-87).

And as a video player, with 24 clips in H.264, HEVC and AV1, Full HD to 4K (B-105):

| player | processor, the middle of 24 clips | frames lost | the first picture |
|---|---|---|---|
| **blik** | 4.3 % of a core | 302 of 13,422 | 209 ms |
| mpv | 3.7 % of a core | 301 of 13,422 | 252 ms |
| VLC | 3.3 % of a core | 296 of 13,506 | 371 ms |
| Celluloid | 84.6 % of a core | 3,734 of 13,422 | 997 ms |
| Haruna | 5.2 % of a core | 298 of 13,422 | 1385 ms |

Most of the lost frames are the screen's: it shows 58 pictures a second, and a clip with 60 loses about 27 in twelve seconds in
blik, mpv, VLC and Haruna alike. VLC goes up to 129 % where it decodes AV1 on the processor.

All this is one PC: a Ryzen 7 5800X3D with an AMD graphics card and a screen of 2560x1600. On an old laptop blik is first with
the camera photo too, and qimgv is a little ahead with some others: both tables are in
[BENCHMARKS.md](docs/BENCHMARKS.md).

## Install
blik is made for Wayland. On a desktop with X11 it works too, but videos are decoded by the processor and there is no HDR.

| system | how |
|---|---|
| Arch Linux and what is built on it | not in the AUR yet: clone this repo, then `just build` (Build / run, below) |
| Ubuntu 26.04, Debian 13 | `blik-VERSION-debian-13-ubuntu-26.04.deb`, then `sudo apt install ./blik-*.deb` |
| Debian testing | `blik-VERSION-debian-testing.deb`, the same way |
| Fedora 45 | `blik-VERSION-fedora.rpm`, then `sudo dnf install ./blik-*.rpm` |
| openSUSE Tumbleweed | `blik-VERSION-opensuse.rpm`, then `sudo zypper install --allow-unsigned-rpm ./blik-*.rpm` |
| Nix | `nix run github:Pulecz/blik/TAG -- PICTURE`, with flakes on |
| Windows 10, 11 | `blik-VERSION-windows.zip`, a version to try: see Windows below |
| macOS | no package, build it yourself: see macOS below |

The files are on [GitHub's release page](https://github.com/Pulecz/blik/releases), each with its checksum. GitHub built them
from the release's tag (`.github/workflows/release.yml`) and tried each in a fresh system. They are not signed, and they do
not update themselves: a new version is a new download. Ubuntu before 26.04 has libraries too old for blik, and so has
Debian 12.

Some systems have libraries older than blik needs. There it is built without that part, and `blik --version` lists what it
has:

- Fedora 45: no JPEG XL. HEIC photos and H.265 videos need the decoders from RPM Fusion.
- Tumbleweed: no histogram and no other plugin. HEIC photos and H.265 videos need the decoders from Packman.
- Debian 13, Ubuntu 26.04: no JPEG XL, no lossless turns and crops of JPEG files.
- Debian testing and Nix: everything. With Nix on another distribution than NixOS and Nvidia's own driver, blik draws
  with the processor.

To build one of the files yourself, with podman and git: `bash scripts/release-file.sh KIND TAG`, where KIND is `debian-13`,
`debian-testing`, `fedora`, `opensuse` or `windows`; it lands in `target/release-files`.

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
A version to try, not a supported one. Unpack the zip of a release and start `blik.exe`, nothing is installed. It is not
signed, so Windows warns at the first start, and a PC with Smart App Control on refuses it. MANUAL.md chapter 20 says what
differs.

To build it yourself on Windows you need [Rust](https://rustup.rs) with Microsoft's C++ build tools, which its installer
offers. In a copy of this repo:

    cargo build --release -p blik --no-default-features --features chrome-icons,http,video,comics

`target\release\blik.exe` then runs by itself. For videos and comic books put the `lib` folder of the zip beside it. This
build has no HEIC, AVIF or JPEG XL, no lossless JPEG turns and no plugins: they need libraries that Windows does not have.

The same zip as GitHub's comes from `bash scripts/windows-zip.sh` on Linux with podman: 24 libraries from their pinned
sources, then blik, all in one container; 10 minutes the first time, about 1 after that.

## macOS
A version to try, not a supported one, and there is no package. MANUAL.md chapter 21 says what differs. With
[MacPorts](https://www.macports.org), in a copy of this repo:

    sudo port install rust cargo pkgconfig libjpeg-turbo libdeflate libjxl libheif webp mpv
    cargo build --release -p blik --features heif,libwebp
    cargo build --release -p blik-jxl

With [Homebrew](https://brew.sh) the first line is `brew install rust pkgconf jpeg-turbo libdeflate jpeg-xl libheif webp mpv`;
GitHub builds and tests each release that way. `target/release/blik` then runs from there; elsewhere it needs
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
