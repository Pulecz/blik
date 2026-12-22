# 0245 - A short seek's `seeking` true / false reaches the socket (T-188); B-62 filed, T-190 closed

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-135 (the media library organizer drives blik over mpv's JSON socket),
  D-190
- **Done when (TASKS T-188):** mpv's own property events reach blik's socket for mpv's
  properties (`seeking` at least), a video-test check sees `seeking` true then false on a short
  seek, and video-bench's seek rows on the headless rig are all valid.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A program that watches a property over blik's socket (`observe_property`, the media library
organizer and the bench do) gets a `property-change` line each time the value changes. blik
learns the value by reading it once a frame and comparing with the last one sent. A seek that
starts and ends between two of those reads reads false both times, so blik sent nothing, where
mpv sends `seeking` true and then false. B-51 lost 6 of blik's seek rows that way: the bench
waits for the false.

Now libmpv tells blik's video thread itself each time `seeking` turns true, and blik counts those
starts. At each read, when a seek started since the last read but both reads said false, blik
sends the two lines mpv would have sent, true then false. A seek the reads did see goes out as
before, once.

## Concepts explained (Rust)
- **A counter shared between threads.** libmpv's events arrive on blik's event thread, the socket
  is answered on the window thread. The count lives in an `Arc<AtomicU64>`: both threads hold the
  same number, one adds to it, the other reads it, with no lock.
- **A plain function for the rule.** `seek_missed` takes the counts and the two reads and says
  yes or no, so the unit test checks the six cases (a missed seek, none, a seen one either way,
  the first read, a new video whose count restarted) without a video.

## Key files walked
- `crates/blik/src/video.rs` - the `seeking` observation in libmpv, the count, `seek_starts`.
- `crates/blik/src/ipc.rs` - `seek_missed`, `ipc_sync`, `video_seek_starts`, the test
  `a_seek_between_two_polls_is_reported_once`.
- `scripts/video-test.py` - the `keys` part's ten keyframe seeks.

## Measured
- `just test` 522 passed, `just test-minimal` 442; clippy zero warnings with the package features
  and with `--no-default-features`; `just fmt-check`.
- `PARTS=keys just video-test`: ten keyframe seeks in a playing video, each sends `seeking` true
  then false. The same check passed on 0.6.67 too: on the headless rig blik's frames follow
  libmpv's events at once, so the read never misses a seek there. The miss needs a screen whose
  frames lag; the kit's B-51 boxes are where it showed.
- B-62 (headless, blik with this change, 3 pairs, both conditions): 18 of 18 seek rows valid a
  player, 312 rows, none invalid. Seek 10 s median blik 308 / mpv 101 ms, seek 2 s 302 / 102 ms.

## T-190 from the same run (closed)
B-59 on z20 had blik's window ratio over mpv above its fullscreen one (1.53 against 1.26x on
leningradskaya-aerial), and blik's own CPU higher in the window than fullscreen. T-190's done-when
asked whether the headless rig on desktop shows the same. It shows the ratio rising in the window
(1.52 / 1.85 / 1.66x against 1.44 / 1.44 / 1.50x), but not the cost: blik's extra over mpv is +1.2
to +1.5 points of a core in both conditions. mpv's vo draws less in a smaller window (1.2 -> 0.8 %),
blik's window thread hardly less (2.0 -> 1.8 %), so the ratio grows only because mpv's figure
shrinks. blik's own CPU falls in the window here, where on z20 it rose and its gap doubled. So the
growth is z20's (its window path on the Intel GPU, UNVERIFIED), and T-190 closes by its done-when
with no fix row.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libmpv reports every seek start to the observation, even one over within a
  frame. **Would break if:** libmpv folded a true -> false inside its own event queue; then the
  count misses it too (UNVERIFIED either way; the check passes, it cannot provoke the case).
- **Assumed:** a client cares that a seek happened, not when inside the poll: both lines go out
  at the read after the seek, so their times are the read's. The bench's seek times on a box
  where the read misses a seek carry up to one frame of delay.
- **Not covered:** the other mpv properties a socket serves from libmpv (`pause`, `eof-reached`,
  ...) still go by the per-frame read; a value that changes and changes back inside one frame is
  lost for them as before. None of them is known to flip that fast.
- **Open:** blik's seek is 3x mpv's headless (308 / 101 ms; B-59 on z20 294 / 98 ms). It is not
  the read: a video playing is read every frame. Where the 200 ms go is T-191's.

## How to verify
- `cargo test -p blik a_seek_between_two_polls`.
- `PARTS=keys just video-test` (the T-188 check).
- B-51's boxes: the next fleet video run's seek rows (the kit's).
