# 0061 - The viewer says when a JPEG is damaged

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-077 (T-045)
- **Done when:** a cut-off JPEG that the view decoder still shows carries a damage note, the
  viewer prints it above the status line; intact files carry none; unit test on a cut JPEG;
  the owner sees the line in H-19.

> Plain English for an owner who does not read Rust fluently.

## What + why
Spike S12 found that blik's JPEG decoder (zune-jpeg) shows a cut-off JPEG with its missing
part filled in grey and no error, so a damaged copy looks like an odd photo. Now every JPEG
the viewer decodes also gets the 0.5 ms structure walk that `blik check` uses. When the walk
fails ("cut off (no end-of-image marker)"), the note travels with the decoded picture, also
through the smaller fit-to-screen copy the prefetch makes. The viewer then prints it in
amber above the status line: `damaged JPEG: cut off (no end-of-image marker) - the
missing part shows grey`. A small file cut badly enough fails to decode at all and shows
the decoder's error as before.

## Concepts explained
- **Struct update syntax.** `Frames { damage: ..., ..Frames::still(img) }` builds a value
  from another one with one field changed - used where a scaled copy must keep the note.

## Key files walked
- `crates/blik-core/src/lib.rs` - `Frames::damage`.
- `crates/blik-core/src/decode.rs` - `decode_bytes` sets it.
- `crates/blik-core/src/check.rs` - `jpeg_damage`.
- `crates/blik-core/src/prefetch.rs` - `decode_entry`, `shrink_to_fit` keep it on the fit
  copy; `crates/blik/src/main.rs` - the amber line in the paint pass.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 0.5 ms per JPEG decode is free next to the decode itself (18 ms for 6 MP,
  S12). **Would break if:** a bench shows it - it runs on the decode worker, not the UI.

## How to verify
- `make test` (decode.rs `a_cut_off_jpeg_decodes_with_a_damage_note`).
- Owner (H-19, 2026-10-07): the amber line shows on the cut copy - "yes correct".
