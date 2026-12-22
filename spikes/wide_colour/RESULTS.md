# S36 - wide_colour: RESULTS

**Verdict: PASS** on an HDR screen and on a wide one without a profile file; nothing to gain, and a small loss, on a plain
one, so blik asks what the screen is (`auto`).

2026-12-22, desktop, sway 1.12-4, wlroots 0.20.3, Vulkan (radv), eframe 0.38.1 with glow, headless, 10-bit render depth.

## One change to RUN.md after the first run, and why
The output with a Display P3 profile file cannot show wide colours at all: P3 red reads 233,54,40 with the tag and
without. sway brings every window to sRGB before it applies a profile file. So the trial's wide outputs became
two others: HDR (`hdr on`: BT.2020, PQ) and the screen's own primaries (`color_profile --device-primaries gamma22`).
A headless output refuses both ("BT2020 primaries not supported by output"), so `wide_output.c` is preloaded into the
trial's own sway and says the output can; the renderer's path is sway's own. sway carries a file capability and
ignores a preload, so the trial runs a copy of the binary, which has none. The criteria's numbers are unchanged.

## Measured against the criteria
| # | Criterion | HDR | wide, no HDR | plain |
|---|---|---|---|---|
| 1 | 8 P3 colours against the calculated value, `wide` (limit 2) | 1.0 at most | 1.7 for red; 6.0 for pure blue | 6.0 for pure blue |
| 1 | the same, today (`srgb`) | 29 | 116 | 0.4 |
| 1 | blik's 12 own colours, `wide` against today (limit 1) | 1 | 1 | 1 |
| 2 | wrong frames in 20 switches | 0 of 308 grabs | - | - |
| 3 | sky gradient, biggest step, today / `wide` (limit twice) | 1 / 1 | 2 / 2 | 3 / 6 |
| 4 | photo in `auto` against today (limit 1) | (wide) | 0 | 0 |
| 4 | photo in `wide` against today | - | - | 6 at most, 9 % of the pixels over 1 |
| 5 | sRGB photo, the same pixels in every mode | yes | yes | yes |

On the first run's profile output: 1107 grabs over 20 switches, 0 wrong.

## Decision
- blik speaks the protocol itself, on eframe's own window and connection. The tag is double-buffered and goes with the
  frame that carries the converted picture.
- **Detection is needed**, and only against loss: 8 bits spread over BT.2020 are coarser. On a plain screen a photo would
  move by up to 6 levels and a sky would get steps twice as big, for nothing. In HDR the steps are the same as today.
- The compositor tells only HDR. With `--device-primaries` it still says sRGB, so `auto` stays off there and the setting
  needs an `on` for such a screen.
- The photo's conversion: to sRGB's encoding past 0..1, decoded with gamma 2.2 (what sway does with an untagged window),
  then to BT.2020 with gamma 2.2. A plain BT.2020 profile with sRGB's curve would move dark saturated colours by up to 6.
- Own colours: of the 64 triples next to the exact one, the one that comes back closest; plain rounding misses blik's
  accent by 1.4.

## Gotchas
- The compositor's answer before the window is on an output is always sRGB; the right one comes with
  `preferred_changed2`. Asking takes 70 us.
- HDR switched while the window is idle: winit reads the event and draws no frame, so blik follows at its next frame. The
  colours are right all the same, the compositor converts for the mode it is in.
- The protocol of this sway has no sRGB transfer function, no Display P3 by name, no ICC.

## Follow-ups folded elsewhere
DESIGN 30 and D-436; T-460; T-527 (compare, grid, Vulkan renderer).

