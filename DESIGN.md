# blik - DESIGN

Single source of truth. When someone asks "why does blik do X" or "why does it NOT have Y", the answer
is here or gets added here. Research findings live in RESEARCH_*.md and SURVEY.md; DECISIONS live here.

Status: design-program v0 (2026-08-26). No application code yet. Blocking spikes gate app code.

---

## 1. Principles (north star)

1. Open-to-pixels fast. The single most important number is time from `blik photo.png` to the image
   on screen. Everything else yields to this.
2. Riffle, do not click. The dominant action is "next / previous" through a folder. Optimize for it:
   lazy-load the current image now, prefetch neighbors in the background.
3. View and cull, do not edit. blik moves, converts, and structurally trims files. Pixel/color editing
   is out of scope forever (that is GIMP/Krita).
4. Filesystem is the truth. A folder of images is the model. No import step, no mandatory database, no
   per-file sidecar pollution. Optional state is opt-in and central.
5. Keyboard first. Every core action has a key. The mouse is allowed, never required.
6. Wayland-first Linux. Windows/macOS are a nice-to-have that the tech choices should not preclude, but
   never a design constraint.

## 2. Scope - IS / IS NOT

IS: fast single-image viewer (zoom/pan/rotate), folder riffle with lazy neighbor prefetch,
grid/contact-sheet overview, structural quick-edits (crop, rotate, resize/scale, flip, format-convert),
and culling by moving files to target folders with a keypress. Organizing is mostly FILE OPERATIONS,
very little metadata. A scriptable CLI covers batch convert/resize/compress.

IS NOT: a raster editor (no pixel/color painting, no layers, no filters beyond structural); a RAW
developer (deferred, see decisions); a heavy DAM / catalog-import / cloud-sync photo manager.

## 3. Locked decisions (this session, 2026-08-26)

- D-1 Language: Rust.
- D-2 Organizer model: filesystem-first. Optional CENTRAL small DB (SQLite via sqlx) for opt-in
  tags/ratings/cull-marks. NO per-file sidecars (rejected as filesystem pollution).
- D-3 Edit scope: structural only - crop, rotate, resize/scale, flip, format-convert. Light color
  adjustments (brightness/contrast/levels) MAYBE later, not critical. Anything beyond -> GIMP.
- D-4 Formats: common + modern - JPEG, PNG, GIF (animated), WebP, AVIF, HEIF, SVG. RAW deferred but
  planned-for: a pluggable decoder trait so a RAW backend (libraw) can slot in later without redesign.
- D-5 GUI stack: UNDECIDED BY DESIGN. Decided by spike S1 (egui vs winit+wgpu, optional gpui). Measure
  the real hot-path, then choose. Do not pre-commit.
- D-6 TUI: gated on spike S4 (ratatui-image in foot/sixel). PASS -> a shared core enables a later TUI
  (the unda model: CLI + strong GUI now, TUI last). FAIL -> GUI-only.
- D-7 Methodology: the ds/a media library organizer/unda scaffold (see CLAUDE.md + HANDOFF.md).
- D-8 Name: blik. See section 9.

## 4. Architecture

Front-ends over one shared core. The core holds everything that is not pixels-on-a-specific-toolkit.

- blik-core (library):
  - format detection (infer, magic bytes), decode dispatch through a pluggable `Decoder` trait
  - decoders: image (JPEG/PNG/GIF/BMP/TIFF), resvg (SVG), libheif-rs (HEIF/AVIF), webp/ravif as needed;
    RAW backend is a future trait impl, not built yet
  - EXIF orientation handling (kamadak-exif) so images display right-side-up
  - directory scan + watch (notify), the lazy-load + neighbor-prefetch model
  - thumbnail generation (fast_image_resize, SIMD) and an on-disk thumbnail cache
  - structural ops (crop/rotate/resize/flip) and format-convert/encode
  - OPTIONAL metadata store (sqlx/SQLite), central, opt-in, off by default
- blik (GUI, primary): single-image view + virtualized thumbnail grid, GPU display/zoom/pan/rotate,
  keybindings, target-folder cull-moves, config. Toolkit chosen by S1.
- blik (CLI): thin over core - batch convert/resize/compress, scriptable. Subsumes the roles of the
  Arch "Image processing" and "Image compression" tool categories for the common cases.
- blik (TUI, later, gated on S4): ratatui + ratatui-image.

Invocation (north-star UX):
- `blik pic.png`, or `blik` inside an image folder -> open first/selected image as fast as possible,
  single-image view, lazy-load neighbors (the user almost always hits "next").
- `blik .` or a directory -> grid/contact-sheet overview, toggle to a details view, browse.
- Culling: set one or more target folders, browse, a keypress moves the current image into a target.
  More file-operation workflows to follow; they are mostly file ops, not metadata.

## 5. Feature catalog (seed - one line each: feature - binding/notes - status)

Status legend: PLANNED (in scope, not built), SPIKE (being de-risked), MAYBE (candidate), OUT (rejected).

Viewer
- Open-to-pixels fast path - lazy decode current, prefetch neighbors - SPIKE (S2)
- Zoom / pan - GPU textured quad - SPIKE (S1)
- Rotate (view) + honor EXIF orientation - kamadak-exif - PLANNED
- Fit / 1:1 / fill zoom modes - keys - PLANNED
- Animated GIF / WebP playback - decode loop - SPIKE (S3)
- Slideshow - PLANNED
- Per-image restore of zoom/rotation/position - idea from shufti - MAYBE
Browser / organizer
- Grid / contact-sheet overview (`blik .`) - virtualized - SPIKE (S1)
- Cull-move to target folder by keypress - core file op - PLANNED
- Copy / move / rename / delete (trash) - core file ops - PLANNED
- Opt-in tags / ratings / marks - central SQLite - MAYBE (off by default)
Structural edit
- Crop - PLANNED
- Rotate / flip (write-back) - lossless for JPEG where possible - PLANNED
- Resize / scale - fast_image_resize - PLANNED
- Format convert (single + batch) - core encode - PLANNED
CLI / batch
- Batch convert / resize - PLANNED
- Batch compress / optimize (oxipng/mozjpeg or shell-out) - open question O-2 - PLANNED
RAW
- RAW decode/preview - pluggable decoder trait, backend deferred - OUT for v0, planned-for later

## 6. Spikes (blocking - gate before app code)

Each spike is spikes/<name>/ with RUN.md (exact commands, the risk it answers, the pass/fail budget)
and RESULTS.md (bold Verdict, real numbers, decision, follow-ups folded here). Spike code is throwaway.

- S1 GUI hot-path: egui vs winit+wgpu (optional gpui). Decode -> GPU texture -> zoom/pan/rotate, plus a
  virtualized thumbnail grid over a big folder (5k-50k images). Measure frame time, memory,
  lines-of-code / ergonomics. DECIDES D-5.
- S2 Decode + lazy-load throughput: image + fast_image_resize. Open-first-image latency, neighbor
  prefetch, EXIF-orientation correctness, big-folder scan time. Decides the perf model behind principle 1.
- S3 Format coverage: webp / avif / heif (libheif-rs) / svg (resvg) / animated GIF. Which decode
  cleanly, at what cost, what gotchas. Confirms D-4.
- S4 TUI feasibility: ratatui-image in foot (sixel). Display quality, and whether ANY interaction
  (zoom region, crop selection) is usable in a terminal. DECIDES D-6.
- S5 Directory scan + watch: notify on large dirs, incremental grid population. (Supports S1/S2.)

Non-blocking / later: on-disk thumbnail cache design; opt-in SQLite metadata schema.

## 7. Research pipeline

Order (owner-specified): Viewers -> Organizers -> Processing -> Compression -> (maybe) Color pickers.
Surface = Arch Wiki List_of_applications/Multimedia (local snapshot dated 2025-07-02): 43 viewers,
16 organizers, 12 processing, 12 compression, 20 color pickers. See SURVEY.md for the full enumerated
list and the steal/avoid sweep.

Process (from the ds methodology): read a tool (source where feasible, cloned read-only into reference/),
write a frozen RESEARCH_<tool>.md (described behavior + ideas only, no code copied - license guard),
then rule each feature into this file's feature catalog as HAVE / ADD / REJECT+why / DEFER. RESEARCH_*
files are never edited after their commit; the verdict lives here.

Priority tools to study first:
- Viewers: imv, swayimg, nsxiv/sxiv, feh, qView, nomacs, PhotoQt, pqiv (archives), qimgv (mpv video),
  gThumb, Geeqie, Ristretto, Viewnior, vimiv, shufti (per-image state restore).
- Organizers: gThumb, Geeqie, Phototonic, KPhotoAlbum, Shotwell, digiKam (skim only, heavy).
- Processing: ImageMagick, GraphicsMagick, G'MIC, Converseen, Switcheroo, CropGUI, XL Converter.
- Compression: oxipng, pngquant, jpegoptim, mozjpeg, zopflipng, guetzli, Curtail, Trimage.

Bonus deliverable: after the sweep, name the MOST-SIMILAR existing program(s) to blik's exact scope
(fast viewer + light file-op organizer + structural edit + batch, no DAM, no editor) and assess whether
there is a real market gap. Lands as a positioning section in SURVEY.md and summarized here.

## 8. Risk register

- R-1 GUI toolkit churn / wrong choice. Mitigation: S1 measures before committing; core stays
  toolkit-agnostic so a re-host is bounded.
- R-2 Format coverage gaps (HEIF/AVIF/animated) surprise us late. Mitigation: S3 up front.
- R-3 "Fast open" not actually fast on real folders (network mounts, huge dirs). Mitigation: S2/S5 on
  the owner's real data; owner runs the heavy measurements.
- R-4 Scope creep toward an editor or a DAM. Mitigation: principle 3 + scope section; every feature
  request checked against IS-NOT before it enters the catalog.
- R-5 Lossless JPEG rotate/crop expectations vs re-encode. Mitigation: decide per-op during S3/edit design.

## 9. Naming

blik chosen. Czech "blik" = a flash of light; short, one syllable, easy to type as a shell command,
free on crates.io and in the Arch repos (checked 2026-08-26), names the SEEING half of the tool.

Rejected: glim (crates.io ray-tracer, SourceForge "GLIM" is itself an OpenGL image viewer with RAW,
Arch extra/glim GitLab TUI, and one letter from grim the Wayland screenshot tool). Generator picks all
collided: winnow (the 828M-download parser-combinator crate), cull and flit (taken crates; flit is also
the python-flit command), riffle (P2P app), blad (taken AND is itself a colour-correct image pipeline).
glisk (free coinage) was the runner-up. Name search used the kenning generator on both the pronounceable
and transparent axes; it over-weighted the culling half, and blik better serves the viewer half.

## 10. Decision log
- 2026-08-26: D-1..D-8 set in the kickoff design session (see docs/journal/0000 once written).

## 11. Open questions (ledger)
- O-1 Keybinding philosophy: vim-like (vimiv/nsxiv) vs mpv-like vs fully configurable? (UI_UX phase)
- O-2 CLI batch engine: native (image/oxipng crates) vs shell-out to imagemagick/oxipng vs hybrid?
  (decide after Processing/Compression research)
- O-3 Single-instance / IPC (open-in-existing-window)? config format (TOML assumed)?
- O-4 Thumbnail cache: freedesktop thumbnail spec vs blik's own cache?
- O-5 Opt-in metadata DB schema and when it activates.
- O-6 Lossless vs re-encode policy for JPEG structural edits.
