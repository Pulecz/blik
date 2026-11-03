# 0202 - blik's start: libmpv loads at the first video, the window maps 36 ms sooner (T-016)

- **Date:** 2026-11-03
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-214 (amends D-182), O-13
- **Done when:** T-016's: window maps under 100 ms on this rig (`--verbose` stamps + `--quick`);
  with the plan of 2026-11-02: the start measured headless on glow and vulkan, every blik-side
  gap of 10 ms or more cut or given a reason. The DP-1 `--quick` waits on the owner's go (the
  plan's step 7); headless the map is already 29.9 ms.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-016 asked where blik's start time goes. blik's own stamps (B-37) said: nowhere in blik's
code. Its own start up to the toolkit is 0 ms, the toolkit's start (event loop, window, OpenGL)
25 ms, the first frame 1 ms later. Yet the window appeared in sway's tree 66 ms after launch.
The missing 40 ms were before `main()`, where no blik stamp can look.

Two measurements found it. `blik --version`, which does nothing but print, took 31 ms; `true`
takes 0.1 ms. And loading each library blik links, one at a time in a fresh process:
libmpv 54.7 ms, every other one 3 ms or less. libmpv is the core of mpv; it brings ffmpeg, and
ffmpeg brings gnutls, pipewire's audio plugins, SDL3, Kerberos and about 180 more libraries.
Before blik's first line runs, the system loader maps all 209, resolves their symbols and runs
their start-up code, on every start, also when blik only shows a JPEG.

So blik no longer links libmpv. It opens `libmpv.so.2` itself when the first video needs it,
looks up the 20 functions it uses, and keeps them for the rest of the session (D-214). On the
headless rig the window now maps at 29.9 ms instead of 66.4, the picture shows at 81.6 ms
instead of 121.8, an open costs 90 ms of CPU instead of 130, and blik's peak memory fell 39 MB
(B-37). The first video of a session pays the load instead, about 30-55 ms once.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Linking vs loading at run time:** `#[link(name = "mpv")]` writes "needs libmpv.so.2" into
  the program; the loader then brings libmpv and everything it needs before `main()`.
  `dlopen` asks for the library later, from inside the program; `dlsym` finds a function in it
  by name and returns its address.
- **A function pointer with the C signature:** each of the 20 functions is stored as
  `unsafe extern "C" fn(...)` and called through a small wrapper with the same name and
  arguments as before, so the 74 places that call libmpv did not change.
- **`OnceLock`:** a slot filled once per process; the first video fills it with the loaded
  library or with the reason it failed, every later video reads the same answer.
- **Why the toolkit got 8 ms faster too (`t_app_new` 25 -> 17 ms), lead UNVERIFIED:** with
  lazy binding, a library's first call to a function makes the loader search every loaded
  library for the name; with 209 libraries in the search list every such first call was slower.

## Key files walked
- `crates/blik/src/video.rs` - `mod ffi`: the `Lib` table, `load()`, `sym()`; `Video::new` and
  `ThumbCore::new` call `ffi::load()?` before the first libmpv call, so a missing libmpv
  becomes the plate's "cannot load libmpv.so.2 (the mpv package): <reason>".
- `dist/PKGBUILD` - the depends comment: libmpv moves from "linked" to "loaded at run time";
  `mpv` stays in depends.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the 20 signatures match mpv 0.41's client.h / render.h, as the linked block
  did (it is the same text, moved). **Would break if:** a libmpv changes a signature without
  a new soname; the link step never checked that either. **DESIGN bet:** D-214.
- **Assumed:** headless map times move with the screen's. **Would break if:** DP-1's map is
  dominated by something headless lacks; the `--quick` run (step 7) checks.
- **Risk:** namcap now reports mpv as "may not be needed" (blik no longer names libmpv); the
  PKGBUILD comment says why it is.
- **Not tested:** the refusal on a box without libmpv (the mpv package is a dependency).

## The test run (2026-11-03)
`just test` 467, `just test-minimal` 411, clippy 0 with the package features and with
`--no-default-features`, `just fmt-check` clean; `just video-test` (default parts) 150 of 150
with libmpv loaded at the first video; B-37's start batches (BENCHMARKS, section "T-016:
blik's start, headless").

## How to verify
- `readelf -d target/release/blik | grep NEEDED` - no libmpv; `ldd target/release/blik | wc -l` 25.
- `just video-test` - videos still play, the grid still gets frames.

## Open questions (optional)
What is left of the start on glow is the toolkit (17 ms to App::new) and the path from the
first frame to sway's map; vulkan adds 21 ms of wgpu set-up. Neither is blik's code.
