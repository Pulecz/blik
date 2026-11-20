# 0369 - libjxl 0.13 stopped blik's start; mpv 0.42 checked; the right click and the pause rulings

- **Date:** 2026-11-20
- **Commits:** `69e0a89` (0.6.112-2, the rebuild); this entry's docs commit
- **Tier:** 1 (the rebuild); the rulings are a decide-session
- **Decisions:** D-337 (the right click after mpv 0.42), D-338 (libjxl pauses, the watcher)
- **Done when:** T-345's: the package's blik answers `--version` with every library found by `ldd`,
  and check() passes the JPEG XL fixtures on libjxl 0.13

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
On the morning of 2026-11-20 the system update brought mpv 0.42, ffmpeg 9.1, mesa 26.3 and libjxl
0.13. The owner saw a media library organizer's videos open one sway window each, instead of in one blik window, and
the mpv upgrade looked like the cause. It was not:
- blik did not start at all. The dynamic loader refused it before its first line: "error while
  loading shared libraries: libjxl.so.0.12: cannot open shared object file".
- a media library organizer asks `blik --version` for blik's feature words. A blik that does not answer gets none, and
  a media library organizer fell back three times per list: a tile, a blik window, then mpv ("blik ipc: exited before its
  socket appeared" in a media library organizer's log). blik's own error never reached that log.

The fix of the day is the same source built again against libjxl 0.13 (pkgrel 2, T-345). The owner
asked for it at once, as a quick release, with the suites after.

The owner then asked whether a missing library could pause its feature instead of stopping blik
(D-338). Videos (libmpv.so.2) and comic books (libarchive.so.13) already work that way: blik opens
those libraries at their first use (D-214, T-086).
- Five more libraries are linked, and any one missing stops the start: libjxl, libheif, libwebp,
  libturbojpeg and libdeflate.
- Only libjxl has a 0.x soname that moves with each minor release.
- Ruled: libjxl goes into a module loaded at first use, after spike S35 (T-349, next session; the
  build is T-347), and a watcher compares blik's sonames with pending upgrades before an `-Syu`
  (T-348).

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Soname.** A shared library's name for the loader, e.g. `libjxl.so.0.12`. A program records the
  soname it was linked against (readelf's NEEDED list). When a new release changes it, the old file
  is gone and every program linked to it stops at start, before any of its own code runs. libjxl is
  still 0.x, so each minor release (0.11, 0.12, 0.13) is a new soname.
- **Hand-written bindings.** jpegxl-sys does not generate its Rust declarations from libjxl's headers
  at build time; it ships them for libjxl 0.12. A rebuild against 0.13 is only safe if 0.13 did not
  move anything blik's code calls. The headers were compared: 0.13 only appended two encoder settings
  (41 and 42) to an enum, so every function and struct blik uses is the same.
- **dlopen.** Opening a library while running, instead of naming it to the loader. If the file is
  missing, the call returns an error the program can show, and the program keeps running.

## mpv 0.42 against blik (checked before any rebuild)
- All 22 libmpv functions blik loads exist in libmpv.so.2.6.0 (client API 2.6).
- All 30 option names blik sets still exist (`mpv --list-options`).
- 0.42 rewrote loadfile's and loadlist's modes as flags, but `append-play`, `insert-at` and the rest
  stay as aliases (player/command.c:7904), so blik's lists load as before.
- blik never reads the `time-start` property 0.42 removed.
- One change reaches blik's users: mpv 0.42 binds the right click to its new context menu (0.41:
  `cycle pause`). blik hands the right click to mpv, so a right click on a video no longer pauses.
  Ruled as D-337:
  - normal mode follows mpv;
  - a media library organizer mode (`--keys=mpv`) keeps the pause, and the middle click is the previous picture there
    (T-346).
- mpv 8e88661 is inside 0.42, so T-132 (drop D-195's interop pick) can run now.
- The rest needs the video suite on the rebuilt binary. testpc was updated by the owner the same
  morning, so its packages equal this PC's (mpv 1:0.42.0-3, libjxl 0.13.0-1).

## Key files walked
- `dist/PKGBUILD` - `pkgrel=2`. Its bare `libjxl` depends let pacman replace the library under
  blik; D-338 answers that with the watcher and the module, not with a soname-pinned depends (which
  would stop the owner's whole `-Syu` until blik is rebuilt).
- `crates/blik/src/video.rs:3328` - the egui button to mpv button table, where the right click goes
  to mpv as `MBTN_RIGHT`.
- `../a media library organizer/internal/web/mpv.go:38-44` - a media library organizer's `--version` probe and its fallback.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** jpegxl-sys's libjxl 0.12 bindings match libjxl 0.13 for every call blik makes.
  **Would break if:** a struct or enum blik uses changed in a way the public headers do not show
  (the headers were diffed; only two appended enum values). **DESIGN bet:** D-168.
- **Assumed:** mpv 0.42 changed nothing else that blik relies on. **Would break if:** testpc's
  `VIDEO=all` run on 0.6.113 FAILs a part; each FAIL becomes its own row. **DESIGN bet:** D-180,
  D-214.
- **Assumed:** the other four linked libraries keep their sonames. **Would break if:** libheif,
  libwebp, libturbojpeg or libdeflate bump; the watcher (T-348) names it before the upgrade.
  **DESIGN bet:** D-338.

## How to verify
- `readelf -d /usr/bin/blik | grep NEEDED` names libjxl.so.0.13; `blik --version` answers.
- The owner's H-157: in a media library organizer a list of videos opens in one blik window again.
