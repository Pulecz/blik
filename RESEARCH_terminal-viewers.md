# RESEARCH: terminal-viewers (chafa, timg, viu, kitty icat + graphics protocol, ueberzugpp, libsixel/sixel, yazi + ranger previews, ratatui-image)

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-29. Changelog: 2026-08-29 written; 2026-08-29 unfrozen (rule change).
Source: upstream READMEs / man pages / GitHub API / crates.io / Arch package metadata / local man pages and config files, all accessed 2026-08-29. No source cloned, nothing run beyond pacman queries, curl of public JSON, and local file reads.
License: per tool below. Lang: per tool below.
Wayland: every tool here draws INTO a terminal, so "Wayland-native" is the terminal's property (foot is a native Wayland client [pacman -Si foot: depends wayland]); only ueberzugpp opens windows of its own.
Identity: the terminal-graphics landscape that blik's D-6 / S4 question sits in - three pixel protocols (sixel, kitty, iTerm2 inline images) plus character-cell fallbacks, the CLIs that emit them, the file managers that preview with them, and the ratatui crate DESIGN sec 4 names.

## 0. Protocols (what a TUI can emit)
- Sixel: DEC bitmap escape carrying its own palette; per-terminal: foot processes sixel by default (`sixel=yes` in foot.ini) and has 16 default palette slots [foot.ini(5) local man page: lines 2668-2671, 1388-1393]; xterm (vt340 mode), mlterm, iTerm2 [github.com/libsixel/libsixel README, accessed 2026-08-29]; Windows Terminal >= 1.22, st with the sixel patch, Black Box [yazi-rs.github.io/docs/image-preview, accessed 2026-08-29]. kitty: UNVERIFIED whether it decodes sixel (its own protocol page does not say).
- Kitty graphics protocol: RGB / RGBA / PNG payloads (`f=24/32/100`), base64, chunks <= 4096 bytes, transmission direct / file / temp file / shared memory, placements with z-index (negative = under text), animation frames, Unicode placeholder U+10EEEE so text-only apps can carry images, ids for query / response; colors must be sRGB [sw.kovidgoyal.net/kitty/graphics-protocol/, accessed 2026-08-29]. Other implementations listed there: Ghostty, Konsole, st (patch), Warp, wayst, WezTerm, iTerm2, xterm.js; clients listed include chafa, viu, timg, ranger, yazi, broot [same page]. foot has NO kitty graphics option - its man pages mention kitty only for the keyboard protocol [foot.1 local: lines 759-807; foot.ini(5): only `sixel`].
- iTerm2 inline images (IIP): used by iTerm2, WezTerm, Warp, Tabby, VSCode, Rio, Bobcat [yazi image-preview table]. Escape details not fetched - UNVERIFIED beyond that table.
- Character cells: lower-half blocks (2 px per cell vertically), quarter blocks, glyph "symbols" matching; truecolor only if $COLORTERM says truecolor / 24bit, else 256 colors [github.com/atanunq/viu README; github.com/hzeller/timg README; hpjansson.org/chafa/man/, all accessed 2026-08-29].
- Multiplexers: tmux / screen need passthrough (chafa `--passthrough auto|none|screen|tmux`, added 1.14.0) [chafa man; raw.githubusercontent.com/hpjansson/chafa/master/NEWS, accessed 2026-08-29]; Zellij: only kitty-old and sixel, sixel with "serious performance issues" [yazi image-preview].
- Overlay windows on Wayland need a layer-shell compositor: ueberzugpp names sway, hyprland, niri, wayfire [github.com/jstkdng/ueberzugpp README, accessed 2026-08-29]; yazi repeats "only supports Hyprland, Sway, Niri, and Wayfire" [yazi image-preview].

## 1. chafa
- LGPL-3.0-or-later for library and CLI [hpjansson/chafa README; pacman -Si chafa 1.18.2-2]; C, with Python and JavaScript bindings [README]; 1.18.2 released 2026-04-29, repo pushed 2026-08-28 [api.github.com/repos/hpjansson/chafa, accessed 2026-08-29]; Arch extra [pacman -Si].
- Emits: `--format iterm | kitty | sixels | symbols`; default is iterm, kitty or sixels "if the connected terminal supports one of these, falling back to symbols"; `--probe auto|on|off` queries the terminal and waits for the answer [chafa man].
- Decoders: bundled libnsgif (GIF) and lodepng (PNG); optional JPEG, SVG, TIFF, WebP, AVIF, HEIF, JPEG XL, QOI, XWD [README; NEWS]; the Arch build links libavif, libheif, libjxl, librsvg, libwebp [pacman -Si chafa]. No RAW.
- Sizing: `--size cols x rows`, `--scale N|max`, `--fit-width`, `--stretch`, `--exact-size`, `--align`, `--center`, `--view-size`, `--font-ratio`, `--margin-bottom/right`, `--relative` cursor positioning, `--clear` [chafa man].
- Animation: `--animate`, `--duration`, `--speed` (multiplier or fps) [man]; GIF CPU cut 75 % and peak memory 95-99 % in 1.2.0 [NEWS].
- Contact sheet: `--grid cols x rows` per screenful, `--label` filenames, `--files path|-` list from stdin; 1.18.0 decodes files in parallel "greatly speeds up grid mode"; `--threads`; `--work 1-9` quality-vs-CPU dial; `--optimize 0-9` output compression [man; NEWS].
- Latency: no numbers published in README / man / NEWS beyond the SIMD and parallel-decode notes [NEWS].
- blik: MISSING. PROPOSED: for a print / contact-sheet mode REUSE chafa (shell out, or link libchafa) rather than reimplement symbol rendering; it is the library-grade one of the bunch.

## 2. timg
- GPL-2.0 [timg README; GitHub API spdx GPL-2.0]; C++; v1.6.3 released 2025-09-27, repo pushed 2026-08-05 [api.github.com/repos/hzeller/timg, accessed 2026-08-29]; NOT in the Arch official repos, AUR timg 1.6.3-2 last modified 2025-10-06 [pacman -Ss ^timg$ empty; aur rpc v5, accessed 2026-08-29].
- Emits: `-p half | quarter | kitty | iterm2 | sixel`, "Auto-detect graphics, otherwise 'quarter'" [README].
- Decoders: GraphicsMagick (default, broad), libjpeg-turbo fast path, libav/FFmpeg for video, librsvg, poppler+cairo for PDF, libopenslide, QOI, stb_image fallback [README]. Plays video and webcams (/dev/video0) [README].
- Sizing: `--fit-width`, `-U/--upscale` with an integer-step limiter, `--auto-crop`; grid `--grid=cols[xrows]` with `--title` format strings [README]. Animation: `--loops`, `--frames`, `-t seconds` [README].
- Latency: none published [README].
- blik: MISSING. PROPOSED: REJECT as a dependency (GraphicsMagick + ffmpeg, AUR-only); its `--grid --title` is the contact-sheet UX reference.

## 3. viu (+ viuer)
- MIT [viu README; GitHub API]; Rust; v1.6.1 released 2025-12-15, repo last pushed the same day (quiet since) [api.github.com/repos/atanunq/viu, accessed 2026-08-29]; Arch extra viu 1.6.1-2 [pacman -Si].
- viu is "basically the front-end of viuer" [README]; viu depends on viuer 0.11 and image 0.25 [raw.githubusercontent.com/atanunq/viu/master/Cargo.toml:17,19, accessed 2026-08-29]; viuer 0.11.0 decodes with the image crate, sixel is feature-gated behind icy_sixel or sixel-rs [raw.githubusercontent.com/atanunq/viuer/master/Cargo.toml:3,23,26-37].
- Emits: kitty, iTerm, sixel (experimental, feature flag), fallback lower-half blocks with truecolor / 256 by $COLORTERM [viu README; github.com/atanunq/viuer README, accessed 2026-08-29]. Terminal detection method: UNVERIFIED (neither README says).
- Sizing: fits the terminal size keeping aspect; `-w` / `-h` override [viu README]. Animation: a single GIF loops until interrupted [viu README]. Latency: none published.
- blik: MISSING. PROPOSED: ADD viuer as the candidate crate for a `--print` verb - same image crate blik already uses, MIT, three protocols + fallback; the maintenance pause is the risk (8 months without a push).

## 4. kitty icat + the graphics protocol
- kitty GPL-3.0-only, 0.48.2 released 2026-07-30 [pacman -Si kitty; api.github.com/repos/kovidgoyal/kitty/releases/latest, accessed 2026-08-29]; Arch extra, depends on python3 + lcms2 among others [pacman -Si]. UNVERIFIED whether icat is now a Go kitten.
- icat: PNG / JPG / GIF / BMP / TIFF / WEBP natively, everything else through ImageMagick; `--place WxH@LxT`, `--scale-up`, `--fit both|height|width|none`, `--align`, `--background` (composite transparency), `--loop`, `--transfer-mode file|memory|stream` (auto), `--detect-support`, `--print-window-size`, `--stdin` [sw.kovidgoyal.net/kitty/kittens/icat/, accessed 2026-08-29]. File / memory transfer do not work over remote sessions; tmux / screen depend on multiplexer support [same].
- blik: MISSING. PROPOSED: any blik terminal output must speak BOTH sixel (foot) and kitty (kitty / ghostty / wezterm) - two encoders, which is exactly what viuer / ratatui-image abstract.

## 5. ueberzugpp
- GPL-3.0-or-later [pacman -Si ueberzugpp 2.9.10-1]; C++; v2.9.10 released 2026-05-18, repo pushed the same day [api.github.com/repos/jstkdng/ueberzugpp, accessed 2026-08-29]; Arch extra, depends on opencv, libvips, chafa, libsixel, wayland, xcb [pacman -Si].
- Draws images as X11 / Wayland CHILD WINDOWS over the terminal (compositors: sway, hyprland, niri, wayfire), or falls back to sixel / kitty / iterm2 / chafa output; driven by JSON commands over stdin or a unix socket; integrations for yazi, lf, fzf; the original Python ueberzug is "now defunct" [ueberzugpp README]. ranger's wiki: use ueberzugpp as a drop-in for the discontinued ueberzug [github.com/ranger/ranger/wiki/Image-Previews, accessed 2026-08-29].
- blik: MISSING. PROPOSED: REJECT as a dependency; it is the file manager's problem, not the viewer's.

## 6. libsixel / sixel encoders
- MIT; C; "a C encoder/decoder implementation for DEC SIXEL graphics ... and two converter programs, img2sixel and sixel2png"; loaders libpng / libjpeg / gdk-pixbuf / gd; img2sixel decodes GIF animations; color quantization built in [github.com/libsixel/libsixel README, accessed 2026-08-29].
- Maintenance split: Arch libsixel 1.10.5-1 (built 2025-03-12) points at github.com/libsixel/libsixel [pacman -Si libsixel] - and THAT repo "was archived by the owner on Feb 12, 2025. It is now read-only" [github.com/libsixel/libsixel page; API archived:true, accessed 2026-08-29]; the original saitoha/libsixel is active again (pushed 2026-08-19, release v1.8.7-r2 on 2026-05-03) [api.github.com/repos/saitoha/libsixel, accessed 2026-08-29]. Two version lines (1.10.x fork vs 1.8.7-r2 original); UNVERIFIED which one distros will follow.
- Rust encoders: icy_sixel or sixel-rs behind viuer's feature [viuer Cargo.toml:26-37]; ratatui-image encodes sixel itself [crates.io description].
- blik: MISSING. PROPOSED: if a TUI is built, encode sixel in Rust (icy_sixel / ratatui-image); do NOT link libsixel (C dep with a forked upstream).

## 7. File-manager previews
- yazi 26.8.15 (MIT, Rust; released 2026-08-15; Arch extra) [pacman -Si yazi; api.github.com/repos/sxyazi/yazi/releases/latest, accessed 2026-08-29]. Built-in previewer: decodes with the image crate [raw.githubusercontent.com/sxyazi/yazi/main/yazi-adapter/Cargo.toml:30, accessed 2026-08-29]; downscales to `[preview] max_width / max_height` with `image_filter` nearest / triangle / catmull-rom / lanczos3, `image_quality` 50-90, `image_delay` ms before sending (debounce for fast scrolling), a persistent `cache_dir` cleared by `ya cache clear` [yazi-rs.github.io/docs/configuration/yazi, accessed 2026-08-29]. Protocol picked "based on the priority from top to bottom ... relying on the $TERM, $TERM_PROGRAM, and $XDG_SESSION_TYPE variables": kitty unicode placeholders (kitty >= 0.28, Ghostty), kitty old (Konsole), IIP (iTerm2, WezTerm, Warp, Tabby, VSCode, Rio, Bobcat), sixel (foot, Windows Terminal, st+patch, Black Box), then ueberzugpp windows, then chafa block art [yazi image-preview]. Plugins: a previewer is a Lua table with `peek(job)` / `seek(job)`; rules `[plugin] prepend_previewers = [{ mime = "image/*", run = "..." }]` and the same for preloaders; `ya.image_show(url, rect)` draws a file downscaled into a rect, `ya.image_precache(src, dst)` writes the cached thumb [yazi-rs.github.io/docs/plugins/overview and /plugins/utils, accessed 2026-08-29]. Openers: `[opener]` entries with `run`, `orphan`, `block`, `desc`; `[open]` rules by `mime` / `url` glob -> `use` [yazi configuration docs].
- ranger 1.9.4 (GPL-3.0-only, Python) [pacman -Si ranger]: `preview_images false` and `preview_images_method w3m` by default [/usr/lib/python3.14/site-packages/ranger/config/rc.conf:74,117]; methods w3mimgdisplay, ueberzug (ueberzugpp), urxvt, urxvt_full, iterm2, kitty, mpv [ranger wiki Image-Previews]. scope.sh's image/* branch: if EXIF orientation != 1, ImageMagick `convert -auto-orient` into $IMAGE_CACHE_PATH and exit 6 ("display that cached image"), else exit 7 ("draw the file itself") [ranger/data/scope.sh:142-152 local]. rifle.conf opens image mimes with the first installed of imv, pqiv, sxiv, feh, mirage, ristretto, eog, eom, nomacs, geeqie, gpicview, gwenview [ranger/config/rifle.conf:183-194 local] - blik is not on that list.
- blik: MISSING as a previewer (both managers already solve it); HAVE-by-config as an opener once a rifle.conf line / yazi `[open]` rule names blik. PROPOSED: ADD the two config snippets to blik's docs (zero code).

## 8. ratatui-image (the S4 candidate)
- MIT [github.com/benjajaja/ratatui-image README, accessed 2026-08-29]; 11.0.6 on crates.io, updated 2026-06-25, "An image widget for ratatui, supporting sixels, kitty, iterm2, and unicode-halfblocks" [crates.io/api/v1/crates/ratatui-image, accessed 2026-08-29].
- Picks a protocol by "Guess by env vars. If that fails, query the terminal with some control sequences. Fallback to 'halfblocks'"; `Image` widget = fixed rows / cols, scaled once; `StatefulImage` re-fits at render time; decodes with the image crate [README]. Known: "Termwiz backend does not work at all"; "Sixel image rendered on the last line of terminal causes a scroll" [README]. No GitHub releases (API 404); crates.io is the release channel.
- blik: the crate DESIGN sec 4 names; alive. Nothing to add yet - S4 is the test.

## What a blik TUI could be (three options, evidence)
(a) A full TUI viewer (ratatui + ratatui-image emitting kitty / sixel).
- Who does it already: yazi's previewer (full protocol matrix, cache, debounce, in Rust) [sec 7]; chafa / timg for one-shot display with grids and animation [sec 1-2]. Nobody ships a keyboard CULLING TUI - viu / timg / chafa print and exit.
- Cost: two encoders (sixel for foot, kitty for kitty / ghostty / wezterm) [sec 0]; sixel re-quantizes a palette per frame and chafa exposes a `--work` dial because it is CPU-heavy [chafa man] - riffling at 10-20 images/s over sixel is UNVERIFIED-feasible and is what S4 must measure; interaction at cell granularity (zoom region, crop handles) is S4's own open question [DESIGN.md:215-216]; only kitty Unicode placeholders survive scrolling and multiplexers [kitty protocol page; yazi image-preview].
- Verdict: REDUNDANT with yazi + a GUI opener for browsing and with chafa / timg for display. The only non-redundant piece is the cull loop (1-9 move, trash, undo) over a thumbnail strip - a small shell over blik-core + ratatui-image. PROPOSED: DEFER; keep S4 as the gate but re-scope it to "cull strip in foot (sixel) and kitty (kitty), riffle rate + CPU", not "viewer".
(b) `blik --print` / pipe mode: emit the current image, or a contact sheet of a folder / the marked set, to the terminal.
- Evidence it is thin: chafa `--grid --label --files -` [sec 1], timg `--grid --title` [sec 2], viuer's single-struct API on an image::DynamicImage [sec 3], icat `--place` [sec 4]. blik-core already produces scaled thumbs (Thumbnailer, DESIGN sec 5 Grid); handing RGBA to viuer (MIT) gives kitty / iTerm / sixel / halfblocks with no event loop. New code = one CLI verb + a grid layout.
- Value: single images overlap chafa exactly; the contact sheet of the MARKED set (or of a cull bin) is the piece only blik can make, and it is the graphics extension of DESIGN sec 5 "Unix glue: output-selection to stdout".
- Verdict: PROPOSED: ADD as a MAYBE after v1.0, not spike-gated - viuer is proven; the cost is one dependency and one verb.
(c) A previewer / opener hook for yazi / ranger ("blik is the viewer that opens from the file manager").
- Opener side is free: a rifle.conf line and a yazi `[open]` rule [sec 7] - no blik code.
- Previewer side: yazi decodes JPEG / PNG / etc. itself [sec 7], so a blik previewer only adds value for what the image crate cannot decode (HEIF / AVIF via libheif, SVG via resvg, RAW later). Mechanism: a `blik --thumb-to-file SRC DST --size WxH` verb, a Lua previewer that calls it then `ya.image_show(DST, rect)` (mirrors `ya.image_precache`) [yazi plugins docs]; for ranger the same verb writes $IMAGE_CACHE_PATH and scope.sh exits 6 [scope.sh:131-133,142-152 local].
- Verdict: PROPOSED: ADD the opener docs now (zero code); the previewer needs the same file-output primitive as (b) - one verb serves both.

Verdict vs D-6 / S4 [DESIGN.md:74-75,108,215-216]: the DISPLAY half of S4 is already answered by the field - sixel works in foot, kitty works in kitty / ghostty / wezterm, ratatui-image and viuer wrap both from the image crate blik uses. The INTERACTION half (zoom region, crop selection, riffle rate at cell resolution) is what nobody ships and what S4 must measure. Recommend re-scoping S4 to the cull-strip question and splitting (b) + (c) off as a non-spike CLI verb.

## Top 3 to steal (mechanism, not code)
1. yazi's preview pipeline: decode -> downscale to max_width / max_height -> cache file -> `image_delay` debounce before sending [yazi configuration docs] - blik's Thumbnailer already does the first three.
2. Probe the terminal, do not trust $TERM: chafa `--probe`, kitty `--detect-support`, ratatui-image's env-then-query-then-fallback chain [chafa man; icat docs; ratatui-image README].
3. kitty Unicode placeholders (U+10EEEE) as the only way an image survives inside a cell-grid TUI that scrolls [kitty protocol page] - ratatui-image implements them.

## Reject / overkill for blik
- Linking libsixel (C, upstream fork split); GraphicsMagick / ffmpeg (timg); ueberzugpp overlay windows; a full TUI viewer competing with yazi's preview plus a GUI opener; halfblock / symbol rendering of blik's own (chafa owns it).
