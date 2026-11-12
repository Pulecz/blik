# 0310 - a media library organizer's round 0351 applied: a killed tile helper, the header over the socket; desktop's video budget

- **Date:** 2026-11-12
- **Commits:** c3a67bb (the budget, D-300); (this) the SIGKILL check and the idle-window wait in
  `tilesock`, the answers, the runs
- **Tier:** 2
- **Decisions:** D-300 (new); D-227 (a socket per tile), D-232 (a tile's own header fields), D-290
- **Done when:** T-249: the owner rules desktop's video budget and three runs in a row pass it (ruled
  "T-249 A": 160 s until T-241, D-300). a media library organizer's handoff of 2026-11-12: its items 2 and 3 answered,
  each answer measured on blik 0.6.88, in a handoff to a media library organizer.
- **Status:** a media library organizer's items 2 and 3 answered and measured, the handoff sent; T-251, T-252 and
  T-253 opened; T-221 waits on T-251 and T-253. T-249 ruled, its three runs in a row not met: it
  waits on T-250, and T-243 on T-250 and T-253.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
**desktop's video budget (T-249).** Six 4-rig runs took 147-151 s against D-290's 150 s (journal
0309). The owner chose option A: 160 s until T-241's merged launches, then 150 again (D-300, and
T-241's done-when now says so). `scripts/suite-budgets.txt` holds the number.

**a media library organizer's handoff (round 0351).** a media library organizer wrote down, from its code, what it sends each tile helper
(`../a media library organizer/docs/blik-tile-sequence.md`). Two facts differ from the picture blik's T-221 replay was
built on: a media library organizer sends videos as local paths in one `loadlist ... replace`, not http:// lists
(pictures come as `http://.../blob/...` and go in view tiles); and a media library organizer waits only 5 s for a
helper's tile socket, then kills the helper and retries into a new window. a media library organizer asked:
- **Does a SIGKILLed helper's tile leave the window?** Yes, once the tile is open. The helper
  holds a connection to the window until its tile closes. The helper sets no signal handler (the
  handlers are set up after the `--tile-into` branch has exited), so SIGTERM and SIGKILL both end
  it at once, and the kernel closes its connection either way; the window reads that end and
  closes the helper's tiles (`tiles_owner_gone`). `tilesock` only checked SIGTERM; it now checks
  SIGKILL too.
- **But a helper killed before its tile opens** leaves its window open and empty for good, if it
  was the helper that started the window. The window was started in a session of its own, so it
  outlives the helper, and a tiles window that never had a tile waits for one (made for a window
  started by hand). a media library organizer's retry opens a second window beside it. That empty window, a dark area
  with one line of text, may be part of what the owner saw as a black tile (T-221). The fix is
  T-251: such a window quits when its helper is gone and no tile came.
- **Can the bearer id go over the socket instead of argv?** On a bare video tile, yes: blik passes
  `set_property http-header-fields` to the tile's mpv core. But a media library organizer's videos are local files, and
  the lists that read `/blob` are view tiles, where blik's own HTTP reads take the fields from argv
  only; a plain blik window is the same. T-252 opens that path (later, with a media library organizer T-753).

## Concepts explained
- **Why a killed process still says goodbye.** A socket is a file the kernel holds for the
  process. When the process ends, however it ends, the kernel closes it, and the other side reads
  "end of stream". blik's window treats that end as "this helper is gone", so it needs nothing
  from the helper itself.
- **Why the window outlives its helper.** The helper starts the window with `setsid`, a session of
  its own, so that closing a terminal or killing the helper does not take the window and every
  other tile with it. The price is the case above: nothing tells that window its helper died
  before asking for a tile.

## Key files walked
- `crates/blik/src/tile_into.rs` - `run` (connect, `blik-tile-open`, wait for the tile's close) and
  `start_window` (setsid, up to 10 s for the socket).
- `crates/blik/src/ipc.rs` - `Incoming::Closed` calls `tiles_owner_gone` for the window's socket.
- `crates/blik/src/video_tiles.rs` - `tiles_owner_gone`; the empty window that never had a tile
  waits (`:1100`); `OwnFlags.headers` set on a core before its list.
- `scripts/video-test.py` `tilesock_part` - the new SIGKILL check (tile 5).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the probe's early kill (as soon as the helper had forked its window) is the same
  case as a media library organizer's kill after 5 s with the window still starting. **Would break if:** the owner's
  slow start is the window answering but the tile open failing; then the helper prints its error
  and exits 1 by itself, and no empty window stays. **DESIGN bet:** D-227.
- **Assumed:** the empty window is part of T-221's black tiles. **Would break if:** a media library organizer's play
  logs no "blik tile did not start in its window" line while the owner sees a dark tile; then
  T-221 has another cause, and the replay with a media library organizer's real sequence is the next check.
- **Assumed:** 160 s holds the suite until T-241. **Would break if:** a part added before T-241
  pushes a run past it; then the part is weighed against T-241 first, not the budget raised again.
  **DESIGN bet:** D-300.

## Results (2026-11-12, `/usr/bin/blik` 0.6.88)
- **The probe** (one headless rig, the scratchpad's `arus_probe.py`):
  - a helper SIGKILLed after its tile opened: 5 of 5 tiles closed, their windows quit;
  - a helper SIGKILLed as soon as it had forked its window: 3 of 3 windows still open 8 s later,
    answering on their socket, no tile socket;
  - `set_property http-header-fields "X-Probe: sock"` before the first `loadlist` of an http://
    picture: bare tile `success`, the GET carried it; view tile and plain window `property not
    found`, the GET carried none; with the field on argv all three GETs carried it.
- **The video suite against 160 s (T-249)**, `RIGS=4 VIDEO=all SUITES=video just installed-test`
  on /usr/bin/blik, back to back (the pass mark of the run before cleared each time):

  | run | checks | seconds (budget 160) | the FAIL |
  |---|---|---|---|
  | 06:21 | 385/385 | 148 | - |
  | 06:24 | - | - | refused: rig-preflight FAIL, the owner's browsers at 177 % of a core |
  | 06:24 | 384/385 | 146 | `tilechurn`'s tile 4 logged lit 0.00 once (T-253) |
  | 06:27 | 382/385 | 176 | three, below; every part slower |

  The 06:27 run: `tilesock` took 33 s (9 s in the first run), `tilechurn` 30 s (11); rig-preflight
  had passed at its start (load 3.35); the owner's terminal started a python at 06:27. Its three
  FAILs all read "too slow": `tilechurn`'s tile logs held no lit sample in time, `arustiles` ended
  on a FileNotFoundError (errno 2 with no path, a socket not there yet), and `tilesock`'s first
  check had waited a fixed 1.5 s for the window's "tiles open" line. That last one was a check
  that waited on a fixed hold for an event; it now waits for the line, then holds the 1.5 s it
  measures (`PARTS=tilesock` after it: PASS, 8 s). The others go to T-250. So T-249 has its
  ruling and two runs inside the budget, not three in a row: it waits on T-250.
- **The dark sample (T-253).** In the 06:24 run, tile 4 of `tilechurn` (the tile whose files change
  shape) logged `render 724x483 (was 858x483)` at 4.717 s and `lit 0.00 0.00 0.00 after 1.0 s` at
  5.720 s, while its clip played on to its end at 6.1 s; its six other samples read 1.00. Journal
  0309's six runs never had it. This is blik alone showing T-221's black tile once, so T-221 now
  waits on T-251 and T-253.
- **The SIGKILL check** (`tilesock`): PASS in the 06:21 and 06:24 runs and after the wait fix.
- Open tasks after this entry: 22 (21 open or waiting, T-144 parked).

## How to verify
```
PARTS=tilesock just video-test                     # the SIGKILL check: tile 5 owner gone
RIGS=4 VIDEO=all SUITES=video just installed-test  # the suite against desktop's 160 s
```
