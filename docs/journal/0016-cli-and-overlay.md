# 0016 - CLI file handling (mpv-style) + info overlay

- Date: 2026-08-27
- Commits: 5619b16 (core), dcf95e2 (bin); this (docs)
- DESIGN refs: sections 4 (invocation), 5 (info overlay)

## What + why
Owner installed blik; `blik *.png` misbehaved. Root cause: the arg parser kept only the LAST
path, then `scan_dir` RECURSED the file's parent - so it opened every image in every
subfolder. Fixed the file handling to mpv's model + added visibility (a `--verbose` stdout +
a toggleable on-canvas info overlay).

- `scan_dir`: non-recursive (`walkdir` `max_depth(1)`) - the immediate directory only.
- CLI (crates/blik): collect ALL path args. Many files = exactly those, images only, in ARG
  order (mpv-style playlist). One dir = its images. One file = its folder positioned at the
  file (riffle - the confirmed design). `--single` = just the one file, skipping the folder
  scan (fast on huge/slow dirs).
- `--verbose` (`-v`): print the resolved list + `showing <path> (i/n) WxH` per image to
  stdout.
- Info overlay: `i` toggles `Command::ToggleInfo` -> a top-left panel (name, index/count,
  dims, format, scale mode + zoom%, rotation, animation frame count). Off by default (blik
  stays chrome-less).

## Concepts explained
- Why single-file still scans the folder: blik's value is riffling neighbors (swayimg
  model), not mpv's one-shot. `blik photo.jpg` opens the folder positioned at photo.jpg;
  `--single` opts out for speed.
- Why non-recursive by default: a folder of images should not pull in unrelated subfolders;
  a recursive opt-in flag can come later.

## Verified
- CLI (headless via --selftest): `blik b.jpg a.png` -> 2 in arg order; `--single a.png` ->
  1; `blik dir` -> 2 (a subdir's image excluded); `blik b.jpg` -> folder scan positioned at
  b (the `>` start marker on it).
- Overlay (grim): pressing `i` shows the info panel with correct name / index / dims /
  format / mode+zoom.
- cargo test 14 (template still == defaults with the `i` bind); ascii + fmt clean; release
  builds.

## Assumptions + risks
- Multi-arg filters to image extensions (drops non-images/dirs silently). `--verbose` is a
  debug aid ("ok to remove later"); it prints to stdout, distinct from the stderr status
  line.

## How to verify
- `blik --verbose a.png b.png`; `blik --single big.jpg`; in the GUI press `i` for the
  overlay.

## Next
- v0.3 thumbnail/grid view (owner's chosen next) - the "see the whole queue" overview
  (swayimg's Enter).
