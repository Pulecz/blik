# 0193 - JPEG XL under blik's ceiling, without the second copy (T-149)

- **Date:** 2026-10-29
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-206 (jpegxl-rs's session API; jpegxl-sys named for its sample type), D-202
- **Done when:** a JPEG XL over the ceiling is refused with the ceiling's line before any
  pixel buffer exists (a test on a committed solid 4096 x 4096 fixture at a 16 MB limit); the
  existing JPEG XL fixture tests pass unchanged; memcap: the 216 MP JPEG XL is refused at 512,
  its peak about its RGBA size plus libjxl's own work, against 817c4fd's 1801 MB.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What was wrong
Two things, both from how blik called libjxl. It used jpegxl-rs's one-call decode
(`decode_with`), which runs libjxl to the end and only then says how big the picture is: blik's
ceiling (D-202) could not stop a JPEG XL before it was decoded, so a 216 MP JPEG XL was killed
even under a 512 MB memory cap instead of refused. And that one call ends by copying the pixels
once more into a new vector (`data.to_vec()` in jpegxl-rs), so for a moment two pictures exist.

## What changed
blik now drives the decoder step by step (jpegxl-rs's "session"). libjxl reports events in
order: first the basic info (the size), later "give me a buffer", then "the picture is done".
At the size, blik checks its ceiling and stops if the picture is too big; no pixel memory has
been asked for yet. At "give me a buffer", jpegxl-rs allocates the one buffer libjxl writes
into, and at "done" blik takes that buffer as it is. The session needs to be told "8 bits per
sample"; the name of that setting lives in jpegxl-sys, which jpegxl-rs uses but does not pass
on, so blik-core names jpegxl-sys directly (D-206). It was already compiled into blik at the
same version; nothing new is downloaded or built.

## Measured
`just memcap-test ref=<817c4fd's build> jxl` (B-32), the 216 MP JPEG XL under each cap:
- 512 MB: refused by blik's ceiling, peak 85 MB (817c4fd: killed at 548);
- 1024 MB: killed in both (the ceiling is 1024, the picture needs 824 MiB of RGBA plus
  libjxl's work);
- 1536 MB: shown, 1484 MB (817c4fd: killed);
- 2048 MB: shown, 1483 MB (817c4fd: 1800).
The peak above the RGBA size (about 620 MB) is libjxl's own work while it decodes; blik cannot
see into it. The times in that run were taken right after the recipe's own build (load1 5), so
they are not results.

## Assumptions and risks
- **Assumed:** the last frame is what blik wants, as before (`decode_with` kept overwriting its
  image with each frame). The old comment said "the first frame"; it was wrong, the code kept
  the last. Animated JPEG XL is not shown as an animation either way.
- **Assumed:** jpegxl-sys stays pinned to the version jpegxl-rs pins. **Would break if:**
  jpegxl-rs is bumped without jpegxl-sys; cargo then builds two jpegxl-sys and the types do not
  match (a compile error, not a silent fault).
- **Risk:** the 1024 MB cap still kills it: the ceiling counts RGBA only, and libjxl's own
  work (about 620 MB here) comes on top. A machine whose ceiling is a quarter of its RAM
  (D-203) has room for it.

## How to verify
- `cargo test -p blik-core --features jxl jxl` (5 tests, the new refusal among them).
- `just memcap-test ref=PATH jxl` against a build of 817c4fd.
