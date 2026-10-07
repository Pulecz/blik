# 0076 - Spike S11 PASS: burst grouping on drone frames (T-026)

- **Date:** 2026-10-07
- **Commits:** 8e6f9ff, 7e75d14 (the spike), this commit (the verdict)
- **Tier:** 3 (spike S11)
- **Decisions:** D-090 (the verdict), D-058 (gate), D-086 (drone frames), D-091 (the T-046
  ruling, given in the same owner message)
- **Done when:** RESULTS.md Verdict PASS or FAIL with false-merge / false-split rates.

> Plain English for an owner who does not read Rust fluently.

## What + why
The question: can "these photos belong together" be decided without machine learning, from
two things alone?
- **When** each photo was taken: shots a fraction of a second apart.
- **What it looks like:** a 64-bit fingerprint (dHash) of a tiny 9x8 grey version.

The risk (R-10) was a false merge: grouping two different shots together hides one of them in
the cull.

Two test sets, in spikes/burst_grouping/RESULTS.md:
- **Synthetic camera bursts.** They pass, but only at one setting: compare each photo with the
  group's FIRST photo, at a distance of 12 bits.
- **Your drone footage.** Three 10 s pieces of one flight. Nothing merged at any setting. The
  cleanest mode compares each frame with the PREVIOUS one, which follows the drone's slow
  drift. The first-photo mode chops a moving shot into pieces every half second.

So the gate passes: grouping can be built. Which comparison mode is best depends on the kind
of photos, so blik will make the mode a setting. The sample is thin, with one video and two
boundaries between pieces. The spike stays in the repo as a tool, and more videos can run
through it any time (`S11_MAX`).

## Concepts explained
- **dHash.** Shrink the picture to 9x8 grey pixels and write one bit per neighbour pair: is
  the left one darker? Similar pictures give similar bit patterns. The number of differing
  bits (the Hamming distance) measures how different they look.
- **Output guard.** The spike prints only `label key=number` lines. Your `grep -c` printed 0,
  so no file name or path could have been in what you pasted.

## Key files walked
- `spikes/burst_grouping/src/main.rs` - `generate`, `run`, `group`, `score`.
- `spikes/burst_grouping/extract.sh` - the ffmpeg frame cut.
- `spikes/burst_grouping/RESULTS.md` - numbers + findings.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** three pieces of one flight stand in for "different shots". **Would break if:**
  real camera bursts of one subject sit closer than 12 bits. The app's threshold is then a
  setting, and the synthetic set says thr 14 already merges a re-shoot. **DESIGN bet:** D-090.
- **Assumed:** 640 px frames hash like full-size photos. **Would break if:** the app hashes a
  different size. dHash shrinks to 9x8 anyway, so the input size barely matters.

## How to verify
`cd spikes/burst_grouping && cargo run --release -- generate ../../bench/scratch/burst-grouping
&& cargo run --release -- run ../../bench/scratch/burst-grouping` reproduces the synthetic
table. The drone rows are in RESULTS.md (owner run, H-23).
