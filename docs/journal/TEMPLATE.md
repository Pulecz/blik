# NNNN - <title>

- Date: YYYY-MM-DD
- Commits / spikes: <hashes or spike names>
- DESIGN refs: <sections / decision IDs this touches>

## What + why
What this change does and why it was needed. One or two paragraphs. Do not restate the diff.

## Concepts explained (Rust / Wayland / GPU / terminal)
Only the idioms this change actually uses, 2-3 sentences each, aimed at an owner who does
not read Rust fluently. Example: what a trait object is and why the decoder dispatch uses
one.

## Key files walked
The few central files, and the one function or type that matters in each.
- path/to/file.rs - `TypeOrFn` - what it is responsible for.

## Assumptions + risks (the postmortem ledger)
The load-bearing part. One bullet per assumption, in this exact form:
- Assumed: <X>. Would break if: <Y>. DESIGN bet: <Z>.

## How to verify
Exact commands / steps to confirm the change works. What "correct" looks like.

## Open questions (optional)
Anything left unresolved, with a pointer to the DESIGN open-questions ledger (O-N) if it
belongs there.
