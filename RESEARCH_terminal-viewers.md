# RESEARCH: terminal-viewers

Tools: chafa, timg, viu, kitty icat + graphics protocol, ueberzugpp, libsixel/sixel, yazi +
ranger previews, ratatui-image.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-08-29. Changelog: 2026-08-29 written; 2026-08-29 unfrozen (rule change);
2026-08-29 verified pass (unverified claims resolved, blik status refreshed). Source:
upstream READMEs / man pages / GitHub API / crates.io / Arch package metadata / local man
pages and config files, all accessed 2026-08-29. No source cloned, nothing run beyond pacman
queries, curl of public JSON, local file reads, and `chafa --version` / `chafa --help` /
`man chafa` on the installed chafa 1.18.2-2 (read-only, they exit). License: per tool below.
Lang: per tool below. Wayland: every tool here draws INTO a terminal, so "Wayland-native" is
the terminal's property (foot is a native Wayland client [pacman -Si foot 1.27.0-2: depends
wayland]); only ueberzugpp opens windows of its own. Identity: the terminal-graphics
landscape that blik's D-006 / S4 question sits in - three pixel protocols (sixel, kitty,
iTerm2 inline images) plus character-cell fallbacks, the CLIs that emit them, the file
managers that preview with them, and the ratatui crate DESIGN sec 4 names. Man-page
citations: line numbers in rendered man pages depend on the terminal width, so this pass
cites option / section names instead (the earlier "foot.ini(5) lines 2668-2671, 1388-1393"
and "foot.1 lines 759-807" did not reproduce at 80 columns).

## 0. Protocols (what a TUI can emit)
- Sixel: DEC bitmap escape carrying its own palette; per-terminal: foot processes sixel by
  default (`sixel` option: "Boolean. When enabled, foot will process sixel images. Default:
  yes") and has 16 default palette slots (`sixel0 .. sixel15`) [foot.ini(5) local man page,
  foot 1.27.0-2]; xterm (vt340 mode), mlterm, iTerm2 [github.com/libsixel/libsixel README,
  accessed 2026-08-29]; Windows Terminal >= v1.22.10352.0, st with the sixel patch, Black
  Box [yazi-rs.github.io/docs/image-preview, accessed 2026-08-29]. kitty does NOT decode
  sixel: its protocol page never mentions sixel [sw.kovidgoyal.net/kitty/graphics-protocol/,
  accessed 2026-08-29], and the maintainer wrote "I have no interest personally in
  implementing an inferior graphics protocol in kitty" (2020-04-06, would accept a
  maintained patch on top of the existing graphics support) in RFC issue #2511, closed; the
  later request #4952 was closed 2022-04-11 without an implementation
  [api.github.com/repos/kovidgoyal/kitty/issues/2511/comments; /issues/4952, accessed
  2026-08-29].
- Kitty graphics protocol: RGB / RGBA / PNG payloads ("f=32 (which is the default) indicates
  32-bit RGBA data and f=24 indicates 24-bit RGB data and f=100 indicates PNG data"),
  base64, "chunks no larger than 4096 bytes", transmission d = direct / f = file / t =
  temporary file / s = shared memory, placements with z-index ("Negative z-index values mean
  that the images will be drawn under the text"), animation frames, "special Unicode
  character U+10EEEE as a placeholder" so text-only apps can carry images, ids for query /
  response; "The colors in the data must be in the sRGB color space"
  [sw.kovidgoyal.net/kitty/graphics-protocol/, re-read 2026-08-29]. Other implementations
  listed there: Ghostty, Konsole, st (with a patch), Warp, wayst, WezTerm, iTerm2, xterm.js;
  clients listed include awrit, broot, chafa, fzf, mpv, neofetch, nvim, pixcat, ranger,
  termpdf.py, timg, tpix, viu, Yazi [same page]. foot has NO kitty graphics option - its man
  pages mention Kitty only for the keyboard protocol and multi-capability XTGETTCAP
  responses [foot(1) local, foot 1.27.0-2; foot.ini(5): the only graphics option is
  `sixel`].
- iTerm2 inline images (IIP): OSC 1337: `ESC ] 1337 ; File = [optional arguments] : base-64
  encoded file contents ^G` (BEL or ST terminator); arguments name (base64 filename), size
  (bytes, progress only), width / height (cells, pixels, or percent), preserveAspectRatio
  (default 1), inline (default 0 = download, 1 = display)
  [iterm2.com/documentation-images.html, accessed 2026-08-29]. Used by iTerm2, WezTerm,
  Warp, Tabby, VSCode, Rio ("renders images at incorrect sizes"), Bobcat [yazi image-preview
  table].
- Character cells: lower-half blocks (2 px per cell vertically), quarter blocks, glyph
  "symbols" matching; truecolor only if $COLORTERM says truecolor / 24bit, else 256 colors
  [github.com/atanunq/viu README; github.com/hzeller/timg README; hpjansson.org/chafa/man/,
  all accessed 2026-08-29].
- Multiplexers: tmux / screen need passthrough (chafa `--passthrough auto|none|screen|tmux`,
  "New option" in 1.14.0, 2024-01-08) [chafa --help local;
  raw.githubusercontent.com/hpjansson/chafa/master/NEWS, re-read 2026-08-29]; tmux needs
  three tmux.conf options and `--enable-sixel` at build time for sixel; Zellij: only
  kitty-old and sixel, its sixel "is quite buggy and has serious performance issues" [yazi
  image-preview, re-read 2026-08-29].
- Overlay windows on Wayland need a layer-shell compositor: ueberzugpp names sway, hyprland,
  niri, wayfire [github.com/jstkdng/ueberzugpp README, re-read 2026-08-29]; yazi repeats
  "only supports Hyprland, Sway, Niri, and Wayfire" [yazi image-preview].

## 1. chafa
- LGPL-3.0-or-later for library and CLI [hpjansson/chafa README; pacman -Si chafa 1.18.2-2];
  C, with Python and JavaScript bindings [README]; 1.18.2 released 2026-04-29 per the GitHub
  release (NEWS dates it 2026-04-30), repo pushed 2026-08-28
  [api.github.com/repos/hpjansson/chafa; NEWS, accessed 2026-08-29]; Arch extra [pacman
  -Si]. Installed here: `chafa --version` = "Chafa version 1.18.2", loaders AVIF GIF HEIF
  JPEG JXL PNG QOI SVG TIFF WebP XWD, SIMD mmx sse4.1 popcnt avx2 (run 2026-08-29).
- Emits: `-f, --format` "one of [iterm, kitty, sixels, symbols]. The default is iterm, kitty
  or sixels if the connected terminal supports one of these, falling back to symbols ("ANSI
  art") otherwise"; `--probe auto|on|off` "Probe terminal's capabilities and wait for
  response", `--probe-mode any|ctty|stdio` [man chafa local, 1.18.2].
- Decoders: bundled libnsgif (GIF) and lodepng (PNG); optional JPEG, SVG, TIFF, WebP, AVIF,
  HEIF, JPEG XL, QOI, XWD [README; NEWS]; the Arch build depends on libavif, libheif,
  libjxl, librsvg, libwebp [pacman -Si chafa 1.18.2-2]. No RAW.
- Sizing: `-s, --size WxH`, `--scale N|max`, `--fit-width`, `--stretch` (implies `--scale
  max`), `--exact-size auto|on|off`, `--align`, `--view-size WxH`, `--font-ratio W/H`,
  `--margin-bottom/right`, `--relative on|off` cursor positioning, `--clear` [chafa --help
  local]. (`--center` from the earlier pass is not in 1.18.2's help; alignment is
  `--align`.)
- Animation: `--animate on|off` (default on), `-d, --duration`, `--speed` (multiplier or
  fps) [chafa --help]; GIF CPU cut 75 % and peak memory 95-99 % in 1.2.0 (2019-08-04)
  [NEWS].
- Contact sheet: `--grid CxR` per screenful ("auto" allowed, `-g` alias), `--label on|off`
  filenames below images (`-l` alias), `--files PATH|-` and `--files0` list from stdin;
  1.18.0 (2025-11-09): "Multiple files can now be decoded in parallel. This greatly speeds
  up grid mode on multi-core systems"; `--threads`; `-w, --work 1-9` CPU-vs-quality dial;
  `-O, --optimize 0-9` output compression [chafa --help; NEWS].
- Latency: no numbers published in README / man / NEWS - improvements are qualitative
  ("greatly speeds up", "75%") [NEWS, re-read 2026-08-29].
- blik: MISSING (v0.4.1 has no terminal output at all). PROPOSED: POST-1.0 - the TUI was
  ruled post-1.0 with S4 re-scoped to a cull strip + one `--print`/thumb-to-file CLI verb
  (2026-08-29); when that verb is built, REUSE chafa's mechanism (shell out, or link
  libchafa) for symbol/contact-sheet rendering rather than reimplement it.

## 2. timg
- GPL-2.0 [timg README; GitHub API spdx GPL-2.0]; C++; v1.6.3 released 2025-09-27, repo
  pushed 2026-08-05 [api.github.com/repos/hzeller/timg, accessed 2026-08-29]; NOT in the
  Arch official repos, AUR timg 1.6.3-2 last modified 2025-10-06 [pacman -Ss ^timg$ empty;
  aur rpc v5, accessed 2026-08-29].
- Emits: `-p half | quarter | kitty | iterm2 | sixel`, "Auto-detect graphics, otherwise
  'quarter'" [README].
- Decoders: GraphicsMagick (default, broad), libjpeg-turbo fast path, libav/FFmpeg for
  video, librsvg, poppler+cairo for PDF, libopenslide, QOI, stb_image fallback [README].
  Plays video and webcams (/dev/video0) [README].
- Sizing: `--fit-width`, `-U/--upscale` with an integer-step limiter, `--auto-crop`; grid
  `--grid=cols[xrows]` with `--title` format strings [README]. Animation: `--loops`,
  `--frames`, `-t seconds` [README].
- Latency: none published [README].
- blik: MISSING. PROPOSED: REJECT as a dependency (GraphicsMagick + ffmpeg, AUR-only); its
  `--grid --title` is the contact-sheet UX reference for the post-1.0 `--print` verb.

## 3. viu (+ viuer)
- MIT [viu README; GitHub API]; Rust; v1.6.1 released 2025-12-15, repo last pushed the same
  day (quiet since) [api.github.com/repos/atanunq/viu, accessed 2026-08-29]; Arch extra viu
  1.6.1-2 [pacman -Si].
- viu is "basically the front-end of viuer" [README]; viu 1.6.1 depends on `viuer = {
  version = "0.11", features = ["print-file"] }` and `image = "0.25"`
  [raw.githubusercontent.com/atanunq/viu/master/Cargo.toml lines 13-14, re-read 2026-08-29 -
  the earlier ":17,19" line numbers were off]; viuer 0.11.0 decodes with the image crate,
  sixel is feature-gated behind icy_sixel or sixel-rs
  [raw.githubusercontent.com/atanunq/viuer/master/Cargo.toml:3,23,26-37].
- Emits: kitty, iTerm, sixel (experimental, feature flag), fallback lower-half blocks with
  truecolor / 256 by $COLORTERM [viu README; github.com/atanunq/viuer README, accessed
  2026-08-29]. Terminal detection (viuer source, described): kitty = NO env vars, it sends a
  graphics query (`a=q`, id 31, first with a temp file for local support, then direct data)
  followed by a primary-device-attributes request and looks for the `Gi=31;OK` reply -
  `get_kitty_support()` returns None / Local / Remote
  [raw.githubusercontent.com/atanunq/viuer/master/src/printer/kitty.rs]; iTerm = env vars
  only: TERM_PROGRAM containing iTerm / WezTerm / mintty / rio / WarpTerminal, LC_TERMINAL
  containing iTerm / WezTerm / mintty / rio, or a non-empty KONSOLE_VERSION
  [src/printer/iterm.rs]; sixel = primary device attributes (`ESC [ c`) reply containing
  ";4;" or ";4c" [src/printer/sixel_util.rs]; all accessed 2026-08-29.
- Sizing: fits the terminal size keeping aspect; `-w` / `-h` override [viu README].
  Animation: a single GIF loops until interrupted [viu README]. Latency: none published.
- blik: MISSING. PROPOSED: POST-1.0 - viuer is the candidate crate for the ruled `--print`
  verb: same image crate blik already uses, MIT, three protocols + fallback; the maintenance
  pause is the risk (8 months without a push).

## 4. kitty icat + the graphics protocol
- kitty GPL-3.0-only, 0.48.2 released 2026-07-30 [pacman -Si kitty 0.48.2-1;
  api.github.com/repos/kovidgoyal/kitty/releases/latest, accessed 2026-08-29]; Arch extra,
  depends on python3 + lcms2 among others [pacman -Si]. icat IS a Go kitten: the repo
  directory kittens/icat holds main.go, detect.go, transmit.go, process_images.go,
  scaling_test.go beside a thin main.py / __init__.py
  [api.github.com/repos/kovidgoyal/kitty/contents/kittens/icat, accessed 2026-08-29]; the
  icat docs themselves do not say which language.
- icat: "Without it only PNG/JPG/GIF/BMP/TIFF/WEBP are supported", everything else through
  ImageMagick (`--engine auto|builtin|magick`); `--place WxH@LxT`, `--scale-up`, `--fit
  both|height|width|none`, `--align`, `--background` (composite transparency), `--loop`
  (default -1), `--transfer-mode file|memory|stream` (auto), `--detect-support`,
  `--print-window-size`, `--stdin` [sw.kovidgoyal.net/kitty/kittens/icat/, re-read
  2026-08-29]. "kitty's image display protocol may not work when used within a terminal
  multiplexer such as screen or tmux, depending on whether the multiplexer has added support
  for it or not" [same].
- blik: MISSING. PROPOSED: POST-1.0 - any blik terminal output must speak BOTH sixel (foot)
  and kitty (kitty / ghostty / wezterm) - two encoders, which is exactly what viuer /
  ratatui-image abstract.

## 5. ueberzugpp
- GPL-3.0-or-later [pacman -Si ueberzugpp 2.9.10-1]; C++; v2.9.10 released 2026-05-18, repo
  pushed the same day [api.github.com/repos/jstkdng/ueberzugpp, accessed 2026-08-29]; Arch
  extra, depends on opencv, libvips, chafa, libsixel, wayland, libxcb [pacman -Si].
- Output methods "x11, wayland, sixel, kitty, iterm2, chafa": images as X11 / Wayland CHILD
  WINDOWS over the terminal (compositors: "sway, hyprland, niri and wayfire"), else the
  protocol / chafa fallbacks; driven by JSON commands
  (`{"action":"add","identifier":...,"path":...,"x":..,"y":..}`) over stdin or a unix
  socket; integrations named: yazi, vifm, ytfzf, image.nvim; "a drop-in replacement for the
  now defunct ueberzug project" [ueberzugpp README, re-read 2026-08-29 - the earlier "lf,
  fzf" integration list was wrong]. ranger's wiki: "The original python version of ueberzug
  has been discontinued but an active fork rewritten in C++ is available and works as a
  drop-in replacement" [github.com/ranger/ranger/wiki/Image-Previews, re-read 2026-08-29].
- blik: MISSING. PROPOSED: REJECT as a dependency; it is the file manager's problem, not the
  viewer's.

## 6. libsixel / sixel encoders
- MIT; C; "a C encoder/decoder implementation for DEC SIXEL graphics ... and two converter
  programs, img2sixel and sixel2png"; loaders libpng / libjpeg / gdk-pixbuf / gd; img2sixel
  decodes GIF animations; color quantization built in [github.com/libsixel/libsixel README,
  accessed 2026-08-29].
- Maintenance split: Arch libsixel 1.10.5-1 (built 2025-03-12) points at
  github.com/libsixel/libsixel [pacman -Si libsixel] - and THAT repo is archived (API
  `archived: true`, last push 2025-01-10) [api.github.com/repos/libsixel/libsixel, accessed
  2026-08-29]; the original saitoha/libsixel is active again (release v1.8.7-r2 on
  2026-05-03, pushed 2026-08-19) [api.github.com/repos/saitoha/libsixel/releases/latest;
  /repos/saitoha/libsixel, accessed 2026-08-29]. Which line distros follow (repology,
  accessed 2026-08-29): the archived 1.10.x fork almost everywhere - Arch, Fedora 42-44,
  Debian testing, Ubuntu 25.04, Alpine 3.22, openSUSE Tumbleweed, NixOS, Gentoo all ship
  1.10.5 (Debian stable / Ubuntu LTS 1.10.3); only Debian unstable and Homebrew have moved
  to saitoha's 1.8.7-r2; FreeBSD ports 1.8.6 [repology.org/project/libsixel/versions]. So
  the API a distro package exposes today is the fork's, while the living upstream is the
  original - a real ABI/versioning hazard for anyone linking it.
- Rust encoders: icy_sixel or sixel-rs behind viuer's feature [viuer Cargo.toml:26-37];
  ratatui-image encodes sixel itself [crates.io description].
- blik: MISSING. PROPOSED: POST-1.0 - if the cull-strip TUI is built, encode sixel in Rust
  (icy_sixel / ratatui-image); do NOT link libsixel (C dep with a forked upstream and a
  split package base).

## 7. File-manager previews
- yazi 26.8.15 (MIT, Rust; released 2026-08-15; Arch extra) [pacman -Si yazi 26.8.15-1;
  api.github.com/repos/sxyazi/yazi/releases/latest, accessed 2026-08-29]. Built-in
  previewer: decodes with the image crate
  [raw.githubusercontent.com/sxyazi/yazi/main/yazi-adapter/Cargo.toml:30, accessed
  2026-08-29]; downscales to `[preview] max_width / max_height` with `image_filter` nearest
  / triangle / catmull-rom / lanczos3, `image_quality` 50-90, `image_delay` ms before
  sending (debounce for fast scrolling), a persistent `cache_dir` cleared by `ya cache
  clear` [yazi-rs.github.io/docs/configuration/yazi, accessed 2026-08-29]. Protocol picked
  "based on the priority from top to bottom" relying on `$TERM`, `$TERM_PROGRAM`, and
  `$XDG_SESSION_TYPE`: kitty unicode placeholders (kitty >= 0.28.0, Ghostty), kitty old
  (Konsole; "Doesn't work under tmux"), IIP (iTerm2, WezTerm, Warp, Tabby, VSCode, Rio,
  Bobcat), sixel (foot, Windows Terminal >= v1.22.10352.0, st+patch, Black Box), then
  ueberzugpp windows, then chafa block art [yazi image-preview, re-read 2026-08-29].
  Plugins: a previewer is a Lua table with `peek(job)` / `seek(job)`; rules `[plugin]
  prepend_previewers = [{ mime = "image/*", run = "..." }]` and the same for preloaders;
  `ya.image_show(url, rect)` draws a file downscaled into a rect, `ya.image_precache(src,
  dst)` writes the cached thumb [yazi-rs.github.io/docs/plugins/overview and /plugins/utils,
  accessed 2026-08-29]. Openers: `[opener]` entries with `run`, `orphan`, `block`, `desc`;
  `[open]` rules by `mime` / `url` glob -> `use` [yazi configuration docs].
- ranger 1.9.4 (GPL-3.0-only, Python) [pacman -Si ranger 1.9.4-5]: `set preview_images
  false` and `set preview_images_method w3m` by default
  [/usr/lib/python3.14/site-packages/ranger/config/rc.conf:74,117, re-read 2026-08-29];
  methods on the wiki: w3mimgdisplay, ueberzug (ueberzugpp), urxvt, iTerm2, kitty, mpv, imv,
  wezterm-image-display-method [ranger wiki Image-Previews, re-read 2026-08-29 -
  "urxvt_full" from the earlier pass is not on that page]. scope.sh's image/* branch: if
  EXIF orientation != 1, ImageMagick `convert -auto-orient` into $IMAGE_CACHE_PATH and exit
  6 ("display that cached image"), else exit 7 ("draw the file itself")
  [ranger/data/scope.sh:142-152 local, re-read 2026-08-29]. rifle.conf opens image mimes
  with the first installed of imv, pqiv, sxiv, feh, mirage, ristretto, eog, eom, nomacs,
  geeqie, gpicview, gwenview [ranger/config/rifle.conf:183-194 local, re-read 2026-08-29] -
  blik is not on that list.
- blik: MISSING as a previewer (both managers already solve it); HAVE-by-config as an opener
  once a rifle.conf line / yazi `[open]` rule names blik (v0.4.1's `blik FILE|DIR` CLI is
  enough). PROPOSED: ADD the two config snippets to blik's README (docs only, zero code, any
  release).

## 8. ratatui-image (the S4 candidate)
- MIT [github.com/benjajaja/ratatui-image README; crates.io license field, accessed
  2026-08-29]; 11.0.6 on crates.io, updated 2026-06-25, "An image widget for ratatui,
  supporting sixels, kitty, iterm2, and unicode-halfblocks"
  [crates.io/api/v1/crates/ratatui-image, re-read 2026-08-29].
- Picks a protocol by "Guess by env vars. If that fails, query the terminal with some
  control sequences. Fallback to 'halfblocks'"; `Image` widget = fixed rows / cols, scaled
  once; `StatefulImage` re-fits at render time; decodes with the image crate [README].
  Known: "Termwiz backend does not work at all"; "Sixel image rendered on the last line of
  terminal causes a scroll" [README]. No GitHub releases (API 404); crates.io is the release
  channel.
- blik: MISSING; the crate DESIGN sec 4 names for S4 [DESIGN.md:108]; alive. PROPOSED:
  POST-1.0 - S4 stays the gate, re-scoped (ruling 2026-08-29) to a cull strip.

## What a blik TUI could be (three options, evidence)

RULED 2026-08-29: TUI is POST-1.0, S4 re-scoped to "cull strip + one `--print`/thumb-to-file
CLI verb".

(a) A full TUI viewer (ratatui + ratatui-image emitting kitty / sixel).
- Who does it already: yazi's previewer (full protocol matrix, cache, debounce, in Rust)
  [sec 7]; chafa / timg for one-shot display with grids and animation [sec 1-2]. Nobody
  ships a keyboard CULLING TUI - viu / timg / chafa print and exit.
- Cost: two encoders (sixel for foot, kitty for kitty / ghostty / wezterm) [sec 0]; sixel
  re-quantizes a palette per frame and chafa exposes a `--work` dial because it is CPU-heavy
  [chafa --help]; nobody publishes a riffle rate over sixel (chafa's NEWS has no fps numbers
  [NEWS]), so 10-20 images/s is an open question that only S4's measurement can answer;
  interaction at cell granularity (zoom region, crop handles) is S4's own open question
  [DESIGN.md:215-216]; only kitty Unicode placeholders survive scrolling and multiplexers
  [kitty protocol page; yazi image-preview].
- Verdict: REDUNDANT with yazi + a GUI opener for browsing and with chafa / timg for
display. The only non-redundant piece is the cull loop (1-9 move, trash, undo) over a
thumbnail strip - a small shell over blik-core + ratatui-image. blik: MISSING. PROPOSED:
POST-1.0 with S4 re-scoped to "cull strip in foot (sixel) and kitty (kitty), riffle rate +
CPU", not "viewer" - this is the ruling, sourced from this section. (b) `blik --print` /
pipe mode: emit the current image, or a contact sheet of a folder / the marked set, to the
terminal.
- Evidence it is thin: chafa `--grid --label --files -` [sec 1], timg `--grid --title` [sec
  2], viuer's single-struct API on an image::DynamicImage [sec 3], icat `--place` [sec 4].
  blik-core already produces scaled thumbs (Thumbnailer, DESIGN sec 5 Grid; v0.3 worker pool
  `[perf] thumb_workers`); handing RGBA to viuer (MIT) gives kitty / iTerm / sixel /
  halfblocks with no event loop. New code = one CLI verb + a grid layout.
- Value: single images overlap chafa exactly; the contact sheet of the MARKED set (or of a
  cull bin) is the piece only blik can make, and it is the graphics extension of DESIGN sec
  5 "Unix glue: output-selection to stdout".
- Verdict: blik: MISSING. PROPOSED: POST-1.0 (ruled: one `--print`/thumb-to-file verb), not
spike-gated - viuer is proven; the cost is one dependency and one verb. (c) A previewer /
opener hook for yazi / ranger ("blik is the viewer that opens from the file manager").
- Opener side is free: a rifle.conf line and a yazi `[open]` rule [sec 7] - no blik code.
- Previewer side: yazi decodes JPEG / PNG / etc. itself [sec 7], so a blik previewer only
  adds value for what the image crate cannot decode (HEIF / AVIF via libheif, SVG via resvg,
  RAW embedded previews from v0.9). Mechanism: a `blik --thumb-to-file SRC DST --size WxH`
  verb, a Lua previewer that calls it then `ya.image_show(DST, rect)` (mirrors
  `ya.image_precache`) [yazi plugins docs]; for ranger the same verb writes
  $IMAGE_CACHE_PATH and scope.sh exits 6 [scope.sh:131-133,142-152 local].
- Verdict: PROPOSED: ADD the opener docs now (zero code); the previewer needs the same
  file-output primitive as (b) - one verb serves both, POST-1.0.

Verdict vs D-006 / S4 [DESIGN.md:74-75,108,215-216, re-read 2026-08-29]: the DISPLAY half of
S4 is already answered by the field - sixel works in foot, kitty works in kitty / ghostty /
wezterm, ratatui-image and viuer wrap both from the image crate blik uses. The INTERACTION
half (zoom region, crop selection, riffle rate at cell resolution) is what nobody ships and
what S4 must measure. The 2026-08-29 ruling took this: S4 = cull-strip question, (b) + (c) =
one non-spike CLI verb, all post-1.0.

## Top 3 to steal (mechanism, not code)
1. yazi's preview pipeline: decode -> downscale to max_width / max_height -> cache file ->
   `image_delay` debounce before sending [yazi configuration docs] - blik's Thumbnailer
   already does the first two in memory; the cache file is v0.8 O-4 (on-disk freedesktop
   thumbs).
2. Probe the terminal, do not trust $TERM: chafa `--probe`, kitty `--detect-support`,
   viuer's graphics-query + device-attributes chain, ratatui-image's
   env-then-query-then-fallback chain [chafa --help; icat docs; viuer source; ratatui-image
   README]. POST-1.0 with the verb.
3. kitty Unicode placeholders (U+10EEEE) as the only way an image survives inside a
   cell-grid TUI that scrolls [kitty protocol page] - ratatui-image implements them.
   POST-1.0 with the cull strip.

## Reject / overkill for blik
- Linking libsixel (C, upstream fork split, distros on the archived line); GraphicsMagick /
  ffmpeg (timg); ueberzugpp overlay windows; a full TUI viewer competing with yazi's preview
  plus a GUI opener; halfblock / symbol rendering of blik's own (chafa owns it); any of this
  before v1.0 (ruled).
