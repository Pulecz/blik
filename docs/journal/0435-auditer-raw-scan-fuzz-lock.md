# 0435 - auditer's 27: a RAW's preview scan bounded, the fuzz folder private, the fuzz lock followed

- **Date:** 2026-12-18
- **Commits:** `this commit`
- **Tier:** 2
- **Decisions:** none new; rows T-436 (the scan), T-437 (the fuzz folder and lock)
- **Done when:** the 27 ids of auditer's handoff of 2026-12-16 are answered: 2 fixed from the review, 3 fixed in
  fuzz/Cargo.lock, 22 accepted with their reason; `just test`, `just fuzz-test` and `just deny` pass

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
auditer reviewed the 0.6.134 fixes (96d5acc) and held them up; walking the entry points it found two older issues,
and its floor run found 25 advisories in lockfiles beside the main one.
- **88ca0337633e6902 (MEDIUM), the RAW preview scan, fixed (T-436).** A RAW file's preview is an embedded JPEG.
  When the RAW's own tables name none big enough, blik searches the file for the bytes `FF D8 FF` that start a JPEG
  and walks each candidate's chain of segments. A segment names its own length, so a crafted file can make every
  candidate's chain hop to the file's end: n/8 candidates each walking n bytes, minutes of CPU for a 200 MB download
  (blik takes up to 200 MB over HTTP by default) or a local file. Now all walks of one search share a budget of
  four times the file plus 1 MiB; a walk is charged the bytes it read even when it found nothing, and each candidate
  is walked once (it was twice). A real RAW walks its previews once and its rare false starts fail within bytes, so
  the budget is never near; the crafted file stops after about four walks.
- **4bda70af187f2eb2 (LOW), the fuzz harness's folder, fixed (T-437).** Without `BLIK_FUZZ_DIR` the harness makes
  its own folder in /tmp and writes `blik-fuzz-<pid>.cbz` into it. The folder took the umask's mode, so under a
  permissive umask another local user could plant a link at that name. It is now made 0700. Harness code, never
  shipped.
- **43300fae58641679, 4c444a824c44cd31, be8f776f31462295 (MEDIUM), fuzz/Cargo.lock, fixed (T-437).** The fuzz crate
  has its own lock. It kept serde_json 1.0.152 (three advisories the main lock left in 0432) and blik 0.6.133's
  workspace versions, which stopped auditer's `cargo fetch --locked`. It now holds the main lock's versions, and
  `just deny` (every release) runs `scripts/lock-follow.py`, which fails while any package both locks hold lags.
  The earlier "fuzz/Cargo.lock follows blik" commits were by hand; 0.6.134 missed it.
- **The 22 in spikes/wasm_filter/host/Cargo.lock (wasmtime 49.0.2): accepted risk.** That lock belongs to spike
  S19's measuring host (D-143, 2026-10-11), run once on this machine against blik's own test filters. No recipe
  builds it and nothing ships it; spike code is never promoted (rule 3), and blik's shipped wasmtime is 48.0.11
  (0432). Moving a frozen spike's lock would change a record, not a risk. auditer is asked to leave `spikes/` out
  of blik's floor, or to keep these 22 as accepted.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A work budget:** a counter every step takes from and the loop stops at zero; unlike a timeout it is the same on
  a fast and a slow machine, so the test can check it and a busy box cannot make it flaky.
- **The umask:** bits a process takes away from every file or folder it creates; `DirBuilder::mode(0o700)` asks for
  owner-only, and a umask can only take bits away, never add a group or other bit back.

## Key files walked
- `crates/blik-core/src/raw.rs` - `find_preview`, `jpeg_walk` (the budgeted walk) and `jpeg_in` (the old walk, now
  telling how far it read).
- `fuzz/src/lib.rs` - `own_dir`; `fuzz/Cargo.lock`; `scripts/lock-follow.py`; justfile `deny`, `fuzz-test`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no real RAW makes its JPEG walks read over four times the file. **Would break if:** a camera's RAW
  shows no preview where 0.6.134 showed one; the container tests hold the shapes S7 met (RW2, ORF, RAF, CR3, CR2).
- **Assumed:** the umask never takes an owner bit away (a umask of 0700 and over is not a working setup).

## How to verify
`just test` runs `a_file_of_false_starts_is_walked_a_few_times_not_once_per_start`; `just fuzz-test` runs
`own_dir_is_made_fresh_and_private`; `just deny` ends `lock-follow: ok`; `cd fuzz && cargo fetch --locked` passes.

## Experience KB feedback
- rust_lesson_learned candidate: a scan that restarts a parser at every signature match must share one work budget
  across the restarts; a per-call bound alone still leaves n starts times n work.

## Follow-up 2026-12-19: auditer's reply (its handoff, base auditer 04da4d5)
- Recorded there: the 5 real (fix 404f1cd; the 3 `fuzz/Cargo.lock` ones closed by its floor at b87dbbb,
  `88ca0337633e6902` and `4bda70af187f2eb2` open until auditer's review of 404f1cd, auditer T-133, on the
  owner's go) and the 22 spike-lock ids accepted.
- Two of the 22 gained CVE aliases and were stored again as `1154590a5f84cb22` and `72c77eee3ca9ae68`
  (an auditer bug, its T-134); blik's answer holds for them: the reason is the spike, not the advisory.
- 3 new, in the same spike lock: `60352a63f14818dd`, `14040cc7ebd80164`, `f8e1df4bf3431e9d`, the three
  advisories the main lock left in 750b28d (wasmtime 48.0.12). Accepted risk, the 22's reason: nothing builds
  or ships the spike, and moving a frozen spike's lock changes a record, not a risk.
- The ask to leave `spikes/` out of the dependency scan is auditer T-132 (open); until then each new advisory
  against the spike lock arrives as a finding. Finding details now travel inside `auditer_handoff.md` only
  (auditer D-222); blik keeps its `*_findings.md` skips, harmless.
