# 0371 - wasmtime 49.0.7 for eight advisories; a soname watcher before upgrades

- **Date:** 2026-11-20
- **Commits:** this entry's commits (T-350, then T-348)
- **Tier:** 2 (each over the tier 1 bound: Cargo.lock's 100 lines, the watcher's new script)
- **Decisions:** D-338 (the watcher), D-293 / T-293's rule (`just deny` passes before a release)
- **Done when:**
  - T-350: `just deny` passes, `just test` (the wasm feature's plugin tests) passes, and installed-test's
    plugin suite passes on the 0.6.113 package;
  - T-348: see its section.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why: wasmtime 49.0.7 (T-350)
The 0.6.112-2 rebuild ran `just deny`, which checks every crate in Cargo.lock against the RustSec
advisory database. It failed on eight new advisories against wasmtime 49.0.5, the engine that runs blik's
WASM plugins (D-167). Two examples:
- a plugin could make blik's memory grow without bound through empty writes;
- in some builds a plugin could make blik abort.

All eight are fixed from 49.0.6 on. 49.0.7 (2026-11-19) is the newest of the same line, so the pin moves
there. The change stays inside 49.0.x: no API change, and `just test`'s plugin tests pass unchanged. The
100 changed lines are the lock file: wasmtime comes with its cranelift / pulley family, which moves in step.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **An exact pin (`=49.0.7`).** Cargo would otherwise accept any compatible newer version at the next
  `cargo update`. blik pins wasmtime exactly because a WASM engine is part of the security surface (DESIGN
  34), so it moves only by a decision like this one.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 49.0.7 changes nothing blik's plugin host relies on. **Would break if:** installed-test's
  plugin suite FAILs on the 0.6.113 package. **DESIGN bet:** D-167.

## What + why: the soname watcher (T-348)
**Done when:** on synthetic input (a fake `checkupdates` and `pacman` on PATH) a libjxl 0.13 -> 0.14
upgrade prints its FAIL line and a soname-stable upgrade prints none; the real run on this box prints its
result.

libjxl 0.13 stopped blik's start on 2026-11-20 (POSTMORTEM). Nothing had compared the libraries blik needs
with the upgrades pacman was about to install. `just soname-watch` (scripts/soname-watch.py) does that, with
no root, from:
- blik's NEEDED list (readelf);
- the libraries blik opens at run time (libmpv, libarchive, the window system's);
- `checkupdates`' pending upgrades, read in checkupdates' own synced database.

For each library it finds the package that owns it now and the sonames that package provides after its
upgrade. It prints FAIL in two cases:
- an upgrade replaces the soname (libjxl.so.0.13 -> 0.14);
- the library is missing already (this morning's case).

It runs at each session start (CLAUDE.md), and the owner can run it before `sudo pacman -Syu`. Measured:
- the selftest's four cases pass on fake tools;
- on this box it printed the two FAILs it exists for: blik 0.6.112-1 still installed, libjxl.so.0.12 and
  libjxl_threads.so.0.12 missing, 14 sonames read.

## Concepts explained: the watcher
- **Provides with a soname.** Arch packages list the sonames they ship, e.g. libjxl's `Provides:
  libjxl.so=0.13-64`. The next version's line, read from checkupdates' database before the upgrade, says
  whether the soname blik needs survives.
- **Fake tools on PATH.** The selftest writes tiny `readelf`, `pacman` and `checkupdates` scripts into a temp
  directory, created executable (no chmod), and puts it first on PATH. That runs the real code against
  made-up upgrades without touching the system.

## Assumptions + risks: the watcher
- **Assumed:** each library blik needs is packaged with a soname in its Provides. **Would break if:** a
  package names none; the watcher prints WARN for it instead of passing silently. **DESIGN bet:** D-338.
- **Assumed:** the session runs it at each start. **Would break if:** an upgrade happens between sessions;
  the owner's own run before `-Syu` covers that, and the FAIL text names what to do.

## The 0.6.113 package (2026-11-20)
- Built with `just build` in 2 min 22 s. namcap shows only the standing warnings for the libraries blik
  opens at run time. readelf's NEEDED list has libjxl.so.0.13 and libjxl_threads.so.0.13.
- Package sha256 60d1b265090e9cff1794eac6b36c400a884d6ce27217e74761c8870e994b0df5; /usr/bin/blik inside
  it a910378a81b4c4e4901578dab8e37dc7dcb78be2a4f1e82abf9a80cce7d4f6ab.
- The suites on testpc (`FORCE_FLEET=1 VIDEO=all`, mpv 0.42.0 there as here), 397 s by the clock:
  - chrome 51/51, dialog 32/32, ipc 266/266, collage 58/58 + 1/1, plugin 92/92 + 23/23. The plugin suite
    was forced with `SUITES=`, since the area pick skipped it after T-350 (T-351).
  - video 434/435, 273 s of its 309 s budget. Every D-337 check passed: the menu in normal mode; the
    pause on a video, a tile and a picture's slideshow under `--keys=mpv`; the middle click back. "blik
    prints no libcuda line (D-195)" passed without D-195's pick (T-132).
  - The one FAIL was "uosc's next moves blik's list", in both the parallel run and the run alone. The check
    pressed uosc's next before blik's neighbours were in the core's playlist, so uosc loaded the folder's
    next file itself. On this PC the same package passes, with the neighbours in 18 ms after the start. The
    check now waits for them (f76943a). The product's own window before the inserts is T-353. T-280's
    uosc half (desktop, 2026-11-13) had the same signature, so this places it too; its view tile half still
    waits on its next FAIL.
- With the wait, `PARTS=uosc` on testpc passed 4/4 on the same package (33 s by the clock).
- h158's routes, replayed headless on testpc on the package's binary, passed 15/15. Route A follows
  h158.sh's order; route B uses each feature once in another order, a media library organizer mode first, started on a picture.
  The checks:
  - normal mode: mpv's menu draws over a paused video (a mean pixel difference of 91.8 under the pointer),
    and q quits blik with the menu open;
  - `--keys=mpv`: a right click pauses and resumes the video with no menu;
  - a right click holds c-photo for 10 s of a 6 s slideshow (no d-photo), and a second one resumes it;
  - a middle click goes back to the video.
- H-158 on the owner's desktop (h158.log run 1, 2026-11-20 12:10): CHECK ok for 0.6.113-1, and all six
  answers y: mpv's menu in normal mode; a media library organizer mode's video pause, the photo the paused slideshow held, the
  middle click back; one blik window for an a media library organizer list; a tile's pause. /usr/bin/blik's sha256 is the
  package's (a910378a...). Tagged v0.6.113.
