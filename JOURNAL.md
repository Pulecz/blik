# blik - JOURNAL

Index and charter for the per-entry design journal in docs/journal/. Newest first.

## Why this exists (two jobs)
1. Understand the code. Plain-English teaching for an owner who does not read Rust fluently:
   WHAT a change does, WHY, and the language/toolkit idioms it uses.
2. Recover / postmortem. Every entry carries an assumptions + risks ledger. When a direction
   goes bad, POSTMORTEM.md reads these ledgers to find which assumption broke.

## Rules
- One entry per tier 2 / 3 change, spike result or decide-session (tiers: CLAUDE.md;
  may span several commits). Copy
  docs/journal/TEMPLATE.md. Commit it WITH the code it describes. Cite commit hashes +
  DESIGN section. Never restate the diff.
- Small fixes and pure research-inventory tasks get no entry (the commit / RESEARCH file
  covers them).
- Entry 0000 is always the spike-phase recap: what each throwaway spike proved and the
  idioms it introduced. It is written once the blocking spikes pass, before app code.

## Index
| #    | date       | title                    | commits | decisions / DESIGN refs |
|------|------------|--------------------------|---------|-------------------------|
| 0317 | 2026-11-13 | Spike S31 FAIL (laptop): no libmpv way steps back as fast as forward; the last 60 drawn frames come back in 10 ms from a ring of textures, any other frame is an exact seek, 50 ms to 1.1 s by keyframe distance and tiles: the written limit in DESIGN 27; the ring in the shipped compare is the owner's ruling (T-259) | (this) | D-306, D-296 |
| 0316 | 2026-11-13 | The mpv investigation (T-256): the 200 ms start is mpv's core waiting for its first frame shown while blik waited for the shape, ended by taking the frame undrawn (0.077 s against 0.278 s); the black tiles are a plain tile's texture resized in place before libmpv's first frame, now a new texture (D-305); the rest is T-258; = 0.6.92 TAGGED (h135 4 of 4) | 42d1571 | D-305, D-243 |
| 0315 | 2026-11-13 | Video lists as view tiles, measured against plain tiles: 30 of 30 lit, 0 drops, the first frame 32 ms against 270 ms, CPU 1.06x; F8 / Shift+Enter open and close the grid, Esc keeps D-247; `view-tile-videos` in `--version` (T-255); the grid part alone on rig 1 (T-250) | (this) | D-304, D-303, D-260, D-259, D-247 |
| 0314 | 2026-11-13 | A plain tile draws no frame before mpv reports its video's shape: a media library organizer's broken tiles ("only few bottom lines of video show"), 20 of 20 black on 0.6.89 in `onetile`, 20 of 20 lit; a check on the render lines' order in `arustiles` and `tilechurn` (T-221, T-253); 0.6.90 TAGGED on H-133, 4 of 4; the cause and the ~200 ms start wait T-256, a better way to play T-257 | (this) | D-226, D-268, D-260 |
| 0313 | 2026-11-13 | The video suite on desktop: three runs in a row inside 160 s (T-249, T-243); the fleet's fetch had nothing to bring from a passing run, the grabs listed at any depth (T-248); the grid frame's median FAILs only beside another rig's videos, 2 of 10, alone 10 of 10 (T-250 waits on the owner's ruling) | (this) | D-300, D-294, D-295, D-186 |
| 0312 | 2026-11-13 | A view tile's own key binds win over the tiles' keys: a media library organizer's Tab shows its info panel on a picture tile, ctrl+Tab still cycles; a media library organizer's overlay draws inside its tile; `--version` words `view-tile-binds`, `socket-header-fields` (T-254) | (this) | D-277, D-278, D-260 |
| 0311 | 2026-11-13 | The video batch, release 1 (0.6.89): a tiles window whose helper dies before its tile opens quits (T-251); `http-header-fields` over a plain window's and a view tile's socket (T-252); `arustiles` replays a media library organizer's real launch (T-221 waits on H-131); a dark sample names its GL state and is read again (T-253 not reproduced, 0 of 20) | (this) | D-301, D-302, D-227, D-232 |
| 0310 | 2026-11-12 | a media library organizer's round 0351 applied: a SIGKILLed tile helper's tile closes, one killed before its tile opens leaves an empty tiles window (T-251), the header over a socket only on a bare tile (T-252); desktop's video budget 160 s until T-241 (two runs inside it, one past it under load: T-250); a reshaped tile logged black once (T-253) | c3a67bb, (this) | D-300, D-227, D-232, D-290 |
| 0309 | 2026-11-12 | The video suite's fleet rows: the collage's six-cell load phase alone on its rig (`collageload`), uosc and thumbfast shipped to the fleet box, a missing tool's skip a NOTE line; clipzoom's 2x check on desktop | (this) | D-299, D-290, D-294 |
| 0308 | 2026-11-11 | The bench's image sets on the NAS behind a `bench/images` symlink; set tomls and SOURCES lists tracked in `bench/sets/`; the suites read a local copy of a set (`scripts/bench_sets.py`) | (this) | D-298 |
| 0307 | 2026-11-11 | Clip screens' one view: mpv's zoom keys, Ctrl+wheel about the pointer and a Ctrl+drag zoom and pan every tile alike at the reference's pixel scale; holding b flashes the reference in the focused tile | (this) | D-265, D-136 |
| 0306 | 2026-11-11 | Clip screens' one transport: mpv's transport keys and the socket act on every tile through a barrier on drawn frames, blik's own A-B loop, a screen resumes as left, HDR in software, drops reported per op | (this) | D-296, D-292 |
| 0305 | 2026-11-11 | Clip screens' pick: `y` the focused tile's clip, `=` no visible difference; `blik-clip-pick` / `blik-clip-picks` on the socket, `--clip-picks FILE`; blik's own properties one list in blik-core | (this) | D-265, D-019 |
| 0304 | 2026-11-11 | Spike S29c FAIL: no config at 0 drops a core; the shown-frame barrier drops only at the start (4K HDR in software, 1080p) and 1-2 at 4K SDR wraps; T-217 built with `framedrop=no`, drops reported | (this) | D-296 |
| 0303 | 2026-11-11 | Clip screens for ffmpegger: `--clip-screens FILE` / `loadlist FILE clip-screens`, labelled tiles a screen, PageDown / PageUp, `blik-clip-screen`; 14/14 on testpc | 0730bf9 | D-291, D-265 |
| 0302 | 2026-11-11 | The suites on testpc while this PC is busy (fleet-installed-test.sh), a time budget per suite and box (suite-budgets.txt); testpc 432 s, one speed bar its own (H-127) | ab555bb | D-294, D-290 |
| 0301 | 2026-11-11 | Every suite waits on events (one shared suite_waits.py, a guard per suite); the video suite on 4 rigs at once (RIGS=N): 362 -> 118 s, the others 282 -> 242 s | c92e10a | D-290 |
| 0300 | 2026-11-11 | The video suite waits on events, not fixed sleeps: 340/340 twice, parts 536 -> 362 s; a bare sleep refuses the run | (this) | D-290 |
| 0299 | 2026-11-11 | S29b FAIL on drops: blik's barrier holds every op on one frame (spread 0, exact steps, the loop within 1); 1-2 drops a core at a resume at 4-6 x 4K; mpv refuses the GPU stack | (this) | D-266 |
| 0298 | 2026-11-11 | T-112: 170 dropped values with a destructor reviewed; 28 now print, a redo's undo save shows, 19 sends by one rule, 8 kept with a reason | (this) | - |
| 0297 | 2026-11-11 | T-234: rule B by item (arm, closure, field, element, statement) in the five area files; v0.6.83..v0.6.84 picks 1 video part, not 22 | (this) | D-289 |
| 0296 | 2026-11-11 | S30 PASS: a strip's pages by a lattice of one page height, 22 of 22 boundaries on the T-084 strips; gutter rows alone fail on flat page content | (this) | - |
| 0295 | 2026-11-11 | T-199: the brisque plugin, OpenCV's BRISQUE (LIVE model) in `i`, within 0.0234 points of cv2 on ten CC0 photos | (this) | D-287 |
| 0294 | 2026-11-11 | T-053: a camera RAW without a same-named picture opens by its largest embedded JPEG, turned by its orientation; culled with its sidecars | (this) | D-286, D-288 |
| 0293 | 2026-11-10 | S7 PASS: a RAW's largest embedded JPEG and its orientation by blik's own walk (9 of 9 formats; LibRaw 8, rawler 5) | (this) | D-288 |
| 0292 | 2026-11-10 | T-052: a picture whose profile is not sRGB (ICC in seven formats, the HEIF / AVIF colour tag) is converted to sRGB in the viewer and the grid; `[view] colour_management`, `i`'s colour line | (this) | D-285 |
| 0291 | 2026-11-10 | T-233: rule B, a main.rs change runs the video parts only inside a function that names video | (this) | D-284 |
| 0290 | 2026-11-10 | T-106: i on a picture steps short -> full (EXIF, XMP, the plugins) -> off, in the viewer and the grid; `[info] full_fields` | (this) | D-282 |
| 0289 | 2026-11-10 | T-227: F2 renames the marked pictures by `[organize] rename_pattern`: plan on the status line, Enter, u / U | (this) | D-281 |
| 0288 | 2026-11-10 | T-232: shift+o steps own -> sharpest -> by colour (the largest swatch's hue, greys last) | (this) | D-280 |
| 0287 | 2026-11-10 | T-200: ctrl+f filters the list (rated, labelled, no screenshots); hidden pictures wait aside and come back in order | (this) | D-279 |
| 0286 | 2026-11-10 | T-229: a video's info names an MP4 as MP4 (the demuxer list cut to the extension's entry), single video and tiles | (this) | none |
| 0285 | 2026-11-10 | T-231: i on a tile shows blik's info panel for the focused tile, shift+i mpv's stats there, in both key sets; `PARTS=tileinfo` | (this) | D-278 |
| 0284 | 2026-11-10 | T-230: ctrl+Tab / ctrl+shift+Tab cycle the tiles beside Tab, in both key sets (a media library organizer binds Tab on a tile) | (this) | D-277 |
| 0283 | 2026-11-10 | T-201 + T-206 measured: blik's AV1 extra on desktop is its egui frame (+0.3 points), the OSC equal (B-70); HDR peak detection runs (GL 4.6 core, the PeakDetect shader) | (this) | D-273 |
| 0282 | 2026-11-10 | T-226: alt+] / alt+[ step the focused tile's share of the width (50 .. 80 %) beside a column of the rest; a fill pauses and mutes the others and gives each its own state back (`[video] tile_fill`); `PARTS=tilesize` | (this) | D-276 |
| 0281 | 2026-11-10 | T-225: alt+b gives the focused tile the layout's big place, alt+shift+arrows swap it with a neighbour; `["blik", "tile_big"]` on a tile's own socket; `PARTS=tileorder` | (this) | D-275 |
| 0280 | 2026-11-10 | T-211: `i` on a video shows blik's own info overlay (twelve fields from libmpv's OSD strings, `[info] video_fields`), shift+i mpv's stats page, in both key sets; `PARTS=info` | (this) | D-274 |
| 0279 | 2026-11-10 | T-204: SIGTERM, SIGINT and SIGHUP quit as q does (a pipe the handler writes to, a thread that wakes the window), so libmpv's cores shut down and their scripts' `shutdown` runs; `PARTS=signal` | (this) | D-273 |
| 0278 | 2026-11-10 | T-094: `blik rename` tokens `{make}` `{model}` `{lens}` `{n}` and `{genre}` from a `genre` WASM plugin (Luminary's classify); a second run finds `{n}` names already named; `[plugins] genre = false` refuses | (this) | D-272, 14 |
| 0277 | 2026-11-10 | T-101: alt+d marks every picture of a near-duplicate group but its sharpest; the shift+o pass also hashes its decode, `dupes::near_groups` shared with `blik dupes`; plugin-test case D | (this) | D-271, 14 |
| 0276 | 2026-11-10 | T-223: a tile's own mute holds across focus moves (the owner: "per-tile mute must work"); blik follows each core's `mute` while the tile has the sound and gives it back when the focus returns; `PARTS=mute` 4 FAIL on 0.6.79, 8/8 on the fix; the single-video unmute of H-119's run c not reproduced | (this) | D-269, 25 |
| 0275 | 2026-11-10 | T-222: H-116's render lines show a tile whose video restarts swinging every tile's size between 4:3 and 16:9, and it draws dark; `scripts/tile-log-digest.py` reads the tile logs for the owner, numbers only (selftest 14/14); a tile keeps its last shape between files, 0.6.78 reshaped 28 / 18 / 18 / 18 times for 6 shape changes, the fix 0 / 0 / 0 / 6 (`tilechurn`); the dark tile not reproduced headless | (this) | D-268, 25 |
| 0274 | 2026-11-10 | T-210: the `i` overlay's plugins on two worker lanes (tilt alone, the rest by speed), each line when ready, late results dropped; the frame that shows a picture 99 -> 3 ms with `i` on (B-69) (D-267) | (this) | 14 |
| 0273 | 2026-11-10 | T-221: a media library organizer's tiles replayed with the owner's portrait clips (helpers, `.pl` of http URLs, `best`, a window beside, vaapi, a view tile reshaped later): 9/9 lit, not reproduced; each tile's render sizes and lit shares go into its libmpv log (`print-text`) for the owner's next a media library organizer play | (this) | 25 |
| 0272 | 2026-11-10 | Spike S29 FAIL both ways: clips in lockstep (T-215). Tiles hold 6 x 4K at 0 drops and play within 1 frame, but pause / step / loop drift and one vaapi 4K HDR tile differs; the `xstack` stack is in step but drops 46 at 4 x 4K; 4K back-steps ~1.8 s (D-265) | (this) | 27 |
| 0271 | 2026-11-08 | T-214: a media library organizer's "tile bug" on plain video tiles not reproduced headless in five variants (a media library organizer's launch and order, http, the owner's mpv config, 4K, a retile); the owner's digest asked (H-115); closed, no defect: the owner saw none; 0.6.77 TAGGED | (this) | 16 |
| 0270 | 2026-11-08 | T-209: the video collage, up to six cells play their videos (sound by `tile_sound`, the wheel to a cell, loop, the slideshow waits; Enter / w / Esc on a full-size cell stay the collage's) (D-262) | (this) | 16 |
| 0269 | 2026-11-08 | T-212: the release's video suite by part, each part's files since the last tag (`PART_AREAS`, `SINCE`), its seconds in installed-test's summary (D-263) | (this) | tests |
| 0268 | 2026-11-08 | POSTMORTEM read against a rewrite: no entry caused by the code's shape; the order image side -> all tasks -> video side -> polish -> a possible readability rewrite (D-261) | (this) | 1, 9 |
| 0267 | 2026-11-08 | T-208 view tiles: `--tile-view`, one blik view per tile drawn in a child Ui, its own socket, keys after `[keys.tiles]`; B-67 four views 1.01-1.03x one window's memory (D-260) | (this) | 25 |
| 0266 | 2026-11-08 | T-207: Esc never quits the tiles window (both key sets; the profile over an old config), F8 / Shift+Enter the grid on a video under `--keys=mpv`, Shift+Enter the grid with blik's keys (D-259) | (this) | 25, 15 |
| 0265 | 2026-11-08 | standard 2.16.6 -> 2.17.1: `waits on` status, size an appetite, the TASKS grep, rule 26's clause, rule 30 pauses, "land" reworded, calibration 0.15; the hook's interpreter merged by hand | (this) | - |
| 0264 | 2026-11-08 | One run per suite in a release: no `just test-package`, installed-test picks the suites whose files changed since the last tag (`DRY=1`, `SUITES=`) | (this) | D-258 |
| 0263 | 2026-11-08 | Sort by sharpness and mark below (T-164): shift+o measures the list on `thumb_workers` threads and orders it sharpest first, alt+m marks the less sharp; plugin-test X, Y, Z; B-66 16 ms a photo | (this) | D-253, D-257, B-66 |
| 0262 | 2026-11-08 | `--log-file=PATH` (T-203): libmpv's own log, one file per core (the viewer PATH, the window's tiles PATH-tileN, a helper's tile its own path, the grid none), `log-file` in `--version`; the 10th tile refused (checked) | (this) | D-255 |
| 0261 | 2026-11-08 | Each libmpv core its own thumbfast names (T-202): the tiles' helpers shared one socket and one thumbnail file (shown headless, then one each); a SIGTERM leaves the helpers behind, a `quit` none (T-204) | (this) | D-254 |
| 0260 | 2026-11-08 | B-65 filed: without the frame lines blik's AV1 CPU is still 1.75x mpv's on laptop (T-198 done), the growth in blik's main thread and libmpv's OSC script (T-201); a media library organizer's crashes read: the tiles' SIGBUS likely thumbfast's pid-named file shared by every core (D-254, T-202), `--log-file` (D-255, T-203), the 2026-10-24 aborts D-198's | (this) | D-254, D-255 |
| 0259 | 2026-11-07 | The assess plugin (T-091): Luminary's sharpness, exposure and noise on the 512 px area copy in the `i` overlay, bit-for-bit Luminary's numbers on generated frames (its grey is image's f32 `to_luma8`, not the integer formula); on the CC0 set blik's copy within 2.4 % of the full picture's | (this) | D-251, D-252, D-161 |
| 0258 | 2026-11-07 | B-60 / B-61 filed: z20 riffles to the end at 13.1 a second (T-185 done); laptop's AV1 0 drops (T-184 done, not repeated); a held key's repeats reach blik one per three refreshes, winit's repeat timer counting from its late service (T-187 placed); AV1 CPU 1.82x with the frame lines on (T-198) | (this) | D-240, D-243 |
| 0257 | 2026-11-07 | The release's video suite only on video changes (D-249): `just installed-test` takes `VIDEO` auto, 1 or 0; auto runs the video part when a video file changed since the last tag; a skip prints a NOTE (chrome + dialog in ~40 s) | (this) | D-249 |
| 0256 | 2026-11-07 | `--keys=mpv` on a video (T-195): the mpv key profile edits `[keys.video]` too, Esc leaves fullscreen (never quits), Enter is the next file, Delete reaches mpv; `PARTS=mpvkeys` 3/3 | (this) | D-247 |
| 0255 | 2026-11-07 | A seek past a video's end acts at once, as mpv (T-197): keep-open made blik decode to the last frame first (0.6.70: Up to exit 284-2036 ms, mpv 51); blik reads mpv's own key bindings and runs its end rule at once for a seek key past the duration (20 ms) | (this) | D-246 |
| 0254 | 2026-11-07 | Spike S28 (T-171): the collage's cells over one list against D-226's tiles; bar 1 FAIL (its first cells run at load1 21.8 dropped 4-5 frames in all six cells), bar 2 PASS after one warm-up per mode (0 drops, CPU 1.02x, RSS 1.01x, VRAM 1.02x, the switch 59 ms median in both); the cells not built, the tiles alone (D-248) | (this) | D-248 |
| 0253 | 2026-11-07 | blik's video keys against `mpv --no-config` (T-194): `PARTS=parity` presses 25 keys in both, 25 of 26 rows the same, the differences written (D-246); mpv's f set only libmpv's fullscreen, now the window follows (T-196); `--keys=mpv` on a video is T-195 | (this) | D-246 |
| 0252 | 2026-11-07 | The video hint once per list, mpv's keys in `?` (T-128): the hint on the first video of each list ends "? lists them"; `?` in a list that holds a video ends with mpv's keys as blik hands them over (`Keymap::video_takes`, one rule for routing and help); `[video] hint = "help"` keeps the line off | (this) | D-245 |
| 0251 | 2026-11-07 | The last item's video ends blik, as mpv does (T-193): the end on the list's last item quits (not with a controller, not with stay); a keyframe seek past the end under keep-open never reached an end at all (paused on the last keyframe, eof-reached false), so the viewer's core plays with `keep-open-pause=no` | (this) | D-244 |
| 0250 | 2026-11-07 | The window thread never waits on libmpv's core (T-192, B-64): the cause, 200 ms calls into the core on the window thread (libmpv's render thread) during each seek; the per-frame values from libmpv's events, commands on a `blik-mpv-calls` thread, a socket's `seeking` from the seek count's own event; seeks 314 -> 107 ms (mpv 104) | (this) | D-243 |
| 0249 | 2026-11-07 | Where blik's seek time goes (T-191, B-63): libmpv's vo waits out its 200 ms for a render once or twice in every blik seek while blik's frame loop runs no pass; libmpv's seek and the render call are fast; video-bench.py `--mpv-log`; fix row T-192 | (this) | D-190 |
| 0248 | 2026-11-07 | A manga book reads right to left (T-181): ComicInfo.xml's `Manga` Yes / YesAndRightToLeft read in the page list's pass, Left goes on and a pair's first page sits on the right; `alt+b` flips it; a damaged file reads left to right | (this) | D-234, D-242 |
| 0247 | 2026-11-07 | Two-page spreads on a key (T-180): `b` for the session in a book or a folder, D-233's pairing in blik-core `spread`, `shift+b` moves it by a page, the spreads seen come back as seen, "5-6/24", a pair refuses the cull keys; View > Pages | (this) | D-233, D-241 |
| 0246 | 2026-11-07 | blik's own video frame times per run (T-184, the lines): `--verbose` prints a vframe line per video frame drawn; video-bench.py `--frame-lines` keeps them per blik run in `<csv>.frames.jsonl`; B-61 asked | (this) | D-190 |
| 0245 | 2026-11-07 | A short seek's `seeking` true / false reaches the socket (T-188): libmpv's own seek starts counted, a seek between two reads sends both lines; B-62 headless 18 / 18 seek rows valid; blik's seek 3x mpv's opens T-191; T-190 closed as z20's box | (this) | D-135, D-190 |
| 0244 | 2026-11-07 | The sizes next goes to another scene (T-186): public-sizes' next a-1mp -> c-24mp (60.3 of 255 apart at 64x48, the old pair 3.1); `make-sets.py --check-next`; the five earlier rows marked | (this) | - |
| 0243 | 2026-11-07 | A held key waits for the picture (T-185): a repeat of next / prev is dropped while the picture under the cursor is not on screen; `just ipc-test` 226/226 with a slow loopback route, the control on 0.6.67 skipped pictures 7-29 | (this) | D-240 |
| 0242 | 2026-11-07 | The way back from a comic book shown (T-189): the opened book's line "NAME: N pages - alt+up goes back" and Go > Leave the comic book with its key, greyed outside a book; `just ipc-test` 218/218 | (this) | D-239 |
| 0241 | 2026-11-07 | B-59 filed: z20's 1080p H.264 fullscreen at 1.11-1.26x mpv's on 0.6.66, T-172's FAIL gone; mpv fell by up to 30 % since B-54 too (the box); leningradskaya-aerial window 1.53x opens T-190 | (this) | D-190 |
| 0240 | 2026-11-07 | A comic book marked on screen (T-183): a dark plate with a book icon and the page count in the cover's corner, in the grid and the viewer; the book line was drawn and faded after 5 s (H-102's miss); `just ipc-test` 216/216 with pixel checks | (this) | D-238 |
| 0239 | 2026-11-07 | The fleet's runs of 2026-11-07 filed (B-55 .. B-58, B-51): laptop's AV1 drops are blik's, not the order (T-184); the held-key riffle one picture per three refreshes on testpc / laptop (T-187) and nothing shown on z20 once the cursor outruns the decode (T-185); public-sizes' next is invisible (T-186); blik's socket misses a short `seeking` (T-188); z20's CPU waits on B-59 | (this) | D-183, D-190 |
| 0238 | 2026-11-07 | Comic books in a folder's list (T-182): each book beside the pictures, shown by its first page with its page count; Enter opens it (Open too), alt+Up back at the book; the cull keys, Delete and undo move the book file, the picture tools refuse it; `just ipc-test` `shelf:` checks | (this) | D-237 |
| 0237 | 2026-11-07 | Comic archives on the command line (T-086): `blik BOOK.cbz` (.cbr / .cbt / .cb7, the format from the content) shows the pictures in natural order, view-only, read from the book into memory; libarchive opened at the first book; encrypted / damaged books refused in blik's words; `just ipc-test` 183/183 | (this) | D-157, D-235, D-236 |
| 0236 | 2026-11-06 | A tile or the viewer's video area that changes size is cleared to black and drawn again at once (T-179): before, its new texture showed the GPU's leftovers until mpv's next frame, a picture under a media library organizer's 5 s duration for all 5 s; `PARTS=redraw just video-test` 2/8 before, 8/8 after | (this) | D-179, D-226 |
| 0235 | 2026-11-06 | bench.py: a probe grab that times out twice ends only that run, one invalid row "run lost", the batch goes on (T-174); each riffle's per-picture record in `<csv>.riffle.jsonl`: the probe's change times for every viewer, blik's landed decodes and shown pictures (T-175's bench part) | (this) | D-183, D-190 |
| 0234 | 2026-11-06 | Each tile its own HTTP header fields and picture duration (T-178, D-232): the helper sends its `--http-header-fields` / `--image-display-duration` with `blik-tile-open`, the tile's core gets them before its list; mpv 0.41's default duration is 5 s; 6 headless checks (`tilehttp`) | (this) | D-232, D-227, D-134 |
| 0233 | 2026-11-06 | The tiles' sound as a flag (T-176, D-230): `--tile-sound=all|focused` on `blik --tiles` and `blik --tile-into` over `[video] tile_sound`, the helper passes it to the window; alt+l's layout name on blik's status plate (T-177; the tile's OSD text went unseen in H-97); 51 headless checks | (this), 86c503f | D-230, D-229, D-210, D-150 |
| 0232 | 2026-11-06 | The tiles' layouts centre and best (T-170, D-229), a media library organizer's templates on 16:9 cells: `--tiles=LAYOUT`, `[video] tiles_layout`, alt+l cycles grid -> centre -> best, `blik-tiles-layout` on the window's and every tile's socket; table tests on a media library organizer's numbers; 47 headless checks | (this) | D-229, D-226, D-219 |
| 0231 | 2026-11-06 | The fleet's runs B-54, B-47, B-46, B-48 (bench_kit, blik 0.6.58): T-126 done, its bar met on testpc and laptop, z20 no 4K verdict; new FAILs T-172 (z20 H.264 Full HD fullscreen 1.53-1.63x) and T-173 (laptop AV1 drops when blik plays first); bench.py's preflight without blik fixed; T-174 a grim timeout ends a batch; T-175 the riffle on the screens | (this) | D-187, D-183 |
| 0230 | 2026-11-06 | A socket per video tile (T-169, D-227): `blik --tile-into=WINDOW --input-ipc-server=OWN` asks the tiles window for a tile (`blik-tile-open`), starts it when none answers, waits until its tile closes; each tile's socket is one mpv with blik's `focused`, `quit`, bindings, observers and checked lists; 17 headless checks, helpers 15 MB each; the window socket's `loadlist` now through the EDL check | (this) | D-227, D-226, D-211 |
| 0229 | 2026-11-06 | Video tiles (T-161, D-226): `blik --tiles FILES` or shift+w, each tile an mpv with its own list (files dealt as a media library organizer deals), the collage's grid, Tab / alt+arrows / click focus, double click fills, q closes, `[video] tile_sound`, the window socket answers for the focused tile; 23 headless checks; the viewer's core no longer starts on the way out | (this) | D-226, D-210, D-219 |
| 0228 | 2026-11-06 | Spike S27 PASS (T-160, D-225): six 1080p clips with sound as six libmpv tiles in one glow window, 0 dropped frames in 3 x 30 s, 0.74x the CPU and 0.86x the VRAM of six blik windows placed as a media library organizer does; a first run looped inside the window and hid drops (mpv resets its counters), rerun on 60 s copies | (this) | D-225, D-210, D-219 |
| 0227 | 2026-11-06 | T-139: the selected video cell in the grid flips through six keyframes every 0.7 s (`[grid] video_slideshow`, D-224); a worker with its own software core per cell, gone when the cursor leaves; 4K HEVC: keyframes in 0.41 s, first change 0.13 s; egui wakes a delayed repaint a frame early, the switch timer adds it back | (this) | D-201, D-224 |
| 0226 | 2026-11-06 | T-126 (B-53): blik drew every video frame twice (egui's settle frame after `request_repaint()`); libmpv's update asks `request_repaint_after(1 ms)`; `--verbose` counts frames and passes; desktop headless: frames halved, video-test load passes, video-bench's single pairs within the spread; the fleet's B-54 asked | (this) | D-179, D-187 |
| 0225 | 2026-11-06 | T-168 (B-52): HEAD's next picture one probe sample later than 0.6.39 is the glow renderer of a `video` build (D-179), not a release: HEAD on vulkan 22.2 ms, on glow 27.0; journal 0222's claim superseded | (this) | D-179 |
| 0224 | 2026-11-05 | T-147 (B-50): video-bench.py `--players` adds Celluloid, Haruna (both through mpv's IPC) and VLC (rc stats); headless none drops a frame, Celluloid costs 20.7 % CPU in its main thread, Haruna 3.1 %, VLC 2.6 % but up to 78 % on AV1; VLC has no seek rows (rc refuses a seek while paused) | (this) | D-183, D-190 |
| 0223 | 2026-11-05 | T-145 (B-49): the owner's cold-start run, the page cache dropped before each open; the picture on screen 187 / 248 / 235 ms for blik / swayimg / qView (+97 / +99 / +59 over the first-run open), blik's lead over qView 86 -> 48 ms | (this) | D-183 |
| 0222 | 2026-11-05 | T-110 (B-45): 0.6.37 and 0.6.39 rebuilt from their tags give the same camera next headless (22.2 / 21.7 ms), so DP-1's one-frame step needs DP-1; HEAD is one probe sample later (25.9 ms), a new row T-168 | (this) | D-162 |
| 0221 | 2026-11-05 | T-146 (B-44): Right held 10 s on a 300-picture CC0 set; blik, swayimg and qView all keep up at 25 repeats a second headless (23.4-23.5 a second), swayimg at 1.5 cores, blik 0.5; the first 200-picture batch measured the folder's end | (this) | D-183 |
| 0220 | 2026-11-05 | T-167 (B-43): one shift+l costs 106 ms key to screen on public-camera's fit copy (the plugin 92 ms, about 34 ns a pixel); zoomed, the fit copy first (96 ms), the full decode's LUT at 518 ms; 0.6.55 the same there (T-166 is the one-photo case) | (this) | D-167, D-221 |
| 0219 | 2026-11-05 | T-127 batch 2 + T-131: `public-videos-2` (two portrait CC0 clips x four codecs; a 30 s H.264 gull cut with chapters, two audio tracks, SRT and a VobSub track written by make-sets itself); no CC0 PQ / DV source; `PARTS=cc0` video-test 42/42 | (this) | D-189 |
| 0218 | 2026-11-05 | T-092: shift+f marks in-focus edges green (a 3 x 3 Laplacian of the luma), blown highlights red and crushed shadows blue over the shown picture; a pixel plugin, a preview never saved | (this) | D-160 |
| 0217 | 2026-11-05 | T-166: a grown window gets a bigger fit copy, not the full photo; the draw path asks for the full decode only past the window's fit copy, and `set_limits` makes the re-fit happen at once (one-photo folder headless: LUT 579 -> 95 ms, radius stays 8) | (this) | D-162, D-010 |
| 0216 | 2026-11-05 | T-153 on desktop headless (B-42): picture 2 is read ahead 1.5 s before the key in every run, on both sets; the read-ahead past it waited for the first key, because the fit copy's publish woke nothing (T-165, fixed: picture 3 starts 1.42 s before the key) | (this) | D-162, D-010 |
| 0215 | 2026-11-05 | LUT preview (T-093): shift+l walks the `.cube` files in `luts/`, applied by a pixel plugin that reads the table through the new `data_get` import; identity and invert give the expected pixels; never saved | (this) | D-221, D-160 |
| 0214 | 2026-11-05 | XMP sidecars (T-096): Luminary's `read_sidecar` built in, "XMP: rated 4 of 5, label Blue" in the `i` overlay; the copy reads only a small regular file (a FIFO hung it) and decodes entities; the Luminary handoff rewritten with four defects | (this) | D-161, D-160, D-220 |
| 0213 | 2026-11-05 | screenshot or photo (T-102): flat pixels times sharp edges past 0.006 and no camera EXIF; either share alone misread a dark JPEG photo or a JPEG'd screen; ten CC0 fixtures and generated screens classed right | (this) | D-163, D-220 |
| 0212 | 2026-11-05 | the dominant colours (T-103): five swatches under the `i` overlay's histogram from a k-means WASM plugin with histogram seeds, the same swatches every run; plugin-test reads each box's pixels | (this) | D-163, D-220 |
| 0211 | 2026-11-05 | the phone-processing line (T-095): Luminary's `detect` as a metadata plugin, "phone processing: Google (HDR+ multi-frame merge)" in the `i` overlay; Luminary's eight tests ported; a Sony camera is no phone (Luminary's list said so of every Sony) | (this) | D-161, D-160 |
| 0210 | 2026-11-05 | the tilt hint (T-099): "tilted 2.3 degrees clockwise" in the `i` overlay from a WASM measure plugin, within 0.03 degrees on generated frames; on real photos right at confidence 0.2+, short horizons and turns under a degree read level; its copy 1024 px and averaged | (this) | D-163, D-160 |
| 0209 | 2026-11-05 | B-40: on testpc's screen 0.6.54's formats open peak is one mode (307.9 MiB median), every run with a read-ahead landed before the read; the race lead is ruled out, T-156 done | (this) | B-36, B-40, D-214 |
| 0208 | 2026-11-03 | Delete and undo look only at the file's two XDG trash places, found from the mount table as text; a dead mount elsewhere hung them (the trash crate's `trash_folders()` / `list()` stat every mount); `just dead-mount-test` (T-162) | (this) | D-218 |
| 0207 | 2026-11-03 | a list opens as compare pairs (`--compare-pairs A1 B1 ...`, `loadlist PATH compare-pairs`): next / prev move both panes one pair, `x` keeps the side, an odd count refused, a changed list ends the pairs (T-159) | (this) | D-217 |
| 0206 | 2026-11-03 | a HEIF / AVIF grid decodes tile by tile into blik's one buffer through blik's own FFI to libheif's tile API: 216 MP 1857 -> 1053 MiB, shown under 1.5 GiB; a 12 MP phone grid 0.83x the time (T-148, B-41) | (this) | D-216 |
| 0205 | 2026-11-03 | `--verbose` prints a line per decode that lands (`blik: landed`), the bench counts the read-ahead ones before its peak read (`open_ahead_done`); testpc's run asked of bench_kit (T-156, B-40) | (this) | D-183 |
| 0204 | 2026-11-03 | a hidden blik on vulkan answers no socket line: egui-wgpu's `pre_present_notify` makes winit wait for a frame callback a hidden Wayland surface never gets, so no frame runs; a written limit, glow answers (T-163) | (this) | D-215 |
| 0203 | 2026-11-03 | bench.py measures through bench_kit's probes (window, region, uinput, gpumem, canaries) and writes the kit's version 2 manifest; one code path for both rigs; before / after the same blik 0 flagged (T-055, B-38) | (this) | D-115, D-117 |
| 0202 | 2026-11-03 | blik's start: libmpv loads at the first video, no longer linked; headless the window maps 29.9 ms after launch (66.4 before), the picture 81.6 ms (121.8), 39 MB less peak (T-016, B-37) | (this) | D-214, D-182, O-13 |
| 0201 | 2026-11-03 | blik on crates.io eframe `=0.36.2`; vendor/eframe and its start timers gone; `just idle-test` glow and vulkan 0.00 % idle and hidden; a hidden vulkan blik answers no socket question (T-163) (T-017) | (this) | D-212, O-7 |
| 0200 | 2026-11-03 | eframe 0.36.2 already carries the Wayland busy-loop fix blik vendored; D-111's premise corrected; T-017 then T-016 then T-055; the news for the other projects in two KB feedback sections (D-212) | (this) | D-212, D-111, O-7 |
| 0199 | 2026-11-02 | The collage's on-screen pictures as the socket property `blik-collage` (playlist indexes in placement order, `[]` without a page), for a media library organizer's engaged time (T-158, D-211) | (this) | D-211, D-210 |
| 0198 | 2026-11-02 | An mpv EDL (`.edl`) plays as one video, its time on the EDL's own timeline; blik reads it first and refuses a URL inside; the file tools and `blik sheet` refuse an EDL (T-157, D-211) | (this) | D-211, D-210 |
| 0197 | 2026-11-02 | B-36 filed: 0.6.52 vs 0.6.51 on testpc, z20 and laptop, no time or CPU row moved; laptop's formats peak 311 -> 289 MiB; testpc's formats peak bimodal per run, its median 320 -> 342 (T-156) | (this) | bench_kit:D-092 |
| 0196 | 2026-10-29 | A JPEG of 100 MP and up turned a quarter by its EXIF decodes in 4 strips into the turned picture (T-154, D-209): 216 MP 1748 -> 1133 MiB, shown under 1.5 GiB, at 1.6x the time; smaller photos as before | (this) | D-209, D-205 |
| 0195 | 2026-10-29 | RealMedia and the older containers mpv plays are videos (T-155, D-208); RealMedia's stream copies refuse (ffmpeg writes a file nothing plays); a turned avi / wmv / flv / mpg / ts / ogv copy kept no flag since 0.6.48 and is an MKV now | (this) | D-208, D-197 |
| 0194 | 2026-10-29 | EXIF flips and 180 in the decoded buffer, the flip of 5 / 7 too (T-151): a 216 MP JPEG at orientation 3 peaks 1748 -> 926 MB, at 5 shown at 1750 MB where 0.6.51 is killed under 2 GB; 6 / 8 as today (S26), the options are T-154 for the owner | (this) | D-205 |
| 0193 | 2026-10-29 | JPEG XL decodes event by event (T-149, D-206): blik's ceiling refuses it at the basic info (216 MP at 512 MB: refused at 85 MB, was killed), and libjxl writes into the buffer blik keeps (peak 1800 -> 1483 MB, shown under 1.5 GB) | (this) | D-206, D-202 |
| 0192 | 2026-10-29 | S26 exif_turn FAIL: no way turns a 216 MP EXIF-turned JPEG at <= 1.15x RGBA and <= 1.3x today's time (in place 1.09x / 4.5x, 16 strips 1.12x / 4.1x, lossless turn 3.14x / 3.3x and up to 7 levels off); a scanline decode is unmeasured; orientations 6 / 8 stay | (this) | D-205 |
| 0191 | 2026-10-29 | S25 heif_tiles FAIL on its peak bar: a 216 MP grid HEIF tile by tile into one buffer, 1840 -> 1129 MiB on 4 workers (1.37x RGBA, bar 1.10x), 0.81x today's time with a libheif context per worker (one shared context decodes one tile at a time), pixels equal; T-148 waits on the owner | (this) | D-205 |
| 0190 | 2026-10-29 | B-30 filed: the four T-123 rows on testpc, z20 and laptop (display only, bench_kit:D-091); blik's open 220-290 MiB, swayimg's 115-230; the kit's three findings: T-152 (swayimg's next on Intel), bench.py's unseen next, T-153 (blik's next ready before the key on laptop only) | (this) | D-183 |
| 0189 | 2026-10-29 | standard 2.16.5 -> 2.16.6: split spike ids in the checks, the calibration line (0.13 over 2066 steps); `standard.mk` deleted a fifth time | (this) | - |
| 0188 | 2026-10-25 | the image crate decodes into one RGBA buffer, RGB widened in place (A', T-143): a 216 MP PNG peaks 1868 -> 1250 MB (the owner's 1517 -> 899) and shows under a 1.5 GB cap where the old build is killed; `just memcap-test` (systemd-run memory caps, seven formats); HEIF, JPEG XL, lossless WebP and EXIF turns stay at 2x (T-148 .. T-151) | (this) | D-205, 19.1 |
| 0187 | 2026-10-25 | the bench reads peak memory (VmHWM of the viewer's process tree) and CPU time at every open and next: `open_vmhwm`, `open_cpu_ms`, `next_vmhwm`, `next_cpu_ms` (T-123 part 1, D-183); a forced headless --quick run: 44 of 44 rows valid | (this) | D-183 |
| 0186 | 2026-10-25 | huge pictures on limited RAM (T-142): six viewers read, all but libvips decode whole; spike S24 PASS: a 216 MP PNG streamed row by row fits the screen at 8-10 MiB (today 1444) in 1.19-1.35x the time, a 1:1 window 21 MiB; options A-D in DESIGN 19.1 for the owner | 84cbc31, 0be6c6b, (this) | 19.1 |
| 0185 | 2026-10-25 | the grid's libmpv cores decode on 2 threads (`vd-lavc-threads=2`, not one per core): on the S22 clips the grid's peak RSS 2520 -> 1040 MB, a frame's median 110 -> 79 ms; thumbfast's other options (+3 % / +5 %) left out | (this) | D-204, DESIGN 21, T-138 |
| 0184 | 2026-10-25 | the first config write (first-run answer, `blik init`) sizes `[perf] decode_max_mb` to the machine: a quarter of the RAM in whole GiB (8 GB -> 2048, 32 GB -> 8192, this box 23552); unreadable /proc/meminfo keeps 2048 | (this) | D-203, DESIGN 19.1, T-141 |
| 0183 | 2026-10-25 | blik's own decode ceiling `[perf] decode_max_mb` (default 2048 MiB): the image crate's 512 MiB default refused a 216 MP PNG; checked from the header before any decoder allocates; the owner's PNG decodes in 1010 ms, peak RSS 1518 MB | (this) | D-202, DESIGN 19.1, T-140 |
| 0182 | 2026-10-25 | spike S23 PASS: a libmpv core in software gathers 6 keyframes of the worst S22 clip (4K HDR10 HEVC) in 779 ms with the grid core's options, 427 ms with thumbfast's on 2 decoder threads; peak RSS 864 against 314 MB (T-138); the slideshow waits on the owner (T-139) | (this) | D-201, D-186 |
| 0181 | 2026-10-25 | a GIF reads only its A-B range: `palettegen` waits for its input's end and an output `-t` trims after the graph, so 0.6.48-0.6.49 decoded to the end of the file (huba.mkv: 26.9 -> 4.7 s from 155 s before its end, PSNR 26.4 -> 27.9) | (this) | D-197, D-200 |
| 0180 | 2026-10-24 | video tools after H-82: progress on the status plate (ffmpeg's `-progress`, the sheet's frames), WebP at compression level 4 (level 6 was 23x slower for 3 %), turned copies `-rot-right` / `-rot-left`, each key beside its word; video-test seconds per part, `load` by name (3 min 5 s without it) | (this) | D-200, D-199, D-197 |
| 0179 | 2026-10-24 | video file tools on alt+x (cut fast / exact, WebP / GIF, rotate, remux, no audio, contact sheet) + `blik sheet VIDEO`; the fast cut probes its keyframe, since ffmpeg's seek lands 3/23 s early on B-frame video; the grid aborted on 90-degree phone clips since 0.6.43 (libmpv's software renderer): frames turned by blik now; video-test `tools` 46/46, `rotated` 4/4 | (this) | D-197, D-198, D-182 |
| 0178 | 2026-10-24 | no "Cannot load libcuda.so.1": mpv 0.41's CUDA interop prints ffnvcodec's line to stderr (plain mpv too; fixed upstream in 8e88661); blik loads only the vaapi interop where libcuda cannot open; video-test `quiet` FAILs on 0.6.46, 77/77 PASS | (this) | D-195 |
| 0177 | 2026-10-24 | standard 2.13.0 -> 2.16.5: rules 16 (B-n, 28 runs numbered in BENCHMARKS), 29, 30, 31 (`Searches:`), the fast-pass hook (H-81), `raw-window-handle` backfilled | (this) | D-193, D-194 |
| 0176 | 2026-10-17 | the video bench on the fleet: sockets out of the repo (+ a preflight row), exit 1 without a valid row or after 4 identical failures, no A/V sync row without audio; batch 1 judged (FAILs only H.264 Full HD on z20 / yoga3050, T-126's baseline), yoga3050 refuses 4K | (this) | D-190 |
| 0175 | 2026-10-17 | a media library organizer's slideshow items: a video the slideshow reaches draws without input and plays (one pause, mpv's way); `PARTS=slideshow_video` fails on 0.6.45; the slideshow walks a strip 75 % an interval (strip-test 34/34); T-129 uosc's prev / next follow blik's list; T-100 the `shake` plugin | (this) | D-191, D-192 |
| 0174 | 2026-10-17 | T-130 the fleet's video bench as blik's script (`bench/video-bench.py`: blik vs mpv `--gpu-api=opengl`, fullscreen + 1280x720, 5 pairs, preflight, judge; `bench/mpv_ipc.py` shared with video-test); dry run PASS; blik seeks ~200 ms slower (T-126 lead) | (this) | D-190 |
| 0173 | 2026-10-17 | T-127 batch 1: six CC0 Commons videos (3 x 4K, 3 x Full HD) cut to 20 s as source / H.264 / HEVC 10-bit / AV1, `public-videos-1` with sha256; `PARTS=cc0` video-test 74/74; the fleet run handed to bench_kit | (this) | D-189 |
| 0172 | 2026-10-16 | H-75's notes on 0.6.43 (T-124): the end of a video moves on, `<` `>` on pictures, Left held at a video's start goes back, the keyframe near 10 % in the grid (libmpv in software), the status line over a video | (this) | D-184, D-185, D-186, D-187 |
| 0171 | 2026-10-16 | T-116 videos inside blik: libmpv on glow, mpv's keys / mouse / OSC / config, blik's file keys reserved, Right at the end moves on, `--mpv-config` / `--mpv-profile`, IPC passed to libmpv; `just video-test` 51/51 (0 drops at 4K60, CPU 1.2-1.4x mpv's) | (this) | D-180, D-182 |
| 0170 | 2026-10-16 | T-117 glow vs wgpu headless: opens 20-24 % sooner, idle VRAM +16.5 % on camera photos - bar missed, glow the default of a `video` build only; 8192 texture cap on glow (strip-test) | (this) | D-179 |
| 0169 | 2026-10-16 | H-74 passed (both GPU windows like the owner's mpv, glow cheaper); videos ruled: glow (T-117 checks pictures first), mpv's keys, mouse, OSC and config inside blik, Ctrl+M marks; pitch pictures and videos; bench additions after the release | (this) | D-179, D-180, D-181, D-182, D-183 |
| 0168 | 2026-10-16 | testpc: JPEG XL decodes in 59 ms, opens in 249; T-111 closed (part A ran under the first-run dialog) | (this) | - |
| 0167 | 2026-10-16 | S22: libmpv inside blik - glow PASS, dmabuf FAIL by small margins (+1 point of a core), sw FAIL; looks like vo=gpu, HDR darker than gpu-next; the bridge is the owner's | (this) | D-179, D-164, D-142 |
| 0166 | 2026-10-16 | z20: C-11 part B PASS with the seed fix; JPEG XL opens in 670 ms, decodes in 443 (warm slower than the first run); T-111's premise in doubt | (this) | D-175, D-176 |
| 0165 | 2026-10-16 | T-115: strips over 8192 px in tiles of 4096 rows (in view plus one each side, the next one prepared on a worker); the full-size request keeps strips whole; strip-test 27 checks | (this) | D-178, D-176 |
| 0164 | 2026-10-16 | S21 PASS: strips over 8192 px in tiles of 4096 rows with one overlap row; the tiles in view plus one each side on the GPU (first paint 17-20 ms, at most 100 MiB); T-115 builds it | (this) | D-178 |
| 0163 | 2026-10-16 | T-085: the strip view - a tall strip opens width-fitted at its top; wheel scrolls, Ctrl+wheel zooms, PgDn / Space / PgUp / Home / End inside it; cached at the window's width; strip-test 14 checks | (this) | D-156, D-174, D-177 |
| 0162 | 2026-10-16 | T-084: public-strips, tall strips from the CC0 frames (1600x6160 / 12360 / 12000 + a photo); today blik shows a strip whole in ~114 ms | (this) | D-156, D-174, D-177 |
| 0161 | 2026-10-16 | T-105: JPEG XL through the system libjxl (decode 12 MP 191 -> 26 ms; within 1 level of jxl-oxide on every file; restore through libjxl); PKGBUILD depends libjxl | (this) | D-168 |
| 0160 | 2026-10-16 | blik on testpc's OLED (open 229.7 / next 131.1 ms) and z20's panel (372.7 / 69.3); the fit bar 0.95 (D-175); ratio metrics with 3 decimals; T-111 | (this) | D-175 |
| 0159 | 2026-10-16 | The Rust KB's hardening pack: workspace lints (3 string slices fixed, 158 `let _ =` drops listed for T-112), debuginfo cap (76 GiB freed), `just test-package` | (this) | T-112 |
| 0158 | 2026-10-16 | public_release_standard's files: CONTRIBUTING.md, AGENTS.md, SECURITY.md (private reports: a crafted image is the attack), the GitHub PR and bug templates, release.just | (this) | D-173 |
| 0157 | 2026-10-16 | llm_vibecoding_standard 2.9.0 -> 2.13.0: tooling refreshed; rules 26 (work and wait), 4 (literal values), 28 (POSTMORTEM short entries, two written), STATUS.md; class public under Pulecz (D-172) | (this) | D-172, D-167 |
| 0156 | 2026-10-14 | T-090 the WASM plugin runtime (three contracts, a fresh instance per call, 256 MiB cap, 2 s deadline; built-in plugins embedded) + T-098 the histogram in the `i` overlay (11.6 ms the first time; plugin-test 12 checks) | (this) | D-166, D-167, D-160, D-143 |
| 0155 | 2026-10-13 | Spike S20 PASS for libjxl (T-082): 12 MP JPEG XL 245 -> 28 ms, 17.7 MP 363 -> 35 ms against jxl-oxide, pixels within 1 level, +0.07 MB against +2.85 MB; adoption is the owner's ruling | (this) | D-158, D-159, D-129 |
| 0154 | 2026-10-13 | T-083: still WebP through libwebp's advanced API with threads: decode lossy 185 -> 67 ms, lossless 170 -> 134 ms; headless open lossy 125 (qView 131), lossless 183 (qView 166) | (this) | D-158, D-072, D-051 |
| 0153 | 2026-10-13 | R-7 on the Toshiba Z20 (H-4), over exarch with `scripts/r7-drive.py`: a 15.8 MP open paints in 228 ms (Ryzen 149), next in one frame, idle 0 %, `--no-gpu` zooms in ~0.15 s; D-106, D-110, D-162 hold | (this) | D-106, D-110, D-162, O-8 |
| 0152 | 2026-10-13 | Decide session: plugins I-N accepted (D-163); videos inside blik through libmpv, spike S22 after T-083 (D-164; a second mpv window rejected on tiling sway, no fork); `[advanced] jpeg_scaled_first_paint` (D-165) | (this) | D-163, D-164, D-165 |
| 0151 | 2026-10-13 | T-081: the viewer's JPEGs through libjpeg-turbo, big ones painted first from the scaled decode, the first decode after the first frame: decode 31-42 % shorter (50 MP 343 -> 238 ms), upload under 1 ms (ipc-test 144) | (this) | D-162 |
| 0150 | 2026-10-13 | T-080: `--keys=mpv`, mpv's keys where they show on a picture (`>` `<` Enter, f, Esc leaves fullscreen, Space pause, Alt+arrows pan, F8 grid, Delete does nothing), blik's own on the rest; `<` / `>` read from the typed text (ipc-test 138) | (this) | D-154 |
| 0149 | 2026-10-13 | T-054 done: blik 0.6.36's baseline on the CC0 sets, run by bench_kit (repeat check PASS; open 150 ms on 17.7 MP, next 23-32 ms at every size to 155 MP, JXL the slowest decode); the kit's O-1 closed: headless stands in for blik's timers and idle CPU / GTT / VRAM, never for screen times or idle RSS (bench_kit:D-040) | (this) | - |
| 0148 | 2026-10-12 | T-054 `baseline-public` (blik + 2 controls on the CC0 sets) and O-1 run 3 `parity3` handed to bench_kit's night queue; T-067 parts 1 and 3 need bench modes first | (this) | D-152 |
| 0147 | 2026-10-12 | T-068: 17 CC0 files picked and pinned (ten 17.7 MP FZ1000 camera frames, 12-155 MP sizes, a CC0 animated GIF); make-sets builds public-camera / public-sizes / public-formats (D-153); fetch and build after bench_kit's runs | (this) | D-153 |
| 0146 | 2026-10-12 | H-64's notes: Open / Open folder open the picker with its path line ready (D-149, `[ui] picker_path_line`); status lines on a dark plate, alerts amber (D-150, `[colors] alert`); "cannot open", no apology (dialog-test 29) | (this) | D-149, D-150 |
| 0145 | 2026-10-12 | H-45 parity day 2 on a fresh boot (run parity2): blik's timers, idle CPU / GTT / VRAM and the probe delay PASS; other viewers' screen times and idle RSS FAIL (imv's first change 2x headless both days); day 1 is uptime-confounded; paths to bench_kit | (this) | - |
| 0144 | 2026-10-12 | T-061 done: the DP-1 repeat check PASSes on a fresh boot (A vs B, A vs C: 0 flagged, 31 rows; capture 6.2-6.3 ms per run); runs t061-repeat and parity2 in the matrix | (this) | - |
| 0143 | 2026-10-12 | T-076: `probe_capture_ms` per run (the median grim duration) and the `# capture:` header, read by bench_kit's compare without `--capture`; an uptime WARNING; blik's rows keep their run note again (a shadowed variable since c50e37d) | (this) | - |
| 0142 | 2026-10-12 | H-61: 5 minutes after a reboot the probe's capture max is 13.0 ms again (24-25 at 3.5 days up), every viewer back with it (blik next 46.0 -> 27.1): T-061's drift builds up with uptime; DP-1 runs compare within one uptime band | (this) | - |
| 0141 | 2026-10-12 | H-63: Open folder refuses a folder holding more than `[advanced] open_folder_limit` pictures (default 20000, 0 = off) with a polite line, the list kept (D-148; dialog-test 25) | (this) | D-148 |
| 0140 | 2026-10-12 | H-60's notes: Open folder loads subfolders by default (`[view] open_folder_recursive`, D-146); F10's menu bar on the very top in `toolbar`, the toolbar below it (D-147); chrome-test on the kit's VirtualPointer (dialog-test 22, chrome-test 33) | (this) | D-146, D-147 |
| 0139 | 2026-10-12 | H-50: the desktop is not T-061's trigger (capture max 25.0 ms as it was, 24.0 bare); the probe's capture time follows uptime and swap (13 / 18 / 25 ms at 0.3 / 2.8 / 3.5 days); a run after a reboot next (H-61) | (this) | - |
| 0138 | 2026-10-12 | llm_vibecoding_standard 2.8.1 -> 2.9.0: rule 4 (owner work as a conversation, H-n as numbered steps), rule 26 (estimates, D-137 already), rule 27 (no first-person authorship) | (this) | - |
| 0137 | 2026-10-12 | file dialogs T-079: Open, Open folder, Save a copy as with the in-app picker (D-145); a URL picture saved too (T-073); dialog-test 19, +624 KB | (this) | D-145 |
| 0136 | 2026-10-12 | H-59's notes: the first-run question previews 1-4 behind it and OK writes; information lines fade after 5 s, failures stay; F10's bar below the toolbar (chrome-test 31) | (this) | D-125, D-126 |
| 0135 | 2026-10-12 | chrome modes T-062: `[ui] chrome` minimal / menus / toolbar / full, menus and a 17-button Phosphor toolbar from the command registry, F10, the one-time first-run question writing the config (chrome-test 27 headless; a persistent virtual pointer replaced wlrctl) | (this) | D-124, D-125, D-126, D-144 |
| 0134 | 2026-10-12 | T-067 headless: IPC ms, blik vs mpv driven as a media library organizer does (first picture 95 vs 124 ms, next 11 vs 63 ms on screen); CLI batch vs magick / vips / jpegoptim / oxipng / exiftool (faster but AVIF; a wrong exiftool flag renamed the owner's g80 JPEGs, restored) | ceac45c, (this) | D-131, D-139 |
| 0133 | 2026-10-11 | spike S19 PASS for wasmtime: a 24 MP blur 350 ms vs 190 native (1.84x with compile and copies), no start cost, +11.3 MB; wasmi 20x; the O-9 plugin contract drafted (D-143; the runtime stays post-1.0) | (this) | D-143 |
| 0132 | 2026-10-11 | `--verbose` prints egui's repaint causes per second (`blik: why: main.rs:N=30 ...`), none while idle (T-056); `just ipc-test` 117 checks | (this) | - |
| 0131 | 2026-10-11 | spike S17 PASS for libav in process (4K first frame 34 ms, previews 21-412 ms, grid 0.07 s), FAIL for ffmpeg per frame; libav linked costs +23 ms every start, so a `blik-video` helper (D-142; the owner's H.264 clips confirmed it, H-55) | (this) | D-142 |
| 0130 | 2026-10-11 | plugins and presets (T-066): `[plugins] ipc`, `[ipc] server = "auto"`, `blik --version` names the features, dist/PKGBUILD `_preset=all|default|minimal`; `just ipc-test` 115 checks | (this) | D-128, D-132 |
| 0129 | 2026-10-11 | the collage (T-065): `w`, four layouts, a cursor a media library organizer acts on, pages; the slideshow's pages / rolling, shuffle, `[` / `]`, `p` pause that resumes, fade, a media library organizer's progress bar; JPEG cells decode scaled (194 -> 48 ms a page); `just collage-test` 47 checks PASS headless | (this) | D-133, D-138, D-141 |
| 0128 | 2026-10-11 | https pictures (T-064): rustls with ring, the system's certificates, `[http] max_mb`, `[plugins] http`; `just url-test` 32 checks PASS headless; makepkg's lto broke ring's link, so the PKGBUILD has `!lto` | (this) | D-134, D-128, D-140 |
| 0127 | 2026-10-11 | 0.6.28 tagged after H-52 (a media library organizer with blik: "epicly fast"); the `c` slip owned, a media library organizer no longer binds it; a media library organizer's slideshow progress bar into T-065; old rows first, then spike S19 WASM (T-077); T-067 gains IPC timings | (this) | D-138, D-139 |
| 0126 | 2026-10-11 | compare's hint and the bottom lines sit above the strips (the owner's H-52); a media library organizer's answers (`blik_bin`, `osd-overlay none` already accepted, a collage cursor cell into DESIGN 16); bench_kit 0.2.7 noted (T-076) | (this) | D-136, D-133 |
| 0125 | 2026-10-11 | the compare view (T-051): `d` pins the reference, the active pane riffles; linked zoom / pan (same region, `z` same pixel, `shift+d` unlink); cull keys on the active picture; `x` swap, `shift+x` new reference, hold `b` blink, `v` flip; strips light the larger copy; `just compare-test` 35 checks PASS headless | (this) | D-136 |
| 0124 | 2026-10-11 | a media library organizer can drive blik: mpv's JSON socket (`--input-ipc-server`, loadlist / observe / keybind / osd, `pause`, `loop-file`), plain http:// pictures with `--http-header-fields`; `just ipc-test` 108 checks PASS headless | (this) | D-132, D-135 |
| 0123 | 2026-10-11 | H-51 ruled: IPC = the mpv subset, socket only when asked; collage four layouts, 6 provisional, fade off by default; `blik URL` after IPC (ureq + rustls, 200 MB, view-only); owner items are self-contained | (this) | D-132, D-133, D-134 |
| 0122 | 2026-10-11 | T-061 offline: the DP-1 drift is the probe's own capture time (one `grim` run per sample; 12-14 ms -> 17-18 ms while viewers draw, headless flat); a run's time rises with it; `bench/probetime.py` | (this) | - |
| 0121 | 2026-10-11 | Rulings: v1.0 is the end (out of ideas, plugins, presets), public only then after a history rewrite; the first GUI start writes config.toml ds's way; plugins = features + `[plugins]` switches; next: T-061, IPC, collage, video spike | (this) | D-126, D-127, D-128, D-130, D-131 |
| 0120 | 2026-10-11 | Licence GPL-3.0-or-later: closed-source programs may not take blik's code (the owner: "closed-source projects taking things"); the vendored eframe keeps MIT / Apache | (this) | D-129 |
| 0119 | 2026-10-11 | Spike S16 FAIL for its lead: 60 hidden busy clients barely move the probe (+0.8 ms); times fall into two groups one 175 Hz refresh apart, and a median of 15 jumps between them (T-061) | (this) | - |
| 0118 | 2026-10-11 | The manifest names the GPU and decoder packages; `manifest.py --diff` says what changed between two runs (open windows 26 -> 62, Geeqie 3.2 -> 3.3) | (this) | - |
| 0117 | 2026-10-11 | T-060's DP-1 check: no titlebar (0 of 576), XnViewMP's next seen on both rigs (T-058 done); the repeat check FAILs A/C on the probe's own delay, which drifts 7-10 ms on DP-1 only (T-061, H-48) | (this) | - |
| 0116 | 2026-10-11 | Probe squares that hold inside a viewer's chrome: only XnViewMP's 50 -> 60 MP pair moves (T-058, H-46 (b)) | (this) | D-123 |
| 0115 | 2026-10-11 | No sway titlebar on the bench's DP-1 windows: default_border none for each batch, restored after (T-060, H-46 ruled yes) | (this) | D-122 |
| 0114 | 2026-10-11 | H-43's night: repeat check FAIL = sway's titlebar on DP-1 (T-060), pics2 met on DP-1, XnViewMP's square flat in its chrome, parity day 1 preview, Unda's batch 2 exit 0 | (this) | - |
| 0113 | 2026-10-09 | The night's invalid rows (T-058): X11 hangs = the probe's load (D-117 fixes), oculante seeded, probe squares hold image 2, XnViewMP's SVG next skipped | (this) | D-120, D-121 |
| 0112 | 2026-10-09 | Spike S15 FAIL for its lead: the X11 viewers' lost windows follow the probe's load (4 of 124), not Xwayland's lazy start (0 of 114) | (this) | - |
| 0111 | 2026-10-09 | No X11 clipboard on Wayland: blik's start no longer starts Xwayland, App::new 73 -> 37 ms (T-059) | (this) | D-118 |
| 0110 | 2026-10-09 | blik's compare is bench_kit's now (0.1.4: flag only outside the spread, NOT COMPARABLE) | (this) | bench_kit:D-009 |
| 0109 | 2026-10-09 | The probe check on DP-1: blik's start swing is gone, image 254 -> 152 ms (D-117) | (this) | D-117 |
| 0108 | 2026-10-09 | The probe waits for the map (D-117): blik's headless open 223 -> 153 ms in a smoke | (this) | D-117 |
| 0107 | 2026-10-09 | Spike S14: blik's ~50 ms swing is the bench's own screen probe (H-40) | (this) | - |
| 0106 | 2026-10-09 | The GPU level run: the GPU's power state does not hold blik's ~50 ms either (H-39) | (this) | - |
| 0105 | 2026-10-09 | The placement run: the swing is wgpu's set_window; CPU placement does not remove it (T-057) | (this) | D-116 |
| 0104 | 2026-10-09 | Timers inside the toolkit start: the slow mode sits in set_window (O-13, T-057) | (this) | D-116 |
| 0103 | 2026-10-09 | Every contender on the same CPUs: `--cpus`, the placement and parity runs (T-057) | (this) | D-116 |
| 0102 | 2026-10-09 | The overnight bench: repeat check FAIL, blik bimodal on DP-1, parity confounded (T-054) | (this) | D-113, D-115 |
| 0101 | 2026-10-09 | llm_vibecoding_standard 2.6.0 -> 2.8.1; check 11 replaces blik's kill guard | (this) | - |
| 0100 | 2026-10-09 | The DP-1 calibrate before the night: three holes in the matrix (T-054) | (this) | D-113, D-114 |
| 0099 | 2026-10-08 | The bench on bench_kit: headless rig, no network (T-054) | (this) | D-115 |
| 0098 | 2026-10-08 | The bench never kills by name (unda handoff) | (this) | D-113 |
| 0097 | 2026-10-08 | The bench in chunks, a rig manifest, a compare tool (T-054) | (this) | D-113 |
| 0096 | 2026-10-08 | Bench image sets: sizes, formats, 10,000 files (T-022) | (this) | D-114 |
| 0095 | 2026-10-08 | The disk thumbnail cache, off by default (T-015) | (this) | D-112 |
| 0094 | 2026-10-08 | JPEG grid thumbnails: camera preview / scaled decode (T-050) | (this) | D-109 |
| 0093 | 2026-10-08 | Renderer bench + `[perf] renderer` (T-048) | (this) | D-110 |
| 0092 | 2026-10-08 | Byte-exact undo for a lossless rotate (H-30) | (this) | D-108 |
| 0091 | 2026-10-08 | File work off the window thread (T-049, audit F2) | (this) | D-107 |
| 0090 | 2026-10-08 | T-030 audit: F1-F5 (F5: copy undo deleted retouched work) | (this) | D-063, D-019 |
| 0089 | 2026-10-08 | `--no-gpu`: blik on the CPU, no VRAM (T-019) | (this) | D-106 |
| 0088 | 2026-10-07 | S10 PASS: blik on lavapipe = `--no-gpu` (VRAM 0); GL finding | (this) | D-047, D-106 |
| 0087 | 2026-10-07 | `--srgb`: wide-gamut photos converted to sRGB (T-041) | (this) | D-105 |
| 0086 | 2026-10-07 | S13 PASS: moxcms converts profiles to sRGB like lcms2 | (this) | D-105 |
| 0085 | 2026-10-07 | Makefile -> justfile (T-023) | (this) | D-104 |
| 0084 | 2026-10-07 | JPEG XL: view .jxl, `blik recompress` JPEG <-> JPEG XL (T-040) | (this) | D-100 |
| 0083 | 2026-10-07 | Contact sheet themes: light, dark, print, custom colours (T-047) | (this) | D-099 |
| 0082 | 2026-10-07 | Animated WebP output: GIFs keep their animation (T-043) | (this) | D-098 |
| 0081 | 2026-10-07 | `blik sheet`: contact sheets with names (T-037) | (this) | D-097 |
| 0080 | 2026-10-07 | `blik pack`: a folder as one CBZ or PDF (T-036) | (this) | D-095 |
| 0079 | 2026-10-07 | `blik optimize`: same pixels, fewer bytes (T-038) | (this) | D-094 |
| 0078 | 2026-10-07 | Bulk rotate / flip over the marked images, one prompt, one undo (T-046) | (this) | D-091 |
| 0077 | 2026-10-07 | `blik dupes`: exact and near-duplicate images (T-035) | (this) | D-092 |
| 0076 | 2026-10-07 | Spike S11 PASS: burst grouping on drone frames (T-026) | (this) | D-090, D-091 |
| 0075 | 2026-10-07 | Open with: hand the image to an editor, reload on save (T-021) | (this) | D-089 |
| 0074 | 2026-10-07 | Resume: bare `blik` reopens where you were (T-012) | (this) | D-088 |
| 0073 | 2026-10-07 | Bulk rotate over marks: how other tools handle unaligned JPEGs (T-005) | (this) | D-043 |
| 0072 | 2026-10-07 | Leaner builds: two free trims, one `avif-out` feature | (this) | D-087 |
| 0071 | 2026-10-07 | What each piece of blik weighs (T-025) | (this) | D-086 |
| 0070 | 2026-10-07 | ctrl+c copies the picture, ctrl+shift+c its path | (this) | D-081, T-008 |
| 0069 | 2026-10-07 | F11 fullscreen; drop to open (X11 only) | (this) | D-082, D-084 |
| 0068 | 2026-10-07 | A checkerboard behind transparency; `n` for sharp pixels | (this) | D-082, D-083 |
| 0067 | 2026-10-07 | `blik fixext` and `blik rawsplit` | (this) | D-085, T-034 |
| 0066 | 2026-10-07 | XMP into PNG and WebP; previews are not lost metadata | (this) | T-044 |
| 0065 | 2026-10-07 | The file's bytes choose the decoder | (this) | T-014 |
| 0064 | 2026-10-07 | `?`: the key help overlay | (this) | D-080, T-028 |
| 0063 | 2026-10-07 | shift+alt+s: shrink to a typed size | (this) | D-079, T-042 |
| 0062 | 2026-10-07 | `[edit] crop_aspect_ratios` | (this) | D-078, T-004 |
| 0061 | 2026-10-07 | The viewer says when a JPEG is damaged | (this) | D-077, T-045 |
| 0060 | 2026-10-07 | `blik check`: trust the camera's MPF index | (this) | D-077 |
| 0059 | 2026-10-07 | `blik check`: camera previews behind padding are normal | (this) | D-077 |
| 0058 | 2026-10-07 | `blik check` and `blik stats` | (this) | D-076, D-077 |
| 0057 | 2026-10-07 | S12 decoder strictness: FAIL on WebP / AVIF | (this) | S12, D-076 |
| 0056 | 2026-10-07 | `blik strip` and `blik orient` | (this) | D-075 |
| 0055 | 2026-10-07 | `blik rename`, `blik datefolders` and `blik undo` | (this) | D-074 |
| 0054 | 2026-10-07 | Lossy WebP through the system libwebp | (this) | D-072 |
| 0053 | 2026-10-07 | Package build time: where the two minutes go | (this) | D-071 |
| 0052 | 2026-10-07 | alt+s / alt+x: shrink and convert from the viewer and grid | (this) | D-070 |
| 0051 | 2026-10-07 | llm_vibecoding_standard 2.5.3 -> 2.6.0 | (this) | - |
| 0050 | 2026-10-07 | `blik shrink` and `blik convert`: the first batch commands | (this) | D-064, D-067, D-069 |
| 0049 | 2026-10-07 | The batch cut list ruled: v0.7.0 set, nothing cut, organize in place | (this), 8414e05 | D-064..D-068 |
| 0048 | 2026-10-07 | v0.6.4 tagged; namcap only when packaging changes; audit gates v1.0 | (this), tag v0.6.4 | D-062, D-063 |
| 0047 | 2026-10-07 | Undo history and redo: `u` walks back, `U` comes forward | (this) | D-061 |
| 0046 | 2026-10-07 | Owner rulings: build tiers (O-15), `?` key help, 0.6.2 feedback | (this) | D-059, D-060 |
| 0045 | 2026-10-07 | Undo after Delete froze blik: cull restores by trash id | (this) | D-053 |
| 0044 | 2026-10-06 | Companions are a config list; JSON sidecars travel with their image | (this) | D-056 |
| 0043 | 2026-10-06 | Edit undo: `u` brings back what a crop or re-encode replaced | (this) | D-048, D-053 |
| 0042 | 2026-10-06 | Owner rulings: edit-undo details, v0.7 scope, companions, extras, burst | (this) | D-053..D-058 |
| 0041 | 2026-10-06 | llm_vibecoding_standard 2.2.0 -> 2.5.3 (risk Blocks, compact instructions) | (this) | - |
| 0040 | 2026-10-06 | 0.6.1: HEIF/AVIF fix released, packaging per /pkgbuild | (this) | D-052 |
| 0039 | 2026-10-06 | The interpreter is `python` everywhere | (this) | - |
| 0038 | 2026-10-06 | T-001: every HEIF/AVIF refused since v0.4.2, plane guard fixed | (this) | D-051, D-004 |
| 0037 | 2026-10-06 | v0.6.0 quick bench (H-2) + image-matrix task | (this) | D-049 |
| 0036 | 2026-10-06 | llm_vibecoding_standard 2.1.0 -> 2.2.0 (vendored eframe skipped) | (this) | D-050 |
| 0035 | 2026-10-06 | v0.6.0 tagged + owner rulings (undo, no-gpu, open-with, bench) | (this), tag v0.6.0 | D-046..D-049 |
| 0034 | 2026-10-06 | llm_vibecoding_standard 1.3.0 -> 2.1.0 (docs-check, self-test) | (this) | D-045 |
| 0033 | 2026-10-06 | llm_vibecoding_standard v1.3.0 adoption | 6582152..(this) | D-044, D-007 |
| 0032 | 2026-10-01 | v0.6 crop write-back (alt+c rubber-band, lossless MCU-snap) | (this) | 5, O-6 |
| 0031 | 2026-10-01 | S9 crop_transform spike PASS (crop is dest-space; doc wrong) | (this) | 5, 6, O-6 |
| 0030 | 2026-09-22 | lossy JPEG fallback (warn+confirm) + unbound-key feedback | (this) | 5, O-6 |
| 0029 | 2026-09-16 | v0.6 slice A: rotate/flip write-back (alt+r/h/v, [edit]) | (this) | 4, 5, O-6 |
| 0028 | 2026-09-16 | S8 edit_writeback spike PASS (lossless rotate/flip on disk) | (this) | 5, 6, O-6 |
| 0027 | 2026-09-01 | v0.5.1: recursive open (-r, [view] recursive, tree shift+Enter) + [colors] | (this) | 4, 5 |
| 0026 | 2026-09-01 | v0.5 extras: natural sort default, recent folders, companion files | 4003f3e,d564aa5,4239960 | 5 |
| 0025 | 2026-09-01 | v0.5 folder tree: model, folder switching, panel, runtime targets, new folder, drag-and-drop | 8f1e2c5,3020484,b7aa971,0256a08,1702783,2a616a0 | 5, 6, O-12 |
| 0024 | 2026-09-01 | v0.4.2 perf core: --verbose stamps (t_app_new / decode / scale / upload) + bench rows; then cache_mb, decode-to-fit, --quick preset, decode-crate spike | (this) | 5, O-8, O-13, O-14 |
| 0023 | 2026-08-29 | research re-check done properly (11 new files, corpus unfrozen + re-verified) + the first measured BENCHMARKS (bench/ harness, 7 viewers) + the v1.0 re-slice (v0.8 perf debts, v0.9 compare/color/JXL/RAW preview) | 24da4a5,a1cc89c,ff13089,6426ab6,648bcd4,4315d80,0b8bb9f,f3fa203,0b37f3c,b2636a8,(this) | 2, 5, 6, 7, 10, O-13, O-14 |
| 0022 | 2026-08-28 | 0021 ledger guards + S6 tree-panel spike (PASS) + research-gap audit + the owner's v1.0 definition | 68f3585,bd02dda,(this) | 2, 5, 6, 7, O-12 |
| 0021 | 2026-08-28 | v0.4.1 mouse support + review hardening: cull undo safety, config typo warnings, CLI usage errors, overlay correctness, doc-rot sweep | eb6ab19,72bfff2,36d1a3c,21c2695,(this) | 1, 5, 8(R-8), O-3 |
| 0020 | 2026-08-28 | v0.4 viewer polish: zoom-to-cursor + cull arm-lock + sort + slideshow + gif frame-step + configurable info | 18f39ef,d4a5c51,5547a9a,e49bc6a,2151bbc,5beade0,(this) | 5, O-1, O-12 |
| 0019 | 2026-08-28 | v0.3 grid overview: virtualized thumbnails + keyboard nav + cull-from-grid + configurable pool | 9413549,746f5fd,7def0df,788fa8d,98516b1,5ef998d,(this) | 5, 6(S1), R-3/S5, O-4, D-010 |
| 0018 | 2026-08-28 | v0.2 cull: keystroke sort/trash/move + marks + single-level undo | 6b0bf1f,2eb02f7,305d881,(this) | 5, 8(R-8), O-12, D-010 |
| 0017 | 2026-08-27 | fixes: static webp decode + huge-image GPU-texture crash (downscale) | (this) | 4, 5, O-8 |
| 0016 | 2026-08-27 | CLI file handling (mpv-style multi-arg, --single, --verbose) + info overlay | (this) | 4, 5 |
| 0015 | 2026-08-27 | Arch packaging (dist/ + PKGBUILD) + XDG config (init, config.toml.new) | (this) | (packaging) |
| 0014 | 2026-08-27 | v0.1.x Phase C: animated GIF/WebP playback | (this) | 5, D-010 |
| 0013 | 2026-08-27 | v0.1.x Phase B: static S3-lite formats (SVG/HEIF/AVIF) | (this) | D-004, 6 |
| 0012 | 2026-08-27 | v0.1.x Phase A: view rotate + fixed-scale modes | (this) | 5, D-010 |
| 0011 | 2026-08-27 | input architecture: command indirection + TOML keymap (O-1) | (this) | 5, O-1 |
| 0010 | 2026-08-27 | v0.1 GUI validation (idle/occluded 0%, screenshot render/nav/orientation) | (this) | 5,6 |
| 0009 | 2026-08-27 | v0.1 walking skeleton (integrated riffle loop) | (this) | 4,5,6 |
| 0008 | 2026-08-27 | a media library organizer use-case; O-2/O-3 resolved; G'MIC example | (this) | 4,7,10,11,12 |
| 0007 | 2026-08-27 | extensibility + keymap/palette + roadmap milestones | (this) | 12, O-1, O-9/10 |
| 0006 | 2026-08-27 | organizer sweep + market-gap synthesis | (this) | 2,4,5,7,10,11 |
| 0005 | 2026-08-27 | viewer sweep finish (qView/pqiv/nomacs/shufti) | (this) | 4,5,7,10,11 |
| 0004 | 2026-08-27 | viewer research batch (imv/nsxiv/feh/vimiv) | (this) | 5,7,10,11 |
| 0003 | 2026-08-26 | S1 egui path + D-005 verdict | (this) | D-005, 6, 10 |
| 0002 | 2026-08-26 | S1 GUI hot-path (softbuffer + rig) | (this) | D-005, 6 |
| 0001 | 2026-08-26 | swayimg research         | (this)  | 5,6,7,8,10  |
| 0000 | 2026-08-27 | spike-phase recap        | (this)  | 4,5,6       |
