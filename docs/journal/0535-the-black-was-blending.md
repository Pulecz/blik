# 0535 - The black videos: shown, and the workarounds are out

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-441 (supersedes D-305 in part, D-315, D-316, D-391; amends D-317)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
0531 found that libmpv drew with egui\x27s blending on and called that the *likely* cause of every black video since November.
Now it is shown for both routes that went black every time.

**The tile** (a texture resized before the first frame, T-258). A build with no workaround left, on today\x27s system:

| Blending | Starts black |
|---|---|
| on | 8 of 8 |
| off | 0 of 20 |

**The collage page** (T-285, T-290) stayed lit at first, even in 0.6.97, which failed in 10 of 10 runs in November. A test
that cannot fail proves nothing. Mesa had moved from 26.2.7 to 26.3.3 since. So blik alone ran on the old Mesa, unpacked
from Arch\x27s archive into the scratch folder, and the black was back, cell 2 at 0.015, November\x27s very number:

| 0.6.97 on Mesa 26.2.7 | Cell 2 lit |
|---|---|
| as it was | 0.015, two of two |
| with blending off, nothing else changed | 1.0 |

The new code, with no workaround, stayed lit there in 20 of 20 starts. So it was one fault all along, and it was blik\x27s.

**What goes:** the watch that switched a black video to software decoding, and the new texture per size before the first
frame. **What stays:** the photo under the collage is still not uploaded while it is covered. That costs 3 ms of a page
turn, and nobody sees it; only its reason in the code changed.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Running one program on another driver:** Mesa is a set of libraries. Four environment variables point one program at
  another copy of them; the rest of the system never notices.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no second cause of a black video. **Would break if:** one comes back; nothing switches it to software any
  more, so it stays black until the file is opened again. `--log-file` still writes how much of the picture is lit.
- **Assumed:** T-279 (the collage\x27s Enter) is the same fault: the same Mesa, card and decoder, and lit in the suites since.
  Its own route was not replayed on the old Mesa. Its check is a plain FAIL again, so a return is seen.
- T-282 and T-284 stay parked: T-282\x27s tile was dark for one sample and lit in the next, which this fault does not do.

## How to verify
`PARTS=blackheal,onetile python -I scripts/video-test.py` on the release build. The unit test
`libmpv_draws_only_in_the_standard_state` fails when a new call into libmpv\x27s drawing forgets the switch.
