# 0098 - The bench never kills by name (unda's handoff, item 1)

- **Date:** 2026-10-08
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** the owner's global rule (~/.claude/CLAUDE.md line 1); D-113
- **Done when:** no kill by name in any script (a guard in `just bench-test`), a decoy test, the
  owner's processes checked alive after a batch

> Plain English for an owner who does not read Rust fluently.

## Report back to unda
blik applied item 1 at this commit. bench.py's `pkill -x` at 528 / 556 / 1059 is replaced by:
- the recorded pid group;
- a sweep of the processes whose environ carries the batch's `BLIK_BENCH_TOKEN`;
- owner canaries (foot, claude);
- `scripts/no-kill-by-name.py` (your guard) in `just bench-test`.

## What + why
On 2026-10-08 unda's bench session ran `pkill -x foot` to close one test terminal. That killed
every foot of the owner, the Claude session included. The owner made "never kill by name" the
first line of their global rules. blik's bench had the same habit: after every viewer it ran
`pkill -x <viewer>` as a second net. With the owner's own feh or imv open on another workspace,
that line would have closed it.

Now a process is stopped only if:
- **we started it:** blik kills the pid group recorded at launch; or
- **we can prove it's ours:** every contender's environment carries a random token made for
  this batch (`BLIK_BENCH_TOKEN`). A sweep kills only processes whose `/proc/<pid>/environ`
  holds it. Nothing else sets that variable, so nothing else matches.

Three related changes:
- A window that sits on the bench workspace and is NOT ours is left alone. The run is noted
  instead of the window being killed. Its title is no longer logged (it was the owner's text).
- **Owner canaries:** before a batch the bench records the pids of the owner's terminals (foot)
  and Claude sessions. After the batch it checks every one is still alive and writes the count
  in the manifest. The first record: 18 foot and 6 claude processes.
- `scripts/no-kill-by-name.py` (unda's guard) fails if any `.sh`, `.py`, `.rs` or `.just` file
  calls `pkill`, `killall`, `kill $(pgrep ...)` or `pgrep | xargs kill` in code. `just
  bench-test` runs it over bench, scripts, crates and spikes.

## Measured (2026-10-08)
- **A decoy test:** a `sleep 60` with the token and a `sleep 60` without it. The sweep killed
  the first and left the second alive.
- The guard: 0 kills by name.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** every contender helper inherits the environment. **Would break if:** a viewer
  starts a helper through a service (D-Bus activation into the owner's session bus). That helper
  then neither carries the token nor dies with the run. It shows as CPU or windows that outlive
  the run. bench_kit's private D-Bus (no activation) closes that hole for headless runs.
- **Assumed:** a canary that disappears means the bench killed it. **Would break if:** the owner
  closes a terminal during the batch. The log then names it, and the owner can tell.

## How to verify
- `just bench-test`.
- After a batch: the log line "owner canaries: N recorded, all alive".
