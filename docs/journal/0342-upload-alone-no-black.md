# 0342 - S34 with the picture's upload: no core goes black outside blik (T-287)

- **Date:** 2026-11-14
- **Commits:** `c4fd1ae` (arm E + the fleet run), `a0d1fbc` (arm F), (this) the record
- **Tier:** 3 (spike S34's arms; spike code, never promoted)
- **Decisions:** none new (D-316 the heal stays, D-317 the skip stays)
- **Done when:** T-287's row: S34 gets an arm that uploads a texture of the picture's size in the
  frame of a step's opens and shows the black or not; if not, the next difference to blik is
  written in the row
- **Tag:** none (no blik code changed, so no 0.6.101)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
In blik's collage, the first video core started after a page turn sometimes decoded black on
radeonsi. T-286's experiment build placed the trigger (journal 0336): the hidden current
picture's upload (1888x1416) in the frames where the six new cores start. With that upload skipped,
no core went black, and D-317 skips it since 0.6.99. Why an upload of one texture would black
a video core's decoder was not known. That is this row.

Spike S34 replays blik's open / close order of the cores outside blik, in a small eframe program.
On its own (arm A) it never blacked a core. This session gave it the upload:
- arm E: a 1888x1416 texture through egui's own path, in the frame of every step that opens
  cores;
- arm F: the same upload in each of 30 or 120 frames from the opens on, because in blik the upload
  waits for the JPEG decode and so lands while the new cores' decoders start.

The owner's order (2026-11-14): the fleet first, desktop only after. So each arm ran on testpc
through the fleet first, then here:
- testpc (RX 6700 XT, Mesa 26.2.6): A once, E twice, F30 once, F120 once;
- desktop (RX 9070 XT, Mesa 26.2.7): A once, E twice, F30 once.

Every run opened 33 cores and read each at 1 s: none was black, 297 core opens in all. F120 did not
run here: the box was busy twice (load 5.6 and 8.6, `fossilize_replay` and the owner's browser
over the rig's bar). It is an open item, not a result.

So the upload alone is not the cause. What blacks a core is something blik does with the upload
or around it. The candidates, written into T-290:
- the JPEG decode itself (4864x3648, about 71 MB, then a downscale) on a worker while the cores
  start;
- the cores' files going in through blik's calls thread, with property observers;
- the collage's cell stills and chrome.

blik blacks a core in every run once the heal and the skip are off (journal 0336), so the next
bisect runs in blik's experiment build, one switch at a time around the upload. That is T-290.

No package change came out of this, so 0.6.101 does not happen from T-287. The owner asked for
"T-287, then 0.6.101"; the 0.6.101 part depended on a call being named, and none was.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Why a spike that never reproduces still helps:** each arm that stays lit takes one suspect off
  the list. E and F took off "an upload of that size through egui's path in those frames", on two
  GPUs and two Mesa releases. The rest of the suspects are only in blik, so the bisect moves there.
- **The fleet run of a spike:** `spikes/vaapi_black/fleet.sh` ships the spike's binary, a blik for
  the route's log, and T-209's CC0 page to testpc through exarch's fleet; bench_kit travels at its
  HEAD beside the repo's committed files, so the spike's rig and preflight are the same code
  there.

## Key files walked
- `spikes/vaapi_black/src/main.rs` - `App::put_upload` and the `--upload` / `--upload-how` /
  `--upload-frames` flags.
- `spikes/vaapi_black/run.py` - passes them, prints each box's GL renderer and VA driver lines.
- `spikes/vaapi_black/fleet.sh`, `box.sh` - the fleet run.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the route's order from testpc's 0.6.100 log (16 steps, 33 cores) stands in for
  0.6.97's (14 steps, 27 cores in arm A's run of journal 0335). **Would break if:** the steps that
  blacked in blik are not in 0.6.100's route; the two steps that blacked (space, then Backspace)
  are both still in it.
  **DESIGN bet:** D-317.
- **Assumed:** the gradient's content does not matter; only the size and the call do. **Would
  break if:** the driver treats a real photo's upload differently (compression, a fast path); the
  decode-kept-upload-skipped switch of T-290 separates the decode from the upload.
  **DESIGN bet:** D-316.

## How to verify
- `bash spikes/vaapi_black/fleet.sh testpc "--hwdec auto-safe" "--upload 1888x1416"`: each arm's
  line `black or unsampled cores 0 of 33`.
- Here, with the box free: `python -I ../bench_kit/tools/busy.py -- nice -n 19 python -I
  spikes/vaapi_black/run.py full --upload 1888x1416 --upload-frames 120 --log
  bench/scratch/fleet-s34-testpc/image_viewer_organizator/bench/scratch/video/blackheal-blik.log`
  (the run that is still open).
