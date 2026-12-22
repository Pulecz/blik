# 0200 - eframe 0.36.2 already carries the Wayland busy-loop fix blik vendored (D-212)

- **Date:** 2026-11-03
- **Commits:** (this)
- **Tier:** 2 (T-017's decision; the code is journal 0201)
- **Decisions:** D-212 (corrects D-111's premise), O-7
- **Done when:** the plan of 2026-11-02 (approved): D-212 records the fact, both experience KBs get
  it through this entry's feedback sections, no file is written into either KB.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik has carried its own copy of eframe (the egui crate that opens the window and runs the
event loop) since its first build: eframe 0.36.1 spun one CPU core at 100 % on Wayland while
the window was hidden, and the upstream fix (egui PR #8398) was merged but not released. The
copy, `vendor/eframe`, had a written removal condition: "once an eframe release carries the
fix" (O-7). D-111 (2026-10-08) then said the fix was "not in 0.36.2, so egui 0.37", and T-017
waited on egui 0.37 from then on.

That premise was wrong. eframe 0.36.2, published 2026-09-08, carries the fix. Planning T-016
(startup tuning, which waits on T-017) on 2026-11-02, the session compared the vendored
`src/native/run.rs` with 0.36.2's from the local cargo registry: the two differ only in blik's
start stamps and in `std::` -> `core::` paths; the fixed loop ("Don't switch to
`ControlFlow::Poll` here") is the same code. The Rust GUI study had found the same on
2026-10-12 (the egui `0.36.1...0.36.2` compare lists the fix as `c665f9be9d`) and told
music_player in a handoff the next day; blik never read that handoff, and its ledger kept the
wrong line for three and a half weeks. Nothing broke: the vendored copy has the same loop. The
cost was a fork kept alive for nothing, and T-016 held behind it.

D-212 records the fact and the order the owner approved: T-017 (blik onto crates.io
`eframe = "=0.36.2"`, the vendor deleted), then T-016, then T-055. The owner, 2026-11-03: "other
projects are waiting for the fix as well". The way blik's two experience KBs take news from a
project is a feedback section in that project's journal, which each KB reads with `make intake`
and passes on to its other projects by its own handoffs; a handoff file dropped into a KB fails
the KB's own checks (rust_lesson_learned README, "Sending something to this KB"). So the news
for the other projects is the two sections below.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`[patch.crates-io]`**: a Cargo.toml table that tells cargo "wherever any crate asks for
  eframe from crates.io, build this local folder instead". It is how blik swapped in its copy
  without touching the crates that depend on eframe (egui-file-dialog, egui-phosphor).
- **A patch release (0.36.1 -> 0.36.2)**: in Rust's 0.x versioning the last number may carry
  fixes only, so a crate written for 0.36.1 builds on 0.36.2 unchanged; egui 0.37 would have
  meant API changes and new versions of every egui add-on blik uses.

## Key files walked
- `vendor/eframe/BLIK-NOTE.md` - the copy's note: 0.36.1 + PR #8398 + the start stamps, and its
  removal steps (T-017 carries them out, journal 0201).
- `vendor/eframe/src/native/run.rs` against
  `~/.cargo/registry/src/index.crates.io-*/eframe-0.36.2/src/native/run.rs` - the evidence.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 0.36.2's other changes since 0.36.1 (std -> core paths, small fixes) change
  nothing blik relies on. **Would break if:** a test or the idle / occluded CPU check in T-017
  shows a difference. **DESIGN bet:** D-212.
- **Risk:** the Rust GUI study noted that eframe 0.36.2 with its default features pulls
  `quick-xml 0.38.4` (RUSTSEC-2026-0194) through accesskit. blik turns eframe's default
  features off; T-017 checks `cargo tree -i quick-xml` on both builds.

## How to verify
- `diff vendor/eframe/src/native/run.rs ~/.cargo/registry/src/index.crates.io-*/eframe-0.36.2/src/native/run.rs`:
  only `start_stamp` lines and `std` / `core` paths (while vendor/eframe still exists).

## Rust KB feedback
- **What should change:** a new story, fitting the index next to the vendoring lessons: a
  vendored backport kept after upstream released the fix in a patch release. blik vendored
  eframe 0.36.1 + egui PR #8398 (Wayland busy loop) from its first build; eframe 0.36.2
  (2026-09-08) carries the fix, yet blik's ledger (D-111, 2026-10-08) claimed "not in 0.36.2"
  and the fork stayed until 0.6.53 (blik c485232; this entry, D-212). The vendor note named a
  removal condition, but nothing checked it. The lesson to draw: a vendored backport carries a
  check that runs, not only a sentence: at each dependency update (or in a docs check) compare
  the patched function in the newest registry release with the vendored one, and read the
  upstream compare between the vendored version and the newest patch release.
- **Fan-out the owner asked for (2026-11-03, "other projects are waiting for the fix as
  well"):** every owner Rust project on eframe 0.36.1, vendored with PR #8398 or not, can move
  to `eframe = "=0.36.2"` and drop its copy (an unpatched 0.36.1 spins a core on Wayland
  whenever its window is hidden). Known: music_player (`vendor/eframe/UNDA-PATCH.md`, told by
  the Rust GUI study 2026-10-13, that handoff still unapplied there); chiku is on `=0.36.2`
  already. The KB's survey of the owner's Rust projects finds the rest.
- **Evidence:** this entry's "How to verify" diff; the Rust GUI study's handoff to music_player
  of 2026-10-13 (the compare `c665f9be9d`).

## GUI KB feedback
- **What should change:** `lessons/egui.md`, the lesson on the occluded Wayland spin ("Until a
  release has it, vendor the crate with the patch"): the fix is released, eframe 0.36.2
  (2026-09-08); the lesson's advice becomes "eframe 0.36.2 or newer; delete a vendored 0.36.1
  copy", and the README index row for it the same. blik's "Held (blik, 0.1 onward)" line stays
  true until T-017 lands (journal 0201), then reads "fixed: crates.io eframe 0.36.2".
- **Evidence:** as in the Rust KB section above.
