# 0549 - The first public release is 0.7, and what it needs

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-449; D-127 and D-380 amended

## What + why
The owner moved the first public release from 1.0 to 0.7.0 and called it an alpha. It was tied to 1.0, which was tied to
running out of ideas, so it had no date. Supported is Linux, by four kinds of packages; a Windows version comes along for
people to try.

Nothing but the Arch recipe exists of that, so TASKS has rows for each: Windows in eight parts (T-541 to T-548), Nix, deb and
rpm (T-549 to T-551).

Two handoffs are applied with it:
- **auditer:** about 196 million made-up inputs in three fuzz targets, no crash. Recorded in T-107; nothing to fix. Its large
  review waits for the rewritten copy.
- **the media library organizer:** three wishes, now T-552 (a menu on a tile), T-553 (an item shown turned or mirrored) and
  T-554 (brightness of the view). None declined; the exact forms stand in the rows.

## Decision ledger
- **Assumed:** Debian 13 users accept a blik without JPEG XL and lossless turns. The owner said so. Breaks if: one of blik's
  libraries needs more than that Debian has beyond these two; only versions were compared, nothing was built.
- **Assumed:** the event log's old ruling, "only for development versions", means the first public version, not 1.0.
- **Risk:** the Windows code is written after auditer's large review and needs a second, smaller one.
- **Rejected:** Linux alone, as I had read the owner's sentence at first; the owner corrected it.

## What this unlocks / next
- `../blik_public` (T-069), then T-541 and T-542.
