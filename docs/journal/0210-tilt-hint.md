# 0210 - the tilt hint: "tilted 2.3 degrees clockwise" (T-099)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-163 (plugin J, the tilt hint), D-160 (plugins of this kind are WASM,
  built in)
- **Done when:** unit tests on generated frames rotated by known angles, the tilt measured
  within 0.5 degrees; the `i` overlay line "tilted 2.3 degrees" (a hint only); `[plugins]
  tilt`.

> Plain English for an owner who does not read Rust fluently.

## What + why
A third built-in WASM plugin, next to the histogram and the shake risk. When the `i` overlay
shows a picture whose horizon or walls run a little off level, its text panel adds a line
such as "tilted 2.3 degrees clockwise". blik never straightens the picture: the line is a
hint for the cull (keep it, or straighten it elsewhere). `[plugins] tilt = false` turns it
off; with `[plugins] wasm = false` no plugin runs at all.

## How it measures
- **Edges vote for a turn.** The plugin finds the picture's strong edges (Sobel, the top
  tenth by strength) and asks, for each candidate turn from -20 to +20 degrees, how well the
  edge points line up if the picture were turned back by that much. Points along one
  straight line all land at the same distance from a reference line, so they pile into one
  bin; the sum of the squared bins peaks at the turn that fits (a Hough vote). Level lines
  (a horizon) and upright lines (a wall, a door) vote together for the same turn.
- **Two passes:** 0.1 degree steps over the whole range, then 0.02 degree steps around the
  best, and a parabola through the three best scores for the last fraction.
- **Confidence** is how far the best score stands above the mean of all scores, 0 to 1. A
  best turn at the edge of the range (+-20) is a diagonal in the scene, not a tilt: 0.
- **Shown** when the confidence is 0.2 or more and the turn is 0.4 degrees or more; below
  0.4 degrees the picture counts as level.

## What the tuning on real photos found
The first version passed the generated-frame tests within 0.03 degrees and still read most
real photos wrong. Each fix below came from a case on the ten CC0 camera photos
(`bench/images/public-camera`) and turned copies of four of them (by 0.8, -2 and 3 degrees):
- 0.5 degree first steps stepped over the peak (a line across the frame peaks within about
  0.2 degrees): now 0.1.
- Every point lands whole in one bin at exactly 0 degrees (the pixel grid), so the score had
  a spike at 0 from each point alone: each point's own square is now subtracted, only points
  lining up with other points count.
- The score is a big sum less an almost equal one; in f32 the rounding alone made peaks:
  f64.
- The measure contract's 512 px nearest-pixel copy skips whole rows and columns, and in fine
  texture (grass, gravel) the skipped lines make level and upright seams that outvote the
  scene. The tilt gets its own copy: 1024 px, every output pixel the average of the source
  pixels it covers (`plugin::shrink_area`, a seam test on a ramp). 1024 also gives a line
  under a degree off a rise of more than a pixel or two.
- One photo's last row is black (a camera's padding row): a perfect level line, read at
  confidence 0.89. The plugin now skips a margin of 1 % of the short side.

Results with the final code:
- right (confidence 0.21 to 0.30): six of the twelve turned copies, each within 0.3 degrees
  (one photo's -2 and 3 degree copies read -2.10 and 2.74; another's 0.8 / -2 / 3 read 0.70
  / -2.07 / 2.94);
- read level, so no line: the other six (short or weak horizons, and turns under a degree);
- wrong and not level: two of the ten originals (3.10 and -7.98 degrees), both at confidence
  0.12 or less, under the 0.2 bar; plain grain (generated noise) reads about 0.06. So the
  bar at 0.2 shows only right readings on this set, and misses about half of real tilts. A
  hint that is sometimes silent is the cheaper failure than one that is sometimes wrong.

## Concepts explained
- **Area average vs nearest pixel.** Shrinking 4000 px to 1024 by nearest pixel keeps one
  source pixel in four and drops the rest; averaging keeps all of them, weighted by how much
  of each falls into the output pixel. The histogram and shake plugins keep the cheap copy:
  their counts do not care about seams.
- **Why a plugin sees the whole picture once.** Every call gets a fresh WASM instance
  (DESIGN 14.1), so the plugin keeps nothing between pictures and cannot read files.

## Key files walked
- `plugins/tilt/src/lib.rs` - `measure`, `tilt` - the edges, the vote, the confidence.
- `crates/blik-core/src/plugin.rs` - `Tilt` (`line()` makes the overlay text and holds both
  bars), `TILT_SIDE`, `shrink_area`, `Runtime::tilt`, `Runtime::measure_at` (the measure
  call at any copy size); the tests.
- `crates/blik/src/main.rs` - read once per picture when the overlay opens, its line after
  the shake line; an error shows as "tilt: <error>".
- `scripts/plugin-test.py` - F: a generated horizon turned 3 degrees reads 2.5 to 3.5 and
  says "clockwise"; G: `tilt = false` gives no line.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the 0.2 bar found on ten CC0 photos holds on other photos. **Would break
  if:** a scene with strong straight lines that really are slanted (a roof, a staircase, a
  leaning pole) reads as a tilt above 0.2. The hint then says "tilted" about a level photo;
  the cost is a wrong hint, never a changed file. **DESIGN bet:** D-163.
- **Assumed:** about 90 ms on the window thread (a 17.7 MP photo, release, desktop), once per
  picture the first time `i` shows it, is acceptable, as the histogram's pass is. **Would
  break if:** the owner holds `i` open while riffling and feels the stall on every step;
  then the plugins move off the window thread (a row of its own, size S). **DESIGN bet:**
  D-163.
- **Assumed:** turns past 20 degrees are the photographer's, not a tilt. **Would break if:**
  someone wants Dutch angles flagged; out of this row's scope.

## How to verify
- `cargo test -p blik-core --features wasm tilt` - the turned horizon and wall at -9, -2.3,
  0, 0.7, 3.5 and 15 degrees within 0.5 (they land within 0.03), the wording, grain and a
  flat frame give no line; `shrink_area` averages and leaves no seam.
- `just plugin-test` - checks F and G against the release build.
- The owner's look on a real photo is H-90's (0.6.55).
