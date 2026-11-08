# 0267 - View tiles: a tile that is a whole blik view (T-208)

- **Date:** 2026-11-08
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-260 (this change), D-226 (the mpv tiles, kept beside), D-227 (a socket per
  tile), D-179 (videos on glow)
- **Done when:** (agreed with the plan, 2026-11-08) a view tile holds its list and plays a mixed
  list's clip; keys reach the focused view only (Right, Shift+Enter / F8 grid, w collage); its
  slideshow runs; `focused` and the sound follow Tab; each view draws in its own cell only; Esc
  closes nothing, q closes a view and its helper exits 0; frames keep their pace while a view
  plays; the memory of four views against one window filed as a B-n; `just test`

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner tried a media library organizer's one-window mode and found that a tile was not blik: "this is all wrong,
why blik-one-window has no features of blik and it's just multilble libmpv players merged in
one window?" That was the design of D-226: a tile was a bare libmpv player with its own list,
and a picture in it showed the way mpv shows pictures. a media library organizer sent picture lists there without
saying what a tile lacks (a media library organizer's own postmortem).

Now a tile can be a whole blik view. `blik --tile-into=WINDOW --tile-view
--input-ipc-server=OWN FILE ...` asks the tiles window for one. Inside it the pictures are in
blik's viewer, with zoom, the strip, the grid, marks, the collage and the slideshow, and the
list's videos play in blik's own libmpv core, as in a blik window. Its socket OWN is that view's
own blik socket, so a media library organizer drives it exactly as it drives a blik window today. The mpv tiles stay
for video-only lists; the owner wants blik views on those tried later.

## Concepts explained
- **One blik, many views.** blik's whole state (the list, the decoded pictures, the grid's
  thumbnails, the video core, the socket) lives in one Rust struct, `App`. Until now there was
  one `App` per window. A view tile is simply another `App` held by the tile, built from the
  window's config and keys. Nothing was copied: the tile runs the same code as the window, so
  every feature comes along, and a fix to the viewer fixes both.
- **A view draws into a rectangle.** egui, the toolkit, lays out everything inside a "Ui", a
  region of the window. The window's own `App` gets the whole window's Ui; a view tile's `App`
  gets a child Ui the size of its cell, clipped, so nothing it draws spills into the next tile
  (the headless check reads the pixels: both cells lit, the margin between black). egui keeps
  per-widget memory under ids; each view's ids carry its tile number, so two views' grids
  scroll independently and their prompts never mix.
- **What only a window has.** A few things belong to the window, not to a view: the title, the
  close button, files dropped on the window, the menu bar and toolbar, the tree panel. Each such
  place in the code now asks "am I the window?" (the `Host` field). A view's quit closes its
  tile, never the window.
- **One keyboard, read once.** The window reads the keys. The tiles' own keys (Tab, alt+arrows,
  q, Esc, ...) act on the tiles; every other key is handed to the focused view, which runs it
  through its own key table as a blik window would. When a view has a prompt or its help open,
  it gets every key, so Esc closes its help, not something else.
- **The video frame comes first.** libmpv draws a video's frame into a texture before the
  window paints anything; that needs eframe's frame handle, which the window has at the top of
  its frame. So the tiles window asks each view to render its video there, and later asks it to
  draw itself into its cell.

## Key files walked
- `crates/blik/src/main.rs`: `Host`, `ViewSeed`, `App::new` split into the seed and `App::build`,
  `frame_ui` (the old `ui` body) with its "am I the window" guards, `view_close`, `owns_keys`,
  `tile_mute`, `ui_id`.
- `crates/blik/src/video_tiles.rs`: a `Tile`'s `view`, `new_view`, the views in `tiles_frame`,
  `tiles_content`, `tiles_key`, `tiles_views_logic`.
- `crates/blik-core/src/ipc.rs`: `TileFlags::view` (`--view`); `crates/blik/src/ipc.rs`:
  `focused` per view.
- `scripts/video-test.py`: the `viewtile` part (12 checks) and `viewmem` (B-67, by name).

## Measured
- `PARTS=viewtile just video-test` 11/11 on the headless rig at the commit, 12/12 on the
  0.6.74 package (cd0448f added the `view-tile` word to `--version`, which the commit had
  missed, and its check):
  - three views (pictures, a clip with a picture, two pictures with a 1 s duration);
  - the clip plays; both cells are lit and the margin is black;
  - `focused` and the clip's mute follow Tab;
  - while a view plays its clip, the window's 122 frame gaps are at most 17.1 ms (95 % at or
    under 17.0 ms; the check's bar is 33 ms);
  - Right moves only the focused view;
  - Shift+Enter opens the grid and F8 closes it;
  - `w` toggles `blik-collage`;
  - the 1 s slideshow moves on;
  - Esc closes nothing;
  - q closes the view and its helper exits 0.
- `PARTS=tiles,tilesock` 53/53 (the mpv tiles unchanged).
- B-67: one window on ten CC0 photos 206 MB; four view tiles on the same ten each 208 / 212 MB
  (1.01x, 1.03x), plus 50 MB for the four helpers; 0.0 % CPU at rest both ways.
- `just test`, `just test-minimal`, clippy both ways clean, `just fmt-check`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** every window-wide place in `App` is found (title, close, drops, bars, tree,
  fullscreen, the first frame's size, egui ids). **Would break if:** a feature reads the
  window's size or input directly (`ctx.content_rect`, `ctx.input`) where a view needs its
  own; it would then act on the whole window from inside a tile. Found by grep (14 input
  reads, 3 window sizes); the release runs every suite. **DESIGN bet:** D-260.
- **Assumed:** the window's other features are unchanged, since the window is a view with the
  host "window". **Would break if:** a guard was put on the wrong side; the suites on the
  package (all of them for this release) show it.
- **Assumed:** a view's changed targets need no save prompt. **Would break if:** someone sets
  cull targets inside a view tile and expects them kept; they last until the tile closes.
- **Assumed:** a view tile's `blik-tiles-layout` need not reach the window. **Would break if:**
  a media library organizer sets the layout on a view tile's socket as it does on an mpv tile's; it then sets it on
  the window's socket.
- **Assumed:** memory scales by cell, not by view (B-67, four views). **Would break if:** nine
  views each open the grid (nine thumbnail pools) or show 100 MP pictures; not measured.

## The owner's test (H-112, 2026-11-08)
blik 0.6.74 installed (sha256 eff21d2c..., the package's), h112.sh run.
- **By eye:** "zoom and Esc: yes", "view tiles: yes".
- **The clip:** "the a-b.clip didn't play properly, only few rectangles were visible": the
  CC0 AV1 aerial in view tile 2 showed a few lit rectangles, the rest black. Reproduced headless
  with a window beside the tiles window (the owner ran h112 from a terminal, which halves the
  tiles window and stacks the tiles); the owner, on the shot: "yes that is what I saw". The
  view's first renders came at the window's size, its cell not yet known, and libmpv drew
  broken frames after. Fixed: a view tile renders no video until its area is known (POSTMORTEM
  2026-11-08). `viewtile` gains a check with a window beside: 0.6.74 FAILs it (3-5 % of the
  cell lit), the fix PASSes it (100 %); viewtile 13/13, tiles and tilesock unchanged (66/66).
- **The counts:** collage off 0: the owner's `w` opened the collage and a Tab followed, so the
  collage was left another way. The count wanted one route again (POSTMORTEM, h111): h113
  counts the collage opening only.
- 0.6.74 is never tagged; 0.6.75 carries the fix (H-113). On the 0.6.75 package
  (sha256 8a32bcd5...): `VIDEO=1 just installed-test` chrome 33/33, dialog 31/31, video 265/265
  (312 s, over D-231's 5 minutes), ipc 266/266; h113's route replayed headless with a window
  beside 7/7 (the clip 100 % lit before and after its grid).

## The owner's test (H-113, 2026-11-08)
blik 0.6.75 installed (sha256 8a32bcd5..., the package's), h113.sh run from a terminal beside
the window. "H-113 great success!!": zoom and Esc yes, "clip whole: yes", "view tiles: yes",
no notes. The script's CHECK FAIL was false (grid on 1: the owner opened the grid in one tile;
POSTMORTEM 2026-11-08, the count rule fixed in CLAUDE.md). v0.6.75 tagged on c1c1f4a.

## How to verify
- `PARTS=viewtile just video-test`; `PARTS=viewmem just video-test` for B-67.
- By hand: `blik --tiles --input-ipc-server=/tmp/w.sock &`, then `blik --tile-into=/tmp/w.sock
  --tile-view bench/images/public-camera/cc0-camera-0*.jpg`, and a second with a clip.

## Report to a media library organizer
a media library organizer round 0342 applied (items 1-3; item 4 is T-209, the owner's ruling first) and answered in
`../a media library organizer/image_viewer_organizator_handoff.md` (2026-11-08): the three feature words to gate on,
how to open a view tile and drive its socket, how blik built it step by step (for a media library organizer to
mirror), and the limits that may meet a media library organizer's binds (a `keybind` of a tiles key on a view's socket
never fires; `blik-tiles-layout` goes to the window's socket; a view takes the tiles window's
key set and config, from the helper that started it).
