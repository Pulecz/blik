# 0274 - T-210: the `i` overlay's plugins on two worker lanes, each line when ready (B-69)

- **Date:** 2026-11-10
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-267 (the lanes, each line when ready), D-160 / D-163 (the plugins), D-243 (the
  window thread never waits)
- **Done when (TASKS T-210, agreed 2026-11-10):** the five plugins run on a worker for the shown
  picture, each plugin's line appears when that plugin is ready (the plate says nothing
  meanwhile), a picture left before they finish drops its results; with `i` on the window
  thread's work in the frame that shows a picture is at most 5 ms more than with `i` off (frame
  lines, the CC0 camera set, headless, filed as a B-n); `just plugin-test` passes. Met: B-69, 3.0
  ms on against 3.0 off (max 4.8 against 3.3); plugin-test 99/99.

> Plain English for an owner who does not read Rust fluently.

## What + why
H-111's note: "blik feels much slower with this many plugins". B-68 found why: with `i` on, the
frame that shows a new picture ran every plugin first, 52-105 ms, so each step of a riffle came
about a tenth of a second late. The plugins now run on two threads of their own:
- one lane for tilt, the slow one (33-85 ms);
- one lane for the rest, in order of speed: the two EXIF plugins (shake, phone), histogram,
  screenshot, colours, assess.

The window asks for what it lacks for the shown picture and draws whatever has come. Each
plugin's line appears in the frame after its result comes back. B-69 measures it: the frame that
shows a picture with `i` on takes 3.0 ms, as with `i` off (99 ms on 0.6.77). The lines follow
3-28 ms after the key, tilt's at about 81 ms.

The owner picked this over "all lines together" and "also on the pictures read ahead"
(2026-11-10, "Each line when ready").

## Concepts explained
- **Two lanes, two runtimes:** a plugin runs inside wasmtime, under a deadline. The deadline works
  by bumping a counter in the engine, which traps whatever runs on that engine. One engine shared
  by both lanes would let tilt's deadline trap a colours call on the other lane. So each lane builds
  its own `Runtime` on its own thread.
- **What gets dropped (written down, the Rust KB's "silent drops are a policy"):** a new picture
  clears every job still queued for the old one. A job already running finishes, and its result is
  thrown away when it arrives. Kept, it would overwrite the shown picture's stored line, and that
  kind would never be asked again for the shown picture.
- **Before the picture is decoded:** the EXIF plugins can run (they read the file), the pixel
  plugins wait for the next frame that has the picture. A URL picture has no file, so no EXIF
  plugin is asked.
- **The swatches move:** colours' line comes before tilt's and assess's, so the swatches drawn
  under the lines move down as those arrive. `--verbose` now says where they are each time they
  move. plugin-test read the first place and saw the picture's red there (98/99), so it reads the
  last place now.

## Key files walked
- `crates/blik-core/src/plugin_jobs.rs` (NEW) - `Jobs` (`want`, `take`, the lanes), `Kind`,
  `Value`, `run`; seven unit tests with a stand-in runner and one with the real plugins.
- `crates/blik/src/main.rs` - the overlay's plugin block: results stored as they come, the missing
  kinds asked once per picture; `SwatchResult`; the swatches' place said again when it moves.
- `scripts/plugin-test.py` - `swatch_pixels` reads the last place.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** two lanes are enough: tilt alone, the rest at about 25 ms together. **Would break
  if:** a new plugin is slow too and queues behind assess; it then gets a lane of its own.
  **DESIGN bet:** D-267.
- **Assumed:** a late line appearing is fine to the eye (the owner's pick). **Would break if:** the
  lines popping in one by one read as flicker in a slow riffle; then the read-ahead option the
  owner did not pick is the answer.
- **Assumed:** the decoded picture shared with the lanes (an `Arc`, never copied) costs no memory.
  **Would break if:** the read-ahead drops a picture while a lane still holds it. It is freed when
  that lane's job ends, which is at most one tilt later.
- **Assumed:** the plugins' wall time on a lane equals B-68's on the window thread. Measured: tilt
  81 ms against 82.6 on 0.6.77.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test -p blik-core --features wasm plugin_jobs
python -I scripts/rig-preflight.py
python -I ../bench_kit/tools/busy.py -- just plugin-test
```
The owner's part: h116's riffle with `i` on.

## The owner's check (H-116, 2026-11-10, 0.6.78)
h116's riffle on the ten CC0 camera photos with `i` on: 71 tilt lines and 76 colours lines in
blik's output, and the owner's answer to "Did each photo show at once ... with the panel's lines
coming a moment later?" was "yes". v0.6.78 tagged on 6ff21cb after /usr/bin/blik matched the
package (sha256 7138191e...).
