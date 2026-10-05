# Cull spike: RUN

## Risk this answers
v0.2 cull is DESIGN's differentiator but is marked PLANNED/build-direct with NO gating
spike, and it forces a data-model change the owner flagged: the v0.1 `Prefetcher` is a
frozen `Arc<[Source]>` + an **index-keyed** cache, so removing/moving an item shifts indices
and stales the cache. This spike proves the SHAPE before app code:
1. a **mutable playlist with stable IDs** (remove/move mutate a live list; nav still works),
2. an **id-keyed prefetch** over that mutable list that keeps the reactive ~0%-idle bet
   (D-5b),
3. **trash + single-level undo** (XDG trash via the `trash` crate; undo restores from
   trash),
4. **move-to-target** with the safety DESIGN omits: rename-on-collision + cross-filesystem
   (EXDEV) copy+delete,
5. **marks / multi-select** (act on marked-else-current; auto-unmark-on-delete).

See RESULTS.md for the verdict.

## !!! SAFETY - destructive spike !!!
This trashes, permanently deletes, and moves files. It **refuses to run** unless the target
dir contains a `.blik-cull-sandbox` sentinel file. **ONLY ever run it on a throwaway sandbox
built by `gen_cull_sandbox.sh`. NEVER point it at real photos.** Trash and move are
recoverable/reversible; `Shift+Delete` (permanent) is not.

## MEASURE RELEASE ONLY
egui/wgpu debug builds are ~5x slower per frame (CLAUDE.md / DESIGN D-5a). Build
`--release`, run the release binary directly.

## Build + sandbox
```
cd spikes/cull
cargo build --release
BIN=target/release/blik-cull-spike
SBOX=/tmp/blik_cull_sandbox
./gen_cull_sandbox.sh "$SBOX" 40      # dummy images + sentinel + target_1..3 + a collision seed
```

## Interactive checks
```
$BIN "$SBOX"
```
- riffle with arrows / hjkl (image loads on cursor move; HUD top-left shows `i/n marks=
  undo= status`).
- `m` marks the current (count rises); `c` clears marks.
- `Delete` trashes the target (marked-if-any else current) and auto-advances -> the file
  leaves `$SBOX` and lands in XDG trash (`trash-list` shows it). `u` undoes -> the file is
  restored and reappears in the list.
- `1` moves the target into `$SBOX/target_1`. Moving `img_001.png` there hits the seeded
  collision and must land as `img_001 (1).png`. `u` moves it back.
- `m` a few, then `Delete` -> batch trash; all auto-unmark; one `u` restores the whole
  batch.
- `Shift+Delete` permanently deletes (no undo) - the only non-recoverable op.
- `q`/`Esc` quits. Every op prints a `CULL ...` / `UNDO ...` line to stdout.

Verify the filesystem effects out-of-band:
```
ls "$SBOX"; ls "$SBOX"/target_1; trash-list | tail
```

## Idle CPU (the load-bearing proof: the rework kept the reactive bet)
Do a few culls first, then leave it at rest:
```
./measure.sh -w 4 -s 8 -f '[app_id="BlikCullSpike"]' -- $BIN "$SBOX"   # expect idle ~0%
```

## Expectations (PASS/FAIL in RESULTS.md)
| check | expected |
|-------|----------|
| nav after culls | list stays consistent; cursor sane; correct image shown (ids not positions) |
| idle CPU at rest | ~0% (mutable-list + id-keyed prefetch keeps D-5b) |
| trash + undo | file -> XDG trash; `u` restores it and re-inserts at its old index |
| move + collision | `img_001.png` -> `target_1/img_001 (1).png`; `u` moves back |
| cross-fs (EXDEV) | if a target is on another mount, move falls back to copy+delete (point target at another fs to exercise) |
| batch (marks) | Delete over N marks trashes all, auto-unmarks; one `u` restores all |
| permanent | Shift+Delete removes the file, no undo offered |

Heavy/real runs stay the owner's - but for THIS spike, only ever on throwaway copies.
