# S18 - windows_try: RUN

## The question this answers
T-071: does blik compile on Windows, and does its window open there? It has never been tried. The owner decides after it
whether Windows is part of 1.0, later, or not at all; so the trial has to say what breaks and how much work each part is.
The owner, 2026-12-23: build it and do the first launch only; every other test comes later.

## Where
`winpc`, the fleet's Windows 11 PC (Core i5-10500T, Intel UHD 630, 15.8 GiB), Rust 1.100.1 for
`x86_64-pc-windows-msvc`. How to book and use it: ../exarch/docs/windows-pc.md. blik's folder there: `C:\exarch\work\blik`.

## What it runs
1. The source of a commit, unchanged (`git archive` through `tar`): `cargo check -p blik --no-default-features --keep-going`.
   The errors are counted by file.
2. A throwaway patch, `port.patch` in this folder, that switches off what is Linux only. It is never applied to `crates/`
   (rule 3). It stops after 60 minutes of work, compiled or not.
3. `cargo build` of the patched source, then one launch on the PC's desktop with one made picture, and a screenshot.

## PASS criterion (written before the run)
1. PASS: the patched blik compiles, its window opens, and the screenshot shows the picture upright in its right colours.
2. FAIL: one of these does not happen within the time; the cause is named.
Either way RESULTS.md lists what had to be switched off, each with what a real port would need there. A PASS says that a port
is possible, not that blik works on Windows: files, keys, the trash and every feature are not tried here.

Needs the owner: no. The PC is not restarted: its desktop would be gone until the owner signs in there again.

Results: RESULTS.md.

