# 0196 - Big EXIF-turned JPEGs decode in strips (T-154)

- **Date:** 2026-10-29
- **Commits:** (this)
- **Tier:** 2 (S26 measured the way; its 1.3x time bar waived by the owner above 100 MP)
- **Decisions:** D-209 (strips from 100 MP, turbojpeg-sys named directly)
- **Done when:** a baseline JPEG of at least 100 MP at orientation 5-8 decodes in 4 strips of
  whole MCU rows through blik's direct turbojpeg-sys (pinned =1.2.0, already in the tree);
  everything else keeps today's decode and turn (under 100 MP, progressive, any strip error);
  tests: the strip path forced on small odd sizes (4:4:4 and 4:2:0, orientations 5-8) is
  byte-equal to today's path, a progressive JPEG takes today's path; memcap: the 216 MP JPEG at
  orientations 6, 5, 7 and 8 peaks at <= 1.31x RGBA (today's 2.06x), shown under 1.5 GiB where
  the reference is killed; a camera photo at orientation 6 runs today's path (the plan of
  2026-10-29, approved).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A phone stores a portrait photo lying on its side and writes "turn me a quarter" into the
EXIF (orientation 6 or 8). blik decoded the whole photo, then built a turned copy: two
pictures in memory at once, 1748 MiB for a 216 MP photo, killed under a 1.5 GiB cap. Spike S26
measured four ways out; none was both lean and fast (journal 0192). The owner took the
middle one for big pictures only: from 100 MP, libjpeg-turbo decodes a quarter of the photo
at a time and each quarter is turned straight into its place in the final picture, so memory
holds the picture plus one quarter. Below 100 MP the old way stays, because it is faster and
its second picture is small.

## Concepts explained
- **A cropped decode.** libjpeg-turbo can decode only some rows of a JPEG
  (`tj3SetCroppingRegion`). It still reads the file from the start and skips the rows above,
  so four strips cost more time than one whole decode: about 1.6x here, the price of the
  memory. A progressive JPEG stores the picture in several passes over the whole frame, so
  each strip would re-read every pass; those keep the whole decode.
- **Why turbojpeg-sys by name.** The `turbojpeg` crate blik uses wraps the common calls but
  not the cropping one. Its own low-level crate (`turbojpeg-sys`, the raw C functions) is
  already compiled into blik; naming it in blik-core's Cargo.toml adds no code to the tree, only
  the right to call it (as jpegxl-sys in D-206). The calls sit in one small type, `Decoder`,
  whose `Drop` frees the C handle exactly once.
- **Turning while copying.** A row of the stored photo becomes a column of the turned one.
  Writing one pixel per output row jumps through memory, so 32 stored rows go out together and
  each output row gets 128 bytes in a row (`turn_rows`).

## Key files walked
- `crates/blik-core/src/jpeg_turn.rs` - `decode` (the gate and the strips), `turn_rows` (the
  same pixels as `exif::apply_orientation` for 5-8), `Decoder` (the three C calls).
- `crates/blik-core/src/decode.rs` - `decode_dispatch`: the strips first for an EXIF quarter
  turn; on `None` the whole decode and turn as before.
- `scripts/memcap-test.py` - `--make --formats a,b` makes only those pictures.

## Results
- Tests: the strip path forced on 77 x 65, 333 x 301 and 129 x 517 (1, 3 and 4 strips), 4:4:4
  and 4:2:0, orientations 5-8: byte-equal to the whole decode turned. Under the size,
  progressive, orientations 1-4, a half file and non-JPEG bytes all give `None` (the old path).
  `just test` 463 passed, `just test-minimal` 407, clippy (both sets, `-D warnings`) and
  `just fmt-check` clean.
- B-35 (memcap, this build vs aff241a, desktop headless; peaks in MiB):
  - 216 MP at orientations 5, 6, 7 and 8: 1748-1749 -> 1132-1133, shown under 1.5 GiB where
    aff241a is killed; 512 refused by blik's ceiling and 1024 killed in both.
  - Time 1057-1071 ms against 653-709 (1.5-1.6x, S26 said 1.67x). The box's load1 was 9 -> 7
    during the run, the tail of the release build just before it: times indicative.
  - The 17.7 MP camera photo at orientation 6: 203 vs 201 MiB and 67 ms in both: the old path.
- **The peak bar is missed as written.** 1133 MiB is 1.37x the 824 MiB RGBA, against a bar of
  1.31x. The bar was S26's own number, measured in the spike's small process (1075 MiB); blik's
  process carries 56 MiB more of its own (S26's "today" 1692 against blik's 1748 on the same
  picture). The saving is the one S26 measured; the bar should have added blik's base. Not
  chased further: the next step down (8 strips, 1.18x in S26) costs 2.5x the time.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libjpeg-turbo's cropped decode gives the same pixels as the whole decode at the
  strip seams, chroma upsampling included (tests on 4:2:0 and 4:4:4, S26 on a 216 MP 4:4:4 and
  a camera 4:2:0 crop). **Would break if:** a subsampling not tested (4:4:0, 4:1:1, 4:4:1)
  upsamples across the seam differently; the picture would differ by a few levels on one row.
  **DESIGN bet:** D-209.
- **Assumed:** 100 MP is where the memory matters more than the time (the owner's ruling).
  **Would break if:** someone opens many 100 MP turned photos in a row and finds the 1.6x slow.
- **Risk:** a damaged big JPEG makes libjpeg-turbo warn on a strip; the strip path gives up
  and the whole decode runs, so a damaged photo pays both decodes' time once.

## How to verify
- `cargo test -p blik-core --lib -- jpeg_turn`
- `python -I scripts/memcap-test.py --make --formats jpg-turned`, then `python -I
  scripts/memcap-test.py --blik this=target/release/blik --blik ref=<an older blik> --formats
  jpg-turned`
