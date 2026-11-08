# 0268 - POSTMORTEM read against a rewrite; the order before one (D-261)

- **Date:** 2026-11-08
- **Commits:** (this commit; docs only)
- **Tier:** 1 (a decide entry, no code)
- **Decisions:** D-261 (the order), D-171 / T-109 (readable Rust), D-127 (public at 1.0)
- **Done when:** the owner's question answered from POSTMORTEM and the code, the order
  written as a decision row

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner, 2026-11-08, after reading ../research_readable_rust: "we may need to do rewrite
before public release, does postmosterm carry any significant issues that would make rewrite
with readable and without 'useless development blocks' left in the code before the rewrite?"
and "Before any rewrite would were to happen we would need to finish blik's image side, all
tasks and then finish video side, then polish both."

The short answer: no. POSTMORTEM gives no reason to rewrite earlier, and nothing in it says
the code's shape caused a failure. The order the owner gave is D-261.

## What POSTMORTEM holds (33 entries, 2026-10-06 .. 2026-11-08, counted at 24b5ccd)
- **15 product bugs, each in one library's or one format's behaviour:**
  - libmpv: keep-open at a video's end, the render thread's 200 ms waits, thumbfast's names
    by pid, the CUDA probe's line, the software renderer, turned frames;
  - OpenGL: a resized texture is undefined until drawn;
  - the trash crate walks every mount;
  - ffmpeg: rotation per container, palettegen reading to the end;
  - the image crate's 512 MiB default;
  - the slideshow's order and an option's scope;
  - the process-wide umask;
  - feedback off the status plate;
  - the HEIF guard that was only compile-checked.

  Each was fixed where it lived, and each is pinned by a headless suite part or a unit test.
  None was hidden or slowed by a long function, a leftover block or a dense file.
- **18 process issues, outside the app's code:** owner scripts (h75, h76, h82, h87, h97,
  h110, h111) and the rigs and benches (load gates, preflights, sockets, the first-run
  screen, the Toshiba, the owner's photos).
- The entry added today (a view tile's clip as rectangles, H-112) is a 16th product bug of
  the same kind: libmpv's behaviour after a size change, fixed locally, pinned by a pixel
  check.

## What a rewrite must carry
Those product behaviours. Their guards drive the binary from outside (keys, the socket,
stdout), so they survive a rewrite of the inside, on two conditions:
- the rewrite keeps the `--verbose` lines the suites read (197 `"blik: ` literals at
  24b5ccd), or the suites are ported with it;
- each feature-gated decoder keeps its fixture test (the HEIF entry, D-051).

## The development blocks in the code (counted at 24b5ccd)
- **Fenced already:** the bench knobs behind the `bench-knobs` feature (D-176), never in the
  package; `BLIK_PROBE_DIR`, read by tests only; 5 lint allows in all crates (3
  `too_many_arguments`, 1 `dead_code`, 1 `type_complexity`).
- **Test interfaces inside the shipped binary:** 5 `--selftest*` modes (used by
  collage-test, memcap-test, bench-decode.sh, gen_cull_sandbox.sh) and about 155 `verbose`
  guards with their probe lines, woven through the logic. They are the suites' interface,
  not useless; a rewrite would gather them in one place.
- **A habit:** 1,448 tracker ids (T-nnn, D-nnn, H-n, B-n) in comments, 28 per 1,000 code
  lines; the peers and crates research_readable_rust read have none. Its pin (2026-11-05)
  measured 18.9 per 1,000 with its own counter, so the two numbers are not the same measure.
- **The long tail grows** (counted by function start, approximate; the research's tool is
  exact): main.rs 7,815 lines at the research's pin, 9,903 at 24b5ccd; `content` 773 ->
  about 1,116; `frame_ui` (was `ui`) 524 -> about 613; `main` 487 -> 683; `execute` 515.
  `content` alone grew 44 % in three days. That growth is the cost a later rewrite pays.

## The order (D-261)
1. the image side's tasks;
2. all tasks;
3. the video side;
4. polish of both;
5. then a readability rewrite (T-109, with research_readable_rust's GUIDE as its guide), if
   one happens, before the public release (D-127).

No code changes now: no `--selftest` move, no sweep of the ids in comments. A
recommendation, not a rule: a new feature goes into a module of its own, as `video_tiles.rs`
and `tile_into.rs` did, so the tail grows more slowly until the rewrite.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no POSTMORTEM entry was caused by the code's shape. **Would break if:** a
  later bug's fix is slowed or misplaced because the place was hard to find in main.rs (a
  fix put in the wrong of two near-identical paths); that entry then argues for an earlier
  split. **DESIGN bet:** D-261.
- **Assumed:** the headless suites and unit tests carry the product behaviours across a
  rewrite. **Would break if:** a behaviour is guarded only by the owner's eyes (a GUI look
  no check reads); H-112 was one until today.
- **Assumed:** a later rewrite costs more lines, not more risk. **Would break if:** the
  tail's growth makes the split itself risky (a 2,000-line function); then T-109's split
  moves before the polish.

## How to verify
- `grep -c "^## 20" POSTMORTEM.md` counts the entries (33 at 24b5ccd, 34 with H-112's).
- `cat crates/blik/src/*.rs | grep -c '"blik: '` (the probe lines, 197); `cat
  crates/blik/src/*.rs | grep -c "if self.verbose\|if verbose"` (the guards, 155).
