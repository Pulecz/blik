# S28 - collage_video_cells: RUN

**Status (2026-11-07):** written; built and run in the same session (the owner, 2026-11-07:
"Spike it in this plan").

**Risk (T-171, D-226):** the owner, 2026-11-06: "task to try out 'Cells of one list' later". The
picture collage (D-141) lays one list's pictures into cells; a video cell would play through its own
core and, at its end, take the item N further on in blik's one list. DESIGN 25's tiles (D-226)
give each tile an mpv with its own list instead. Does walking one list from the host cost anything
beside the tiles: more CPU or memory, dropped frames, a longer gap when a cell goes on to its next
clip? The cost of a core per cell is S27's (PASS, D-225); what S28 adds is the switch.

**Criterion (T-171's done when, agreed 2026-11-07, written before the run):** one spike binary,
two modes over the same list of twelve entries (S27's six CC0 1080p clips with sound,
public-videos-1, 20 s each, then the same six moved on by three so every cell changes scene and
codec), six cells (3 x 2) in one glow window on bench_kit's headless rig, all six with sound:
- `--mode tiles` (D-226): cell i's core gets its own playlist, entries i and i + 6; mpv moves on.
- `--mode cells` (T-171): cell i's core loads entry i; at its end (END_FILE, reason eof) its event
  thread loads entry i + 6, as a host walking one list.
3 runs of 30 s from one second after all six play (the switch at about 20 s falls inside), the
order alternating. PASS needs all of:
- 0 dropped frames in every cell in cells mode (`frame-drop-count`, summed across the switch:
  mpv starts its counters again at each new file);
- cells' CPU, RSS and VRAM (medians) at most 1.2x the tiles';
- `hwdec-current` set and not "no" on every core.
Reported beside, not judged: the tiles' own drops; the switch gap in each mode (the spike's
end-file line to the cell's next playback-restart).

**Bar 2 (the rerun, the owner 2026-11-07: "Rerun with warm-up"; written before it ran):** run 1
(above) FAILed on one cold cells run (RESULTS.md). The rerun keeps every line of the bar and the
list, and adds:
- one unrecorded warm-up run per mode first (cells, then tiles; 30 s each, as B-55's warm-up
  pair), then 3 judged runs alternating as before; the warm-ups' drops are reported beside, never
  judged;
- a time on every counter step: each 0.25 s sample where a cell's drop count rises is kept with
  its time from the measure's start and from that cell's own switch (negative before it), so a
  drop is placed at the start, at the switch or elsewhere;
- the same gate as run 1: three passing `scripts/rig-preflight.py` in a row before each run
  (foreign busy cores on the contenders' L3), never forced; load1 is recorded, not gated (the
  owner's own programs, llama-server among them, stay as they are).
PASS needs the bar's lines over the 3 judged runs. `run.py --warmup` turns the warm-ups on; the
times go into the run lines (`drops_at`).

**What runs** (from the repo root):
```
python -I ../bench_kit/tools/marker.py
python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path spikes/collage_video_cells/Cargo.toml
python -I ../bench_kit/tools/busy.py -- python -I spikes/collage_video_cells/run.py --dry
python -I ../bench_kit/tools/busy.py -- python -I spikes/collage_video_cells/run.py --runs 3 --secs 30
python -I ../bench_kit/tools/busy.py -- python -I spikes/collage_video_cells/run.py --runs 3 --secs 30 --warmup
```
`blik-collage-cells-spike --mode tiles|cells [--sound all|focused] --ipc-dir DIR CLIP...`: an even
list, two entries per cell; the options, render contexts and sockets as S27 (`keep-open=no`,
`idle=yes` in place of S27's `loop-file=inf`). The source started from S27's (spike to spike;
never into crates/). `--dry` runs 2 cells once per mode for 8 s. run.py waits while
`scripts/rig-preflight.py` refuses (foreign busy cores) and stops after 300 s (never forced).

Nothing here takes the owner's display, sound or files. Results: results/ and RESULTS.md.
