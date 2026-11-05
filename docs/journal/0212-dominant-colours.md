# 0212 - the dominant colours (T-103)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-163 (plugin N, five dominant colours), D-220 (the row closes on the
  swatches; sort and filter by colour are T-164's)
- **Done when:** five dominant colours (k-means on a small copy); unit tests on generated
  frames of known colours; five swatches in the `i` overlay; `[plugins] colours`.

> Plain English for an owner who does not read Rust fluently.

## What + why
The `i` overlay gets a row of up to five colour boxes under the histogram: the picture's
dominant colours, the largest share first, each box with its share ("40%"). It is the
visible half of D-163's plugin N; the other half, sorting or filtering the list by colour,
waits in T-164 with the other plugin filters (D-220). `[plugins] colours = false` turns it
off.

## How it finds them
- **k-means**, the classic way to sum a picture up in k colours: start with k guesses, give
  every pixel to its nearest guess, move each guess to the mean of its pixels, repeat until
  nothing moves (here at most 20 rounds). k is 5.
- **The guesses decide the answer.** Random starting guesses would make the swatches differ
  each time `i` opens. The plugin starts from a coarse histogram instead: the colour cube
  cut into 16 levels per channel, the fullest cells first, each new guess at least 40 away
  (in RGB distance, 0-441) from the ones already taken. The same picture always gives the
  same swatches, and a picture of two colours gives two, not five shades of them.
- **At most 16384 pixels** of the 512 px copy (every n-th opaque pixel), so a call stays a
  few milliseconds. Transparent pixels do not count; a cluster under 0.5 % of the pixels is
  dropped.

## How the test knows the boxes are drawn
The histogram's screen check counts pixels near the curve colours in the overlay's corner.
That cannot work for swatches: the picture's own colours are the swatch colours. So blik's
`--verbose` output says once where it drew the row ("blik: swatches drawn at X Y, boxes 76
x 30 every 82"), and plugin-test reads one pixel inside each box from a screenshot. The
swatch of the histogram check's one-colour picture lies near the red curve's colour, so that
check's "no histogram" window now turns the colours off too.

## Key files walked
- `plugins/colours/src/lib.rs` - `dominant` - the samples, the seeds, Lloyd's rounds.
- `crates/blik-core/src/plugin.rs` - `Swatch`, `Runtime::colours`; the test on generated
  bands (40 / 25 / 15 / 12 / 8 %, with and without grain), two colours, transparency.
- `crates/blik/src/main.rs` - `draw_swatches` and the `SWATCH_*` layout; the compute block.
- `scripts/plugin-test.py` - J: five bands give five colours and each box shows its colour
  in share order; K: `colours = false` runs nothing.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** RGB distance is good enough to group colours. **Would break if:** the owner
  sees two swatches that look the same, or one that mixes two colours the owner tells apart
  (RGB is not how the eye spaces colours; a perceptual space such as Lab would be the fix).
  **DESIGN bet:** D-163.
- **Assumed:** a 40 seed separation suits photos. **Would break if:** a photo's dominant
  colours are close shades (a misty landscape): they merge into one or two swatches.
- **Assumed:** the swatches cost little: at most 16384 samples, 5 centres, 20 rounds, on the
  window thread once per picture. **Would break if:** the overlay stalls on open; the
  plugins then move off the window thread with the tilt's 90 ms (journal 0210).

## How to verify
- `cargo test -p blik-core --features wasm colours` - the known bands within 4 levels and 2 percent,
  two colours give two swatches, transparent pixels left out.
- `just plugin-test` - checks J and K.
- The owner's look is in H-90 (0.6.55).
