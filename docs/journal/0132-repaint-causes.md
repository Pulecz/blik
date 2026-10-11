# 0132 - `--verbose` names what asked for each frame (T-056)

- **Date:** 2026-10-11
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new (unda's handoff 2, unda journal 0160; D-009's reactive model)
- **Done when:** T-056: an idle blik window prints 0 causes per second, and a test of the
  counter.

> Plain English for an owner who does not read Rust fluently.

## What + why
blik draws a frame only when something asks for one, so an idle window costs 0 % CPU. When a
frame comes that nobody expects, the question is who asked. egui records, for each frame, the
source line that requested it. With `--verbose`, blik now counts those lines and prints them once
a second, while frames come in:

```
blik: why: main.rs:3215=30 ipc.rs:96=12
```

That reads: 30 frames were asked for at `main.rs` line 3215, and 12 by the control socket.
unda prints the same `why:` line (its handoff 2). An idle window draws no frame, so nothing is
printed. `just ipc-test` checks both sides, now 117 checks:
- 3 idle seconds give no `why:` line;
- 1.5 s of socket requests give one.

## Key files walked
- `crates/blik/src/main.rs`:
  - `RepaintTally` (`add` a cause, `flush` once a second, the most frequent first) and its
    unit test;
  - the two lines in `ui()` that feed it under `--verbose`.
- `scripts/ipc-test.py`: the idle and busy checks on the `[ipc] server = "auto"` window.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a second's counts printed with the next frame are enough. **Would break if:**
  the last burst before an idle stretch matters; it prints when the next frame comes.

## The owner's package test (H-55, 2026-10-11)
The installed 0.6.31 passed the IPC test's idle and busy checks (117 of 117 in all).

## How to verify
`just ipc-test` (117), `just test`; `blik --verbose PICTURE` and watch for `blik: why:` lines.
