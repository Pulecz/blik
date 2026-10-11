# 0134 - T-067 headless measurements: IPC ms (part 5), CLI batch (part 2)

- **Date:** 2026-10-12
- **Tier:** 2
- **Decisions:** D-131, D-139 (T-067's parts; the IPC timings from the owner's "hunt every ms")
- **Commits:** ceac45c (part 5), (this) (part 2)
- **Done when:** per measurement a method note in bench/README, its selftest, a first headless
  run, a BENCHMARKS table (TASKS T-067, agreed 2026-10-11)

> Plain English for an owner who does not read Rust fluently.

## What + why
a media library organizer plays pictures by talking to a viewer over a socket: it starts the viewer, sends the
playlist (`loadlist`), then `playlist-next` on each key. The owner asked to "hunt every ms" on
that path. `bench/ipc_time.py` drives blik and mpv exactly as a media library organizer does, in bench_kit's private
headless desktop, and times each command until the picture is on screen.

Two clocks, because neither alone is enough:
- **The screen:** a screenshot loop over a small square in the middle of the output. The first
  screenshot that changed after the command is the picture arriving. Fair to both programs,
  but only as fine as one screenshot (about 10 ms).
- **The program's own word:** blik prints `blik: showing` in the frame it uploads the picture;
  mpv sends a `playback-restart` event. Fine-grained, but each program says it at a different
  moment.

## Results (10 rounds, 16 MP camera JPEGs)
- First picture after `loadlist`: blik 95 ms on screen, mpv 124 ms (blik's own line 87 ms).
- Next picture: blik 11 ms on screen (2 ms its own word), mpv 63 ms. blik decodes the next
  picture before it is asked (prefetch); mpv decodes when asked.
- About 2 other cores were busy the whole run (another session's load, not marked). It falls
  on both programs alike; absolute numbers may read a little high.

The table: BENCHMARKS.md, "T-067: a media library organizer's commands to a picture on screen".

## Part 2: blik's batch commands against the usual tools
`bench/cli_batch.py` runs each batch task through bench_kit's `cmdbench` against the tools
people use for it: ImageMagick, vips, jpegoptim, oxipng, exiftool. Each tool keeps its own
parallelism (blik works on 4 files at once; the others one at a time, some threaded inside),
and a check after every launch counts the outputs and decodes each one.

Results (3 runs each, the full table in BENCHMARKS.md, "T-067: blik's batch commands"):
- **Faster:** shrink 0.40 s (vipsthumbnail 0.69, ImageMagick 1.22), WebP 2.27 s (ImageMagick
  8.12, same file sizes), lossless JPEG optimise 0.40 s (jpegoptim 1.23, the same bytes), the
  rename plan 3 ms (exiftool 220 ms, mostly Perl starting).
- **Slower:** AVIF 3.50 s against ImageMagick's 1.58, on every core; blik's files are a third
  smaller, but the two encoders' "quality 70" are not the same quality, so this row needs a
  quality metric before it means anything. PNG 5.58 s against oxipng's 5.30 (the same library).
- **Memory:** blik holds 4 pictures at once, so it peaks higher (up to 857 MB against 334).
- An unmarked C++ build (another program, not a bench session) loaded 13-31 cores during the
  first try; six tasks were re-run once the load fell, and the first try is kept, labelled.

## A mistake on the way: the owner's photos renamed, then restored
The rename task's dry run for exiftool used `-testname`, which is not an exiftool option.
exiftool said "Ignored superfluous tag name or invalid option: -testname" and carried out
the rest of the line, `-FileName<DateTimeOriginal`: a real rename. It ran on
`bench/images/g80-jpeg`, the owner's ten camera JPEGs, twice (the selftest and a check), so
`P1260112.JPG` became `20221130_091438_20221130_091438_P1260112.JPG`. Found minutes later,
when the next check printed those names.
- **Restored:** every name stripped back to SET.toml's list, refusing to overwrite (all ten
  back, the list matches). A rename does not touch the bytes; sizes and the Sep 1 modification
  times are unchanged. No hash of these files was ever recorded, so nothing stronger proves it.
- **Why it could happen:** the driver pointed tools at the originals. The repo's rule says a
  bench works on disposable copies (bench/README, Safety); this driver broke it.
- **Fixed:** every task now works on copies under `bench/scratch/t067-cli`; the originals'
  names, sizes and times are compared before and after, and a change fails the run. The
  exiftool dry run is the pseudo-tag `-TestName<DateTimeOriginal`, checked to print the plan
  and move nothing.

## Key files walked
- `bench/ipc_time.py` - `Conn` (the socket, every event timestamped), `Viewer` (the process and
  its output lines timestamped), `screen_after` (the first changed screenshot), `one` (a round).
- `bench/README.md` - the method note, "T-067: headless measurements".
- `bench/results/2026-10-12-t067-ipc.csv` - the CSV, with its manifest beside it.
- `bench/cli_batch.py` - `tasks` (the contenders per task), `verify` (outputs counted and
  decoded), `corpora` (the copies), `snapshot` (the originals' guard).
- `bench/results/2026-10-12-t067-cli-<task>.csv` - one CSV per task.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the headless desktop shows the same ranks as DP-1. **Would break if:** the real
  screen's refresh (and sway's frame timing there) dominates; a DP-1 run with the owner's go
  checks it.
- **Assumed:** a 96 px square in the middle changes on every picture change. **Would break if:**
  two pictures share a flat middle; then the step reads no value and the CSV marks it invalid.
- **Assumed:** each tool's own parallelism is the fair setting (what a user gets by default).
  **Would break if:** the owner runs magick or vips under `parallel`; then their rows fall.
- **Assumed:** the same quality number gives comparable files. True for WebP (both libwebp:
  same bytes); false for AVIF (rav1e and libheif scale differently), said in the table.
- **Assumed:** a media library organizer's argv as read on 2026-10-12. **Would break if:** a media library organizer changes its flags;
  the driver names its source file.

## How to verify
`python -I bench/cli_batch.py --selftest` (every task once, PASS when every launch is valid);
`python -I bench/ipc_time.py --selftest` (1 round, PASS when every step has both times);
`python -I bench/ipc_time.py` for the full run (about 2 minutes, headless).
