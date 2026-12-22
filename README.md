# blik

A fast culling viewer for pictures and videos, keyboard-driven, for Linux/Wayland (D-181).

blik opens a picture instantly, lets you riffle through a folder (next/previous,
lazy-loaded), gives a grid overview of a directory, does structural quick-edits (crop,
rotate, resize, flip, convert), and culls by moving files into target folders with a
keypress. It is deliberately NOT a raster editor (that is GIMP/Krita) and NOT a
photo-management DAM.

Status: v0.6.4 released (rotate / flip / crop write-back, undo history + redo); v0.7 (CLI
batch) next. A fast viewer exists - background-prefetch riffle, zoom (cursor-anchored) / pan
/ rotate, fixed-scale modes, EXIF orientation, animated gif/webp with frame-step, SVG, JPEG XL
(plus optional HEIF/AVIF), camera RAWs by their embedded preview (CR2, CR3, NEF, ARW, RW2,
ORF, RAF, PEF, DNG; a RAW beside its JPEG stays that JPEG's companion), colour management
(an embedded profile converted to sRGB, `[view] colour_management`) - alongside keystroke
CULL (trash / move / copy into target bins, marks + batch + a session undo / redo history
that never overwrites a file, with a lock
against accidental moves) and a virtualized thumbnail GRID overview (Enter toggles it;
keyboard + mouse cursor nav, cull from the grid; + / - and ctrl+wheel size its cells,
`[grid] cell` sets the start), plus a folder tree, a collage (several
pictures to a page, four layouts; up to six of its videos play in their cells), a slideshow
(pages, shuffle, fade, a progress line), folder sort options, and a configurable info
overlay. Videos in a folder are part of the same list: they
play in blik's window through libmpv (the core of mpv), with mpv's keys, mouse, on-screen
controller and config (`~/.config/blik/mpv/`), while blik keeps its file keys (`< >` previous /
next file on pictures and videos alike, Delete, the cull digits, Ctrl+M mark, w the collage); a
video's end
goes on to the next file (`[video] at_end = "stay"` holds it), Left held a second at its start
goes back, and the grid shows a frame of each video; a build without the `video` feature lists
none. On a video, alt+x opens the video tools (ffmpeg): cut mpv's A-B range fast (from the
keyframe before A, no re-encode) or exact, save it as an animated WebP or GIF, turn the
rotation flag, MKV <-> MP4, a copy without sound, a contact sheet of 16 frames; each writes a
new file beside the video, never over one, with its progress on the status line, and u
trashes it. Several videos play side by side in one window as tiles (`blik --tiles FILES`, or
shift+w on the marked videos, else the videos from the cursor on): each tile is its own mpv
with its own list (more files are dealt over `[video] tiles` = 6 tiles), laid out at each
video's shape in a grid, `centre` (tile 2 big in the middle) or `best` (the biggest smallest
tile; `--tiles=LAYOUT`, alt+l cycles them); Tab / shift+Tab and alt+arrows move the focus,
every other key goes to the focused tile's mpv, a double click fills the window with a tile, q
closes one, Esc never quits the tiles window (it returns a filled tile to its cell, else leaves
fullscreen), a `--tile-view` tile is a whole blik view (viewer, grid, collage, slideshow, its
videos in blik's core; `PARTS=viewtile just video-test`), and `[video] tile_sound` (or
`--tile-sound=all|focused` for one window) plays the focused tile's sound (the default) or all
of them; `PARTS=tiles just video-test` checks it headless. Every tile counts as windowed, so its
progress lines show in a fullscreen window, and mpv's f on a tile toggles the window. The focus
outline sits outside the tile, and `[video] tile_outline_secs` hides it after a while (0, the
default, keeps it). A tile the pointer leaves hides uosc's bars (`PARTS=tilefs,tileleave just
video-test`). A bar of its own at the window's bottom (`[video] tiles_bar = top|left|right|off`
moves it) holds the layouts, pause / play every tile (alt+p), the sound on every tile or the
focused one (alt+a), the focused tile larger / smaller, fullscreen (`PARTS=tilebar just
video-test`) and the reorder mode (alt+o: click the tiles in their new order, a right click undoes,
Esc cancels; `PARTS=tilereorder`); each tile shows its own buttons top-right while the
pointer moves over it (previous / pause / next, info, sound, maximize, close, the grid on a
view tile; `PARTS=tilebuttons`); a controller adds its own buttons to the bar and the rows
(`["blik", "button_add", ID, PLACE, ICON, LABEL, MESSAGE]`, a click comes back as mpv's
`client-message`; `slow` makes a button ring until the controller's `button_done ID TEXT`
answer shows on a plate, `button_state ID lit` lights it) and reads or sets the tiles' order
as `blik-tiles-order` (`PARTS=tilectl`); a held tile button turns amber; clip screens keep
their own transport and show none. `[video] tile_ui = "blik"` (the default) starts the
tiles' cores with no osc and no scripts and draws blik's own strip along a tile's bottom with
its row: previous, back, pause, forward, next, a band (click or drag to seek, the elapsed and
remaining time, the time under the pointer) and the sound, whose click mutes the tile you
hear or gives the sound to another and whose slider rises under the pointer; the top row
keeps info, maximize, close and the controller's buttons (`PARTS=t369`); "uosc" keeps the
cores' scripts and blik's row at the top-right. A `--tile-into` helper run with `--verbose` prints its
tile's `blik: shown` line at each item's first frame. A controller adds
tiles one by one with
`blik --tile-into=WINDOW_SOCKET --input-ipc-server=TILE_SOCKET`: the tiles window starts when
none answers, each tile answers its own socket as one mpv would, and the command ends when its
tile closes (`PARTS=tilesock just video-test`); `blik-tiles-layout` on any of the sockets sets
the layout. Each tile keeps its helper's own `--http-header-fields` and
`--image-display-duration` (`PARTS=tilehttp just video-test`). `--log-file=PATH` writes
libmpv's own log of the video core (the window's tiles at PATH-tileN, a helper's tile at its
own path; `PARTS=logfile just video-test`); each core has its own thumbfast names, so tiles
never share a thumbnail file (`PARTS=thumbnames`). Screens of labelled clips (ffmpegger's CRF
compare): `blik --clip-screens FILE` (or a controller's `loadlist FILE clip-screens`) reads one
clip a line, `PATH<TAB>LABEL`, a blank line between screens, 2 to `[video] tiles` clips a
screen, the first the reference; a wrong line is refused by its number before a window opens.
One screen at a time plays as tiles in `best`, each label on a plate at the tile's top left
(the reference's `REF`); PageDown / PageUp show the next / previous screen, and
`blik-clip-screen` on the socket reads or sets it (`PARTS=clipscreens just video-test`).
All keys are a TOML-configurable command map;
the mouse is optional: `[ui] chrome` adds a menu bar, an icon toolbar or both (the first start
asks once; F10 shows the menu bar anywhere). File > Open (ctrl+o), Open folder (ctrl+shift+o,
with its subfolders unless `[view] open_folder_recursive = false`, refusing more than
`[advanced] open_folder_limit` pictures) and Save a copy as (ctrl+s) use an in-app file
picker that opens with its path line ready to type. See DESIGN.md for scope and decisions,
ROADMAP.md for order, TASKS.md for open work, HANDOFF.md to get oriented. BENCHMARKS.md has the measured numbers against
six other viewers (blik 0.4.1 opens slowest and uses the most memory; it ties for fastest
next-image) - no sugar, raw CSV + charts in bench/.

## Build / run
- `cargo build --release`, then `blik <file...|dir>`: one file riffles its folder positioned
  at it (the named file always opens, whatever its extension - the decoder sniffs the
  bytes), several files are a playlist (mpv-style), a directory opens its images (`-r` /
  `--recursive`: its subfolders too, own images first; `[view] recursive` makes that the
  default; a directory among several arguments expands in place). `--single` opens just one
  file (no folder scan); `--grid` starts in the thumbnail grid; `--verbose` prints what it
  opened plus a first-paint timestamp (the benchmark probe is validated against it);
  `--help` lists every flag. `--no-gpu` (or `[perf] gpu = false`) draws on the CPU through
  Mesa's lavapipe (package `vulkan-swrast`) and takes no graphics-card memory: riffling stays
  fast, zooming costs CPU. Unknown flags and bad arguments are usage errors. Bare `blik`
  reopens the last folder at the last image; a folder (on the command line or from the tree)
  returns to the image you last had there (`[session] resume = false` turns this off).
- Compare two pictures (`d`, as `vim -d`): the shown picture becomes the reference (right,
  or below), the active pane shows the next one and riffles past it. Zoom and pan are
  linked (same region; `z` same pixel scale; `shift+d` unlinks), the cull keys act on the
  active picture only (Delete the loser, the next one slides in), `x` swaps the panes,
  `shift+x` makes the active one the reference, hold `b` to flash the reference in its
  place, `v` flips side by side / stacked, `d` or Esc closes. `a` holds the active picture
  as one more pane (up to four: three in a row, four as 2x2), `shift+a` drops the active
  pane, `ctrl+tab` makes the next pane the active one. A strip under each pane shows
  name, pixels, bytes and the date taken, the larger copy lit. Two marked pictures open as
  the pair. `blik --compare-pairs A1 B1 A2 B2 ...` (or a controller's `loadlist PATH
  compare-pairs`) opens a list as pairs: A1 the reference, B1 the active pane, and next / prev
  move both panes to the next pair (a source frame and its copy, pair after pair). Keys under
  `[keys.compare]`; `just compare-test` checks it headless.
- a media library organizer (or any script) drives blik like mpv: `blik --input-ipc-server=SOCK` opens a socket
  that speaks mpv's JSON protocol (`loadlist`, `loadfile`, `playlist-next`, `set_property` /
  `get_property` / `observe_property` on playlist-pos, pause, image-display-duration,
  force-media-title, loop-file; `keybind` with `script-message` coming back as a
  `client-message`; `show-text`, `osd-overlay`; `quit`; `blik COMMAND` for blik's own
  commands). With nothing named, blik starts empty and waits. The socket is owner-only and
  gone after quit. `--image-display-duration=SECS|inf` is mpv's slideshow. `--keys=mpv`
  gives mpv's keys where they show on a picture (`>` `<` Enter, f fullscreen, Esc leaves it and
  never quits, Space pause, Alt+arrows pan, Alt++ / Alt+- zoom, Alt+Backspace fit, F8 or
  Shift+Enter grid, on a video too, Delete does nothing); blik's own keys stay on the rest
  (D-154), and Shift+Enter is the grid with them too (D-259). With `--keys=mpv` a right click
  pauses (a video or a tile: mpv 0.41's `cycle pause`; a picture: the slideshow) and a middle
  click on a picture is the previous file (D-337). `blik
  https://HOST/a.jpg` (or `http://`; several URLs and files form one list,
  `--http-header-fields='Name: value'` sends a login header) shows pictures held in memory and
  never written to disk; they are view-only. https checks the server against the system's
  certificates; `[http] max_mb` (200) caps a picture and `[plugins] http = false` turns URLs
  off. `just ipc-test` and `just url-test` check it all in a private headless sway.
- `blik BOOK.cbz` (also `.cbr`, `.cbt`, `.cb7`; the format is read from the content, so a zip
  named `.cbr` opens) shows a comic archive's pictures in natural order, one page at a time,
  and as thumbnails in the grid (Enter). Pages are read from the book into memory, never
  unpacked to disk, and are view-only: the cull keys, Delete, rotate, crop and the file tools
  refuse with a line. An encrypted or damaged book is refused at the start. In a folder, each
  book sits in the list beside the pictures, shown by its first page with a small book icon and
  its page count in the corner: Enter opens it (Open,
  ctrl+o, too), alt+Up goes back to the folder at the book (the opened book's line and Go > Leave
  the comic book name the key), and the cull keys, Delete and undo
  move the book file like a picture. `b` shows two-page spreads for the session, in a book or a
  folder (two portrait pages side by side; the cover, a landscape page and the last page alone;
  `shift+b` shifts the pairing by a page; a pair refuses the cull keys). A book whose
  ComicInfo.xml says Manga = Yes reads right to left (Left goes on, a spread's first page on the
  right); `alt+b` flips the order (View > Pages lists the three). It needs the system
  libarchive, opened at the first book (the `comics` feature).
- `cargo build --release --features heif,libwebp` adds HEIC/AVIF decoding (the system
  `libheif`) and lossy WebP output (the system `libwebp`); the default build has lossless
  JPEG edits (libjpeg-turbo), AVIF output (`avif-out`), JPEG XL viewing (`jxl`, the system libjxl),
  the IPC socket (`ipc`), http:// pictures (`http`) and the toolbar's icons (`chrome-icons`,
  the Phosphor font; words without it);
  `--no-default-features` is the minimal pure-Rust build. `blik --version` names the
  features a build has. JPEG XL goes through blik's own module `libblik_jxl.so` (in
  /usr/lib/blik, or beside a dev build's binary; `cargo build --release -p blik-jxl` builds
  it), opened at the first JPEG XL, so blik itself links no libjxl: when a libjxl upgrade
  moves its library, JPEG XL pictures say "JPEG XL paused: ... (a blik rebuild brings it
  back)" and `--version` adds `jxl-paused`, while everything else runs. Plugins that act on
  their own switch off in the config: `[plugins]
  http = false`, `[plugins] ipc = false`; `[ipc] server = "auto"` opens a control socket on
  every start (`$XDG_RUNTIME_DIR/blik/blik-<pid>.sock`).

  | `dist/PKGBUILD` `_preset=` | features | needs besides the toolkit |
  |---|---|---|
  | `all` (the default) | turbo avif-out heif libwebp png-squeeze jxl ipc http chrome-icons wasm video comics | libjpeg-turbo, libheif, libwebp, libdeflate, libjxl, mpv, libarchive |
  | `default` | cargo's default: all but heif, libwebp and wasm | libjpeg-turbo, libdeflate, libjxl, mpv, libarchive |
  | `minimal` | none: the pure-Rust viewer | nothing |

  `_features=(...)` lists features exactly and overrides the preset.
- Batch (v0.7, headless, no window): `blik shrink -o DIR INPUT...` writes smaller copies
  (long edge 2048 px, JPEG quality 85 by default; `--size`, `--fill WxH`, `--max-size 500K`,
  `--quality`, `--to jpeg|png|webp|avif`; webp is lossy at quality 80, `--lossless` for
  screenshots and graphics), `blik convert -o DIR --to FMT INPUT...` other-format copies.
  INPUT = files and folders (`-r` keeps subfolders, mirrored under DIR). Sources are only
  read, nothing in DIR is ever replaced (`name (1).jpg`), photos come out upright, and EXIF
  / ICC / XMP travel as far as the format allows (the summary counts what could not; `-v`
  names the files). Animated images are skipped unless `--first-frame`, except `convert --to
  webp`, which keeps the whole animation (every frame and its delay). `--srgb` converts a
  picture with an embedded colour profile (Adobe RGB, Display P3) to sRGB and drops the
  profile, so it looks right where profiles are ignored. In the viewer or
  grid, alt+s shrinks (shift+alt+s asks for the size) and alt+x converts (j jpeg, p png, w
  webp, W lossless webp, a avif; Esc cancels) the marked images, else the shown one, into an
  `export/` subfolder (`[batch] export_dir`); `u` deletes those copies again (an edited one
  is kept), shift+u redoes. `blik shrink --help` lists every flag; `[batch]` in the config
  sets the defaults.
- Organize (v0.7, in place): `blik rename INPUT...` names images by capture date
  (`20261007_143205_P1260112.jpg`), `blik datefolders INPUT...` moves them into
  `2026/2026-10-07/` inside the folder (`--to ROOT` elsewhere). Without `--apply` both only
  print the plan; nothing is ever replaced, sidecars travel along, files without a capture
  date are skipped (`--mtime-fallback`), and every `--apply` writes an undo log that `blik
  undo` reverses. `[organize]` sets the patterns. `blik fixext` renames files whose bytes
  are another format (`photo.jpg` that is a PNG -> `photo.png`); `blik rawsplit` moves the
  RAW half of RAW+JPEG pairs into a `RAW/` subfolder - both dry run unless `--apply`.
- Clean copies (v0.7): `blik strip -o DIR INPUT...` removes all metadata but the colour
  profile (JPEG, PNG, WebP; the picture is not re-encoded), `--gps-only` just the position.
  `blik orient -o DIR INPUT...` turns photos upright by their EXIF tag (JPEG losslessly; a
  JPEG that cannot turn losslessly is skipped unless `--allow-lossy`). `blik optimize -o DIR
  INPUT...` writes the same pixels in fewer bytes: JPEG re-coded by libjpeg-turbo
  (`--progressive` too), PNG recompressed by oxipng (`--level`), all metadata kept; a file that
  would not shrink is copied as it is. `blik pack --cbz | --pdf -o DIR INPUT...` packs each
  folder's images into one comic archive or PDF, pages in natural order; JPEG pages go into
  the PDF without re-encoding. `blik sheet -o DIR INPUT...` draws contact sheets: each
  folder's photos as a grid of thumbnails with their names, one JPEG per page; `--theme dark |
  light | print` (or `--background R,G,B`) sets its colours; a video given as INPUT gets a
  sheet of 16 frames labelled with their times (`--every SECONDS`: one frame every so many
  seconds). `blik recompress -o DIR INPUT...`
  stores each JPEG as a JPEG XL holding its exact bytes (about 20 % smaller; needs libjxl's
  `cjxl`, and checks the round trip before writing); `--restore` gives back the identical JPEG.
- Inspect (v0.7, read-only): `blik check INPUT...` finds damaged files (cut-off copies, lost
  sectors in JPEG / PNG / GIF; for WebP / AVIF / HEIC / JPEG XL only cut-off files and broken
  headers)
  and exits 1 when any is damaged; the viewer marks a cut-off JPEG it still shows. `blik
  stats INPUT...` sums up formats, sizes, dates per day, cameras, lenses and exposure ranges
  from headers and EXIF, without file names. `blik dupes INPUT...` lists duplicate images:
  byte-identical copies, and the same picture re-encoded, resized, converted or slightly
  cropped (`--threshold`, `--json` for scripts; the fingerprint is fixed in
  docs/dhash-v1.md); it never deletes anything. All three take `--files-from FILE|-` (`-0`).
- Package it (Arch): `just build` stages `dist/` and runs makepkg, then
  `sudo pacman -U dist/blik-*.pkg.tar.zst`. Bare `just` lists the recipes.
- `blik init` writes a complete, commented default config to
  `$BLIK_CONFIG_HOME/config.toml`, else `$XDG_CONFIG_HOME/blik/config.toml`, else
  `~/.config/blik/config.toml`. Editing it is optional - blik runs on the built-in defaults
  with no config file. In the file `##` explains and `# ` is a setting at its default:
  delete those two characters to turn one on. blik reads it strictly: a misspelled key or
  table, a value of the wrong kind or a key written twice stops the start with the file, the
  line and the key (on stderr, and in a small window of its own when blik starts as a
  window); a key an older blik read only warns. When a package upgrade
  changes the shipped defaults, blik writes `config.toml.new` beside your file (never
  touching it; it remembers the shipped version in
  `$XDG_STATE_HOME/blik/config-template-id`). Deleting = XDG trash. State files blik writes
  on its own, all under `$XDG_STATE_HOME/blik/`: `config-template-id` (above),
  `targets.toml` (cull targets you set from the folder tree, written only when you choose
  "save" in the exit prompt; loaded over the config `[targets]` slot by slot), `recent.toml`
  (recently opened folders; `[tree] recent = 0` turns it off), `session.toml` (the last
  folder + image and each folder's last image; `[session] resume = false` turns it off),
  `edit-undo.toml` (the newest edit's undo record). No cache or data directory.
- The list follows its folder: a picture another program writes or moves into the open
  folder (its subfolders too when you opened it with them) joins the list in its sort place,
  and a file it deletes or moves away leaves, its mark with it; the shown picture stays
  where it is. A folder on sshfs or another FUSE mount, NFS or SMB is not watched, and the
  status line says so when it opens; `[files] watch = false` turns the watch off.
- A picture on a network mount (sshfs, NFS, SMB) opens after its whole file is read: blik
  reads the shown file, then decodes it (a 7.5 MB photo 35-49 ms over sshfs here, 1.7 ms from
  the local disk; B-89). The read starts with blik itself (`blik PHOTO`), so its first part
  overlaps blik's own start: the open came 22 ms sooner over sshfs (B-90); the rest still
  waits for the network. The next picture is read ahead as usual. The grid's first screen
  waits for its cells' files like any viewer's there (B-87).
- Keys (`?` or F1 lists every key of the current mode; `:` or ctrl+p opens the command
  palette, every command by name: type words of it (`so sh`, `rot`), Up / Down and Enter run
  one, a number goes to that picture, a piece of a file's name (any case) lists the files
  holding it after the commands, the names that start with it first, and Enter goes to one,
  Esc closes; on a video and in the tiles ctrl+p is mpv's
  menu, `:` the palette; `order_time`, `filter_rated`, `theme_black` and the other direct
  picks can be bound in `[keys]`, as can `colour_management_toggle`, `tile_sound_focused`
  and `tile_sound_all`, which change those settings for the session only, and
  `datefolders_marked`, which moves the marked into `[organize] folder_pattern` folders
  after its count line and a second Enter (u takes it back); `optimize_marked`,
  `strip_marked`, `orient_marked` and `recompress_marked` write copies of the marked into
  the export folder after a confirm line and a second Enter (u deletes them);
  `stats_report` shows `blik stats`'s report of the marked, else the list (Esc closes); `n`
  cycles the
  pixel filter, F11 fullscreen, ctrl+c copies the image and ctrl+shift+c its path, F5 reads the picture
  from the disk again, o opens
  it with another program and e with your first `[open_with]` entry; blik reloads it when
  that program saves; an entry with `copy = true`, as the shipped swappy example, edits
  `<name> (edit).<ext>` beside the original and leaves the original alone, and `copy = "png"`,
  as the shipped satty example, edits `<name> (edit).png`, since satty saves PNG only; when
  the program closes, a saved edit comes back as `<name> (edit).jpg` (the original's format)
  and the PNG is deleted, an unsaved PNG is deleted): arrows /
  hjkl /
  space / backspace navigate (held keys repeat), home / end (g / G) first / last, = / - or
  scroll zoom (scroll-zoom follows the cursor), shift+arrows pan, f fit, 0 / shift+0 cycle
  scale mode, r / shift+r rotate the view, alt+r / alt+shift+r rotate
  the FILE on disk and alt+h / alt+v flip it (also from the grid; writes exactly what you
  see - the view rotation and the EXIF orientation are baked in and the EXIF tag reset; JPEG
  losslessly, PNG re-encoded, lossy formats refused; a JPEG whose edges are not multiples of
  the 16-pixel encoding block cannot be rotated losslessly - blik warns, and a second press
  of the same key re-encodes it at `[edit] jpeg_fallback_quality` (default 95; set
  `jpeg_lossy_fallback = false` to refuse instead, never re-encoding a JPEG); with images
  marked, those keys turn all of them: blik checks each first and asks once only when some
  JPEG would re-encode (Enter all, s the lossless ones only, Esc), and `u` turns the whole
  set back; `[edit] rotate_keeps_mtime = false` if the file should get a fresh mtime;
  pressing an unbound key shows its config spelling in the status line), alt+c crop (drag a
  rubber-band - handles resize, Alt centered, Shift aspect-snap, Ctrl square; Enter writes
  it to disk losslessly - the origin snaps to the JPEG compression grid - Esc cancels; the
  mtime always updates; `u` undoes a crop, rotate or re-encode byte for byte - the original waits in
  the trash, `[edit] undo`), p pauses (an animation and the slideshow), `,` / `.` step gif
  frames, s slideshow (`[` / `]` slower / faster, shift+s shuffle), w collage (arrows move the
  cursor, space / backspace pages, + / - pictures a page, v layout, r pages / rolling slideshow,
  Enter the picture or video full size), i info overlay, Enter grid overview (there: up/down rows,
  PageUp/PageDown pages), q / Esc quit. `blik SET.toml` opens an image set's `files` list.
  Cull: Delete = trash; u undoes, newest first, through the session's last `[undo] depth`
  (100) actions - trash, moves, copies, edits - and shift+u redoes; **shift+Delete =
  permanent delete, the one key with no undo**; c arms the 1-9 move keys (locked by
  default), then 1-9 move the current/marked image into target bin N (shift+1-9 copy); m
  marks, shift+m clears marks, alt+shift+m marks from the last marked picture to the shown
  one (shift+click in the grid), ctrl+shift+m inverts the marks; shift+o sorts the list
  sharpest first (measured once, in the background), again by colour, again by capture
  time (EXIF, else the file's time), again back; in the time order a pause of more than 3 s
  starts a group (`[cull] group_gap_s`), ctrl+right / ctrl+left go to the next / previous
  group's first picture and the grid marks each group's first cell with a bar; alt+m marks
  every picture less sharp than the shown one. ctrl+f filters the list (all, rated, labelled, no screenshots), alt+f
  raises the rated filter's threshold a star at a time (1+ .. 5+); the grid shows a sidecar's
  rating as a star and its number in the cell's corner (`[grid] stars`).
  Companion files travel with an image (`shot.xmp`,
  `shot.json`, `shot.txt`, `shot.cr2` - the RAW of a RAW+JPEG pair - and `shot.jpg.xmp` /
  `shot.jpg.json`) on move / copy / trash and come back on undo; `[cull] companion_exts`
  changes the list, `[cull] companions = false` turns it off. A move to another drive runs
  in the background (the status line counts "moving 12/50 ..."); you keep riffling, other
  file-changing keys wait for it, and q closes blik when it ends. Folder tree (v0.5): `t` shows
  a side panel with the whole filesystem, read one folder at a time as you expand it (never
  a recursive walk), revealed to the folder you opened; there j/k move, l/h expand /
  collapse, Enter loads the folder into the viewer or grid, digits set cull target N to the
  cursor folder (they never move images from the tree), `.` shows dot-folders, `c` toggles
  the per-folder image counts, Tab / Esc hop the focus back to the content, `t` hides it;
  click a row to load it, right-click for its menu (open, open recursively, expand, set as
  target N, new folder); shift+Enter loads the folder with its subfolders; `n` makes a
  folder under the cursor. From the grid, drag a cell (or the marked set, if the cell is
  marked) onto a tree folder to move it there - shift-drop copies; a collapsed folder
  springs open after 0.7 s of hovering; `u` undoes a drop like any cull. `[tree]` tunes
  counts / hidden / width / open_on_start; keys live under `[keys.tree]`. Rebind under
  `[keys.viewer]` / `[keys.grid]` / `[keys.tree]`; tune sort (natural by default: `img2`
  before `img10`; `name` = byte order, `mtime`, `size`) / slideshow under `[view]`, the
  overlay under `[info]`, the cull lock under `[cull]`, the write-back mtime under `[edit]`,
  the mouse under `[mouse]`, a theme under `[ui]` (`theme = "dark"`, `"black"` for OLED,
  `"grey"` for judging colour, `"high-contrast"`, or your own file in
  `<config dir>/themes/`, started with `blik theme grey` and picked in `:`) and single colors over it
  under `[colors]` (`"#rrggbb"`), the grid decode pool, the viewer's memory budget (`cache_mb`;
  lower it on a small-RAM machine, caveats in the config comments), the largest picture it
  decodes (`decode_max_mb`: the first start writes a quarter of the machine's RAM; 2048 MiB
  without a config, a 536 MP picture) and the renderer
  (`renderer`: vulkan, the default, takes the least graphics memory; gl opens a little sooner)
  under `[perf]`.
- Mouse (never required): in the viewer left / right click = next / prev (`[mouse]
  click_navigates = false` turns that off; a double click then zooms to 2.5x and back),
  middle click = fit, drag = pan, wheel = zoom at
  the pointer; in the grid click selects a cell, double-click opens it, right-click toggles
  its mark. On a video the buttons are mpv's: with mpv 0.42 a right click opens mpv's context
  menu (0.41 paused); `--keys=mpv` keeps the pause (D-337).
- A screenshot of a video (mpv's s, uosc's menu, a socket's `screenshot`) is mpv's own: under
  libmpv mpv renders it in software, without HDR tone mapping, so an HDR video's screenshot is
  brighter than the window shows it, and the status line says "screenshot: HDR is not
  tone-mapped (mpv's software path)" (D-387; blik's own tone-mapped one is T-410).

Name: Czech "blik", a flash of light.

## Licence
GPL-3.0-or-later (`COPYING`, D-129). Its dependencies keep their own licences.
