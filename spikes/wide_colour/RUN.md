# S36 - wide_colour: RUN

## The risk this answers
T-460 (D-436): a photo in Display P3 or Adobe RGB is brought to sRGB today, so a wide screen never shows its real
colours. sway 1.12 (wlroots 0.20, Vulkan renderer) takes a window whose colours are BT.2020 through
`wp_color_manager_v1`. eframe does not speak it. Before app code:
- Can blik speak it itself on eframe's own window and connection, and is the tag in step with the picture (both
  belong to the same frame)?
- eframe's glow window has 8 bits per channel. BT.2020 spreads them wider. What is lost?
- Does blik have to know whether the screen is wide or in HDR, or can it always tag?

## What it runs
`python -I spikes/wide_colour/run.py` (agent; a headless sway of its own with `WLR_RENDERER=vulkan`, no display
of the owner's; synthetic pictures only), into `bench/scratch/wide_colour/`:
1. `blik-wide-spike`, an eframe 0.38.1 window with glow: 12 of blik's own colours at the top, below them a photo
   whose pixels are Display P3: flat patches, a sky gradient, a dark gradient. It reads its mode from stdin:
   - `srgb`: as blik does today, the photo converted to sRGB, no tag;
   - `wide`: the window tagged BT.2020 + gamma 2.2, the photo and blik's own colours converted to it;
   - `auto`: `wide` when the compositor's preferred description for the window is wider than sRGB, else `srgb`.
2. The screen is read with grim, on a plain output and on one with a Display P3 screen profile.
3. The switch test runs the output at 10 frames a second and grabs as fast as it can, so no frame is missed.
4. `hdr on` is asked of the headless output, to know whether it can be tested here at all.

## PASS criterion (written before the run)
On the output with the P3 profile, `wide`:
1. pure P3 red reaches the screen within 2 levels (of 255) of the calculated value, and blik's own colours are within 1
   of what `srgb` shows;
2. 20 switches between an sRGB and a P3 photo show no frame in wrong colours: every grab is one of the two right
   pictures;
3. the steps of the sky gradient are at most twice as big as today's.

On the plain output:

4. what blik ships (`auto`, or `wide` always) shows the photo within 1 level of today's. `wide` always passes this:
   no detection is built. Only `auto` passes: detection is built.

On both:

5. an sRGB photo costs nothing more: no tag, no conversion, the same pixels as today.

FAIL: T-460's row names the cause and nothing is built.

Results: RESULTS.md.

## Building it (added after the first run, with the preload)
In spikes/wide_colour, the preload and a private copy of sway (the installed one carries a file capability and ignores
a preload), then the program:

```
cc -shared -fPIC -Wall -Wextra -o target/wide_output.so wide_output.c $(pkg-config --cflags wlroots-0.20 wayland-server) -ldl
cp /usr/bin/sway target/sway
cargo build --release
```
