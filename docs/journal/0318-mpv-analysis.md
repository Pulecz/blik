# 0318 - the targeted mpv analysis, T-258's condition, blik against the embedders (T-257, T-258)

- **Date:** 2026-11-13
- **Commits:** b7bc03f (D-306, D-307), d8247f6 and bd72883 (RESEARCH_libmpv sections 7-10, the
  Searches line, SURVEY), 6cd5b24 (DESIGN 32), fae8514 (`ONETILE_HWDEC`), (this) the results
- **Tier:** 2
- **Decisions:** D-306 (the video direction around the public release), D-307 (mpv's protocol on
  every video path), D-305 (a core's texture before libmpv's first frame)
- **Done when:** T-257: DESIGN 1's `Searches:` line and SURVEY rows for every tool named, the
  closest read from its own repository; RESEARCH_libmpv.md maps each issue to mpv's source with
  file:line; each embedder's first draw, thread, context and pacing written down; measured on the
  rig against blik 0.6.92 for each one that runs headless (first frame, drops, CPU); a cheap-wins
  list with sizes; a sized list of what an own path replaces; a proposal. T-258: what besides the
  resize the trigger needs, and the mechanism, named with evidence, or UNVERIFIED with what was
  ruled out.
- **Status:** done; the proposal is the owner's to rule (the session's final report).

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
The owner asked whether rewriting blik's libmpv layer is worth it, and what libmpv makes hard.
The rulings (D-306): before the public release, read mpv's source for every issue blik hit and
measure blik against the other libmpv players; after it, a hybrid where blik decodes the clip
compare itself (DESIGN 32). This entry is the reading, the measurements and T-258's answer.

**The reading** (RESEARCH_libmpv sections 7-10) found three limits no setting removes: the client
API has no shared clock for several players, the render API draws with mpv's older renderer
(no gpu-next, no Vulkan, on master too), and frames reach blik only drawn. It also found the
200 ms wait mpv's video output keeps for its client (`flip_page`), behind T-191, T-256 and now
T-264. Six embedders were read from their source: none plays several videos in step, none steps
back other than through mpv's own command, and nobody else waits for the video's shape before
the first draw.

**The measurements** (B-74, B-75): with blik 0.6.92 against mpv, Celluloid and Haruna on 24 CC0
clips, blik's seeks now equal mpv's (143 against 136 ms), no player drops frames, but blik's first
video frame takes 503 ms against mpv's 137. It comes in steps of about 200 ms, and libmpv's log
shows why: in every blik start the video output waited out its 200 ms for blik's render one to
three times; blik called no render for about 0.6 s after mpv was ready. That is the largest
cheap win the reading found, and it is T-264.

**T-258**: the black tile needs three things together. Turning each off alone on the same build:
- the texture resized in place before libmpv's first frame (`BLIK_T256=old`): 10 of 10 dark;
- the same with software decoding (`ONETILE_HWDEC=no`): 15 of 15 lit;
- the same with vaapi on another GPU (laptop's Iris Xe): 15 of 15 lit.
So it is the vaapi interop on AMD's radeonsi driver. Which driver state breaks is not pinned:
that needs a small program outside blik and a GL trace, and a mesa bug report if it repeats there
(T-265, the owner's ruling, since D-305 already avoids the trigger).

## Concepts explained
- **vo_libmpv's 200 ms.** mpv decodes on its own threads and hands each frame to its video
  output. Inside libmpv that output is blik: after giving blik a frame, it waits up to 200 ms for
  blik to draw it, then logs "not being called or stuck" and moves on. Standalone mpv draws in its
  own thread and never waits like that; any client that does not draw promptly loses the time.
- **The vaapi interop.** With hardware decoding the frame lives in GPU memory the decoder owns.
  mpv shares it with OpenGL as a dmabuf (a handle to GPU memory) imported into textures it makes
  for each frame. On AMD that import plus blik's earlier in-place change of its own texture left
  libmpv drawing black; on Intel, or with software frames uploaded instead, the same steps draw.
- **Why the measurements ran where they did.** The PC was busy at first (a VM and browsers), so
  the timed runs waited for its load check; spike S31 and T-258's second GPU ran on the laptop
  laptop over exarch's fleet (testpc was off the network). A box's numbers never pool with
  another's.

## Key files walked
- `RESEARCH_libmpv.md` sections 7-10 - mpv's source per issue, the step back, what an own path
  replaces, the embedders.
- `DESIGN.md` 32 - blik's own video path after the release.
- `BENCHMARKS.md` B-74, B-75 - blik against the embedders.
- `scripts/video-test.py` `onetile` - `ONETILE_HWDEC`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the first-frame waits are blik's to remove (the window thread or the first
  render). **Would break if:** the waits are mpv's first shader compile inside the render call,
  which blik can only move, not skip. **DESIGN bet:** D-243 (the window thread never waits on
  libmpv's core).
- **Assumed:** D-305's new texture per size keeps every user off T-258's trigger. **Would break
  if:** another path still resizes a core's texture in place before its first frame on AMD with
  vaapi (the view and the collage go through the same `Video::target`).
- **Assumed:** the three libmpv limits stay until DESIGN 32's path. **Would break if:** mpv merges
  a gpu-next render API (PR #16818, a draft): then the colour half of DESIGN 32 changes.

## How to verify
- `BLIK=/usr/bin/blik python -I bench/video-bench.py --rig headless --players blik,mpv --pairs 1
  --conditions fullscreen --no-grid --clips 'vhd-*' --mpv-log`, then count `not being called or
  stuck` in each `bench/scratch/video-bench/blik-*/mpv.log`.
- On the branch `spike/t256`'s build: `BLIK=<its blik> BLIK_T256=old PARTS=onetile ONETILE_RUNS=10
  python -I scripts/video-test.py`, once as is and once with `ONETILE_HWDEC=no`.
