# 0166 - z20: C-11 part B passes with the seed fix; JPEG XL on the slow box

- **Date:** 2026-10-16
- **Commits:** this commit
- **Tier:** 2 (results)
- **Decisions:** D-176 (the knob), D-175 (the fit bar); bench_kit's C-11
- **Done when:** the kit's results read and filed; T-111 updated

> Plain English for an owner who does not read Rust fluently.

## What + why
bench_kit reran its C-11 check on z20 after blik's seed fix (53e180f) and ran JPEG XL there
(its handoff of 2026-10-16 17:40; your go about 17:08, "all three").
- **C-11 part B PASS on z20.** blik's own first-paint stamp and the kit's screen probe agree:
  holding the frame back by 0, 50, 100 and 200 ms moved both the probe's difference and the
  open time by that much, within one capture. Every fit scored 1.000: the first-run dialog
  is gone. Your "decide after the rerun" is answered by the rerun: both measures pass, the
  question is closed.
- **JPEG XL on z20:** a 12 MP JPEG XL opens in 670 ms warm and decodes in 443 ms. The same
  file decodes in 26 ms on the desktop: z20 is a 2-core Core m5. The odd part: the first run
  decoded in 298 ms and all ten warm runs were slower (cause UNVERIFIED; the kit's guesses are
  the CPU's clock after a burst, or libjxl's threads on 2 cores and 4 threads).
- **T-111's premise is in doubt.** T-111 says blik's stamp comes about 20 ms after z20's screen
  shows the frame (bench_kit S15 part A). Every other z20 run says the opposite: the screen
  comes 51-73 ms after the stamp. T-111 now first asks what part A ran differently.
- testpc's JPEG XL run waits for ImageMagick there (exarch's to install).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** z20's numbers compare only with z20's (bench_kit D-047). **Would break if:**
  someone pools them with DP-1's.
- **Assumed:** the warm-slower decode is the box, not blik. **Would break if:** a cache or
  thread setting in blik's libjxl path differs between the first and later opens; worth a
  headless look on a 4-thread pin (not filed as a task yet).

## How to verify
`bench/results/2026-10-16-toshiba-public-formats.csv` (blik_decode_ms, open_t_image rows);
the kit's files under `~/tmp/bench-s15-2026-10-16/z20-b2/`.
