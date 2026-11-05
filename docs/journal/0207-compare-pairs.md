# 0207 - a list opens as compare pairs: next / prev move both panes one pair (T-159)

- **Date:** 2026-11-03
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-217, D-136, D-210, D-211
- **Done when:** T-159's, with the forms ruled 2026-11-03 (the owner: "loadlist flag
  (Recommended)"): `blik --compare-pairs A1 B1 A2 B2 ...` and `["loadlist", PATH,
  "compare-pairs"]` open compare with pictures 1-2 as reference and active, 3-4 next, and so on;
  next / prev move both panes to the next / previous pair; the link, `z` and blink work as
  today; an odd count refuses with a line; closing compare leaves the list as plain pictures;
  `just compare-test` and `just ipc-test` check each; DESIGN 17 says it; released as 0.6.54.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
a media library organizer grabs the same frame from a source video and from a video re-encoder's copy as two PNGs, and wants
to blink and zoom the two, pair after pair (a media library organizer T-526). blik's compare view (`d`) already
blinks and links zoom, but it riffles the active pane alone past a fixed reference. Now a list
can open as pairs: the pictures go in as A1 B1 A2 B2 ..., A the reference and B the active
pane, and next / prev move both panes at once to the next pair.

How it works, in the order blik does it:
1. The list is the plain list, in the order given; nothing new is stored but a "pairs" flag on
   the compare state. The cursor sits on the active picture (index 1, 3, 5, ...); the
   reference is the other picture of its pair.
2. Every navigation (keys, the wheel, `playlist-next`, `set_property playlist-pos`) goes
   through one function, `go`. With pairs on, `go` turns the index asked for into a pair: one
   step forward or back is the next or previous pair, any other index is the pair holding it,
   and the ends hold. It then sets the reference to that pair's other picture and moves the
   cursor. The math is one small function in blik-core (`compare::pair_target`) with a test.
3. `x` swaps the two panes inside the pair; the side the active pane is on (first or second
   of the pair) is kept on later pairs, so a swapped view stays swapped.
4. Once a frame, and before every pair step, blik checks the pairs still hold: an even list,
   and the two panes in one pair. A Delete, an append over the socket, or `shift+x` (a new
   reference of your own) breaks that; the pairs end with a status line and compare stays as
   it was before T-159. The check runs before each step too, because over the socket an
   append and a `playlist-prev` can arrive in one frame.
5. An odd count is refused before the list changes: the command line exits 2 with the line,
   the socket answers with the line as its error and keeps the shown list.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **One choke point:** blik moves the cursor through `go` from every input. Putting the pair
  rule there, instead of in each key, is why the wheel and the socket got pairs for free.
- **`Option` as "not my case":** `compare_pairs_target` returns `None` when pairs are off, and
  `go` then falls back to compare's old rule (skip the reference). `match` on it reads as "pairs
  decide, else the old rule".

## Key files walked
- `crates/blik-core/src/compare.rs` - `pairs` on `Compare`, `pair_target` and its test.
- `crates/blik-core/src/ipc.rs` - `LoadMode::ComparePairs` (`compare-pairs`), a parse test.
- `crates/blik/src/compare.rs` - `compare_pairs_start`, `compare_pairs_hold`,
  `compare_pairs_target`; `shift+x` ends pairs.
- `crates/blik/src/ipc.rs` - the odd-count refusal before the list is replaced; `loadfile`
  refuses the word.
- `crates/blik/src/main.rs` - `--compare-pairs`, its checks (an even count, no folder, every
  argument a picture blik lists), `go`.
- `scripts/compare-test.py` (`run_pairs`, 24 checks), `scripts/ipc-test.py` (section P, 15).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a media library organizer sends a pair as reference first, copy second. **Would break if:** a media library organizer
  wants the copy as the reference; `x` swaps, and the side is kept, so a media library organizer may send either
  order and press `x` once.
- **Assumed:** a path in the list that is not a picture is rare. **Would break if:** a media library organizer
  sends a list with a missing file; over the socket the line still becomes an item (it fails
  to decode on screen) so the pairs stay aligned; on the command line the start is refused.
- **Risk:** `shift+x` ending the pairs could surprise; its status line says so.

## The test run (2026-11-03)
`just test` 470, `just test-minimal` 413, clippy 0 on both builds, `just fmt-check` clean. `just
compare-test` 60/60 (24 new: the odd count refused, l / h by pair, x then l keeps the side, the
linked zoom, b held, same region 0.5 and `z` 1.0 on the stripes pair, l on the last pair stays,
Esc leaves 6 pictures and h moves one). `just ipc-test` 161/161 (15 new: loadlist pairs at pos
1, next 3, prev 1, a jump to 2 lands on 3, an odd list refused with the list kept, loadfile
refused, an append ends the pairs and prev then moves the active pane alone).

## The owner's package test (H-89, 2026-11-05)
0.6.54's package (T-159, T-162, T-148, T-016's libmpv at the first video): every step passed. Two
photo pairs (a sharp PNG and a quality-6 JPEG of it) opened with `--compare-pairs`: `l` and `h`
moved both panes a pair, `b` held showed the source in the left pane, `=` zoomed both panes (the
owner: "same as scroll wheel", as meant). Delete showed the next photo at once and `u` brought
the first back (the folder held 3 photos again, the scratch trash none). A 10 s clip played with
its tone; a 12 MP HEIC cut in 512 px tiles showed whole, no seams. `just installed-test` on the
installed package: chrome 33/33, dialog 29/29, video 150/150. The first run waited ~40 min for
the rig's load bar (other jobs' ffmpeg encodes) and then lost one video check to the test's own
focus guard, which read sway's focus once before sway had focused the new window; the part passed
3 of 3 alone, the guards now wait up to 5 s (78ca4ad). v0.6.54 tagged on e4b9d17.

## How to verify
- `blik --compare-pairs a.png a-copy.png b.png b-copy.png` - the copy left (active), the source
  right; `l` shows the next pair.
- `just compare-test`, `just ipc-test`.
