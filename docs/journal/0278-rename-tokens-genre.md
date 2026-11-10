# 0278 - `blik rename` names by camera, lens, a counter and a genre

- **Date:** 2026-11-10
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-272
- **Done when:** `{make}`, `{model}`, `{lens}`, `{n}` and `{genre}` (the `genre` plugin) in
  `[organize] rename_pattern`; tests on generated files with EXIF; dry run and apply match;
  `[plugins] genre = false` refuses `{genre}` with a line; the GUI's rename is T-227 (T-094).

> Plain English for an owner who does not read Rust fluently.

## What + why
`blik rename` named files by the capture date and the old name only
(`%Y%m%d_%H%M%S_{name}`). The rename pattern now also knows the camera's make and model, the
lens, a running number and a genre word, so `rename_pattern = "%Y%m%d_{model}_{n}"` gives
`20261007_DC-G9_001.jpg`. The plan for T-094 was a rename-rule plugin (D-160's C); the owner
ruled the cheaper shape (D-272): the EXIF tokens are plain text from the file, built in; only
`{genre}` needs real logic, and that logic is Luminary's, so it is the WASM plugin `genre`,
which `[plugins] genre = false` turns off. A rule of the user's own waits for a user plugin
folder; renaming from the GUI is T-227.

Everything else about `blik rename` stays: nothing happens without `--apply`, nothing is ever
replaced, sidecars move with their image, `blik undo` reverses a run.

## Concepts explained
- **Name-safe values.** EXIF text is whatever the camera wrote: "NIKON CORPORATION", "FE
  24-70mm F2.8 GM", even "ZEISS Batis 2/25", whose `/` would make a folder. `name_safe` keeps
  letters, digits and `- _ . +`, turns every other run of characters into one `-`, and trims
  `-` and `.` at the ends (no hidden files). An empty value stays empty.
- **The order of filling.** The date codes are filled first, then the tokens, the old name last:
  a file already called `P{make}.jpg` keeps its braces instead of having them filled.
- **Running twice.** A rename that runs again must not stack names (`2026_..._2026_..._P1`).
  blik checks whether a file already has the shape its pattern gives; with `{n}` the number of an
  earlier run may differ from this run's, so in that check `{n}` matches any number (a small
  pattern matcher, `glob`, with two wildcards: digits and anything).
- **The counter.** `{n}` counts the run's dated images in their order, padded to the width of
  the input count: 12 inputs give `01`..`12`. An undated image is skipped and takes no number.
- **The genre plugin.** Luminary's `classify` is a short decision tree over EXIF: a long exposure
  at high ISO is "astro", 85-200 mm "portrait", 28 mm or wider "landscape", and so on, else
  "uncategorized". blik copied it (D-161's grant) into `plugins/genre`, fed the same `key=value`
  lines as the phone plugin. One change: Luminary looks for "Flash" in exiftool's maker-note
  summary, which blik does not have; blik reads EXIF's Flash tag (its "fired" bit).

## Key files walked
- `crates/blik-core/src/organize.rs` - `Tokens`, `name_safe`, `format_with`, `wants_genre`,
  `already_named` with `glob`, `plan_with` (the genre hook, `{n}`), `Plan::no_genre`.
- `crates/blik-core/src/stats.rs` - `genre_fields`, the plugin's EXIF lines.
- `plugins/genre/src/lib.rs` - the plugin; `crates/blik-core/build.rs` and `plugin.rs`
  (`BUILT_IN`, `GENRE`, `Runtime::genre`) build and embed it.
- `crates/blik-core/src/config.rs` - `[plugins] genre`; `crates/blik/src/cli.rs` - the refusal
  and the runtime for a `{genre}` run, the usage text.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** an empty token is better than a refusal when a picture lacks the field (a phone
  has no LensModel). **Would break if:** the owner wants such files skipped: then a
  `--require` flag, a new row. **DESIGN bet:** D-272.
- **Assumed:** Luminary's tree, untuned for the owner's G80 / G85 (its O-4), is good enough to
  name files. **Would break if:** most of a card reads "uncategorized" or "landscape": the
  token is then noise, and Luminary's tuning is where it improves. **DESIGN bet:** D-161, D-272.
- **Assumed:** a run's order (the folder's sort) is the order `{n}` should follow. **Would
  break if:** the owner wants capture order across folders: then sort the inputs by date first.
- **Assumed:** one fresh plugin instance per image is fast enough. **Would break if:** a run of
  tens of thousands of images with `{genre}`: each call is a fresh WASM instance (DESIGN 14.1).

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test -p blik-core --features wasm -- organize genre_follows name_safe
python -I ../bench_kit/tools/busy.py -- cargo test -p blik --features heif,libwebp,wasm --test cli_organize
```
Results: the organize tests (tokens, an undated image without a number, a stem with `{make}`,
the second run "already named 3", the counter padded to 12, the plugin asked once per image, a
plugin error skipping every image with its message) and Luminary's tree in order (16 cases)
PASS; `cli_organize` 5/5 (`[plugins] genre = false` exits 2 with its line and changes nothing;
on, two images become `20261007_uncategorized_1.jpg` / `_2.jpg` in the dry run and the apply,
a third run finds them named). `just test` 567, `just test-minimal` 466, clippy both ways
clean.

## The release (0.6.81)
0.6.81 carries T-205, T-101 (journal 0277) and this entry. The package's check() passed 567 tests.
installed-test on the package's binary: chrome 33/33 (15 s), dialog 31/31 (26 s), plugin 107/107
(66 s, alt+d's case D and its assess-off alert in Z), ipc 266/266 (37 s); video, compare and
collage skipped by area. On the package: a dry run over CC0 camera photos with the new tokens
named the first `20170903_Panasonic_DMC-FZ1000__landscape_1.jpg` (no LensModel in that file), and
`[plugins] genre = false` exited 2. h121's scripted and minimal
routes (alt+d on six CC0 copies, two scenes with softer copies and one alone) replayed headless on
the package: CHECK ok both, "3 marked in 2 groups", a `/` in the notes asked again, an answer
that is neither yes nor no asked again, no path in the log.

## The owner's check (H-121)
The owner ran h121.sh on the installed 0.6.81 (its sha256 is the package's binary): alt+d marked
3 in 2 groups, "2 kept the sharpest: yes", notes "no". v0.6.81 tagged on 03ca6c6.
