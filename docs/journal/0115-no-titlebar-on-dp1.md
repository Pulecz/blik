# 0115 - No sway titlebar on the bench's DP-1 windows (T-060)

- **Date:** 2026-10-11
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-122
- **Done when:** (T-060) a DP-1 reliability run logs no 3440x1385 window and A/B, A/C PASS.
  The code is in; the run is H-47 (the owner's go).

> Plain English for an owner who does not read Rust fluently.

## What + why
The repeat check of 2026-10-11 failed because sway drew its titlebar on some bench windows
and not on others (journal 0114). Your sway config sets no `default_border`, so sway uses
`normal`: a 31 px titlebar. Whether a window got it depended on the app and on the run, and
a window with a titlebar appeared 5-14 ms later. qView had one in 4 of 15 runs in A and in
11 of 15 in B. That mix was the FAIL. The headless rig never had a titlebar: the kit's sway
config says `default_border none`.

You ruled yes on H-46 (2026-10-11): the bench now does the same on your sway. After its
preflight, bench.py sends `swaymsg default_border none`. When the batch ends, it puts back
what your config sets. Your config has no such line, so that is `normal`.

## Concepts explained
- **`default_border`** is a sway setting for windows made from now on. Windows already open
  keep their titlebars. While a batch runs, a window you open yourself has none either.
- **Putting it back.** sway cannot report its current default, only the config it loaded
  (`swaymsg -t get_config`). bench.py reads the last `default_border` line there; with none,
  it uses sway's built-in `normal` (`prev_border`, checked by `--selftest-border`). A
  runtime change made by hand before the batch would be lost, but nothing makes one.
- **SIGTERM.** Python stops at once on SIGTERM and skips every `finally` block. A night
  script stopping a step with `kill -- -PGID` sends SIGTERM. bench.py now turns SIGTERM into
  a normal exit, so the `finally` still runs. It stops the contenders, goes back to your
  workspace and restores the border. Nothing can catch SIGKILL. After one, run `swaymsg
  default_border normal`.
- **The record.** Every CSV header and manifest has a `titlebar` line now, so later readers
  can tell old and new rows apart. Window-appears times from DP-1 runs before this commit
  carry the titlebar in some runs. No baseline is published yet (T-054), so nothing
  published changes.

## Key files walked
- `bench/bench.py`:
  - `prev_border`, `titlebar_off` and `titlebar_restore`;
  - `main()`: the SIGTERM handler, the call after the preflight, and the restore in the
    `finally`;
  - `self.rig["titlebar"]` and the manifest's `rig.titlebar`;
  - `selftest_border`.
- `bench/matrix.toml`: the new run `[t060-dp1]`. It does the repeat check again (A, B, a
  10 min pause, C, then A vs B and A vs C) and then XnViewMP's 50 -> 60 MP next (T-058).
  It is its own run, so `[reliability]`'s 2026-10-11 state and verdict (journal 0114) stay.
- `justfile`: `bench-test` runs `--selftest-border`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** with `default_border none`, sway draws no titlebar on any bench window, the
  X11 viewers' included (feh had one in 20 of 20 runs). **Would break if:** the t060-dp1
  CSVs still log `rect=3440x1385`. **DESIGN bet:** D-122.
- **Assumed:** `swaymsg -t get_config` returns the config that set the border. **Would break
  if:** your config moves `default_border` into an included file that get_config leaves out.
  The restore would then say `normal`. Today the config has no such line and no include.
- **Risk:** a SIGKILLed batch leaves new windows without titlebars until `swaymsg
  default_border normal`. The batch logs both the switch and the restore.

## How to verify
```
just bench-test
grep -n 'titlebar' bench/bench.py | head
python -I bench/chunks.py --status t060-dp1
```
The first prints `border selftest: ok (6 cases)`. The last lists six chunks, about 27 min.
On DP-1, with your go (H-47): `grep -c 'rect=3440x1385'` on each
`bench/results/*-t060-dp1-rel-*.csv` prints 0, and `bench/results/t060-dp1.verdict.md` shows
PASS for rel-AvB and rel-AvC.
