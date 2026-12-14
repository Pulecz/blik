# NNNN - <short title>

- **Date:** YYYY-MM-DD
- **Commits:** `<hash>` (one or more; the code this entry describes; `this commit` for the one it ships in)
- **Tier:** 2 | 3 (spike Sn)
- **Decisions:** D-nnn, D-mmm (what this implements or changes)
- **Done when:** <the line agreed before code was written>
- **Disk:** <before -> after, the tool> (only when this change adds a run that leaves files)
- **Tag:** vX.Y.Z (only if this entry comes with a milestone tag)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
One or two paragraphs: what changed and why (the problem, the D-nnn it implements).

## Concepts explained (Rust / Wayland / GPU / terminal)
Only the idioms actually used, two or three sentences each, enough to follow the code.

## Key files walked
- `path/to/file.rs` - `TypeOrFn` - what it is responsible for.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** <treated as true>. **Would break if:** <what invalidates it>.
  **DESIGN bet:** D-nnn.

## How to verify
Concrete commands and what to look for. Real-data steps are the owner's to run (an `H-n`
item in TODO_human.md).

## Open questions (optional)
Add design questions to the DESIGN open questions ledger (O-n), not only here.

## Standard feedback (optional; the standard pulls it with `make feedback`)
- Helped: rule <n>, <one line: what it caught or saved>.
- Hurt: rule <n>, <one line: what it cost or blocked>.
- Never applied: rule <n>, <why it did not come up here>.

## Review fold-in (only for external-review entries)
Source: <who / which tool>, <date>. Transcript deleted after this entry.
- **Taken:** <point>. Reason. D-nnn added or superseded / task id.
- **Not taken:** <point>. Reason.
