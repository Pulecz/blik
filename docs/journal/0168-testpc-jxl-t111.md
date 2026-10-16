# 0168 - JPEG XL on testpc; T-111 closed

- **Date:** 2026-10-16
- **Commits:** this commit
- **Tier:** 2 (results)
- **Decisions:** none new (D-168 libjxl, bench_kit's C-11)
- **Done when:** the kit's results filed; T-111 settled

> Plain English for an owner who does not read Rust fluently.

## What + why
bench_kit's report of 2026-10-16 (after exarch installed ImageMagick on testpc):
- **JPEG XL on testpc:** a 12 MP JPEG XL decodes in 59 ms and opens in 249 ms on testpc's own
  screen (blik 0.6.42); unlike z20, the warm runs are as fast as the first one. testpc's screen
  probe is coarse (one capture takes 37-60 ms), so the open time carries about one capture of
  error; the decode time is blik's own clock.
- **T-111 closed.** T-111 said blik's first-paint stamp came 20 ms after z20's screen showed the
  frame. That number came from the kit's part A run, which (the kit found in its proof frame)
  showed blik's first-run question too, the same seed gap fixed in 53e180f. Every z20 run
  without the dialog puts the screen 51-73 ms after the stamp, as expected. Nothing to fix.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** part A's other numbers on desktop's headless rig are clean (fits 1.0 there).
  **Would break if:** the dialog showed there too (UNVERIFIED, the kit says so).

## How to verify
`bench/results/2026-10-16-testpc-public-formats.csv` (blik_decode_ms, open_t_image rows).
