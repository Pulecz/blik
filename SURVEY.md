# blik - SURVEY

The competitive landscape and the steal/avoid sweep. Source: Arch Wiki List_of_applications/Multimedia
(local snapshot dated 2025-07-02). This file starts as the raw enumerated inventory (the research
backlog); each tool gets Steal/Avoid/relevance notes filled during the Phase 1 sweep, and a per-tool
living, dated RESEARCH_<tool>.md when studied in depth. Verdicts land in DESIGN.md, not here.

Tags: [V] viewer, [O] organizer, [P] processor, [C] compressor, picker/palette. rel = expected
relevance to blik (high/med/low), filled during the sweep.

## Image viewers (43)
Framebuffer/console: fbi, fbv, fim, jfbview, timg (terminal).
Graphical (priority to study in bold intent):
- imv - lightweight, Wayland + X11, animated GIF, CLI. rel: HIGH. STUDIED -> RESEARCH_imv.md. Steal:
  two-level decoder abstraction (tri-state probe + async), trie bind engine + <Mod+Key> grammar, one state
  surface for title/overlay. Avoid: link-time two-binary backend swap, exec=system()+env-vars, wordexp.
- swayimg - Wayland/DRM, no toolkit, C++/MIT. rel: HIGH. STUDIED -> RESEARCH_swayimg.md. Steal: read-ahead
  thread + preload/history caches, self-probing decoder registry, virtualized gallery + inode+size thumb
  cache, fd poll loop. Avoid: DRM backend, compositor overlay, heavy Lua engine. Gap it leaves: no built-in
  file-op culling (blik's differentiator).
- nsxiv / sxiv - imlib2, X11, tiling-WM friendly, thumbnail mode. rel: HIGH. STUDIED -> RESEARCH_nsxiv.md.
  Steal: the cull INTERACTION model (keystroke -> action over marked-if-any-else-current) built NATIVE,
  marks + vim number-prefix, lazy EXIF-fast-path gallery. Avoid: compile-time config, spawn+stat-diff cull.
- feh - imlib2, X11, CLI, scriptable. rel: HIGH. STUDIED -> RESEARCH_feh.md. Steal: cull-loop semantics
  (file leaves folder -> drop+advance), format-specifier vocabulary (resolve to argv, no shell), FREEDESKTOP
  thumbnail cache (resolves O-4), `;`-hold in-place-mutate flag. Avoid: system() actions, hard unlink
  no-trash, X11 keysyms, wallpaper.
- qView - Qt, minimalist. rel: HIGH. STUDIED -> RESEARCH_qView.md. Steal: async neighbor-preload +
  cost-bounded cache + IN-FLIGHT HANDOFF (instant next/prev), cursor-anchored zoom + nearest/linear toggle,
  minimal-but-discoverable UX (no chrome, keyboard-live, info in title, errors on canvas); BEAT its gap with
  resume-last-session. Avoid: GUI options dialog, CPU-resample tier, auto-resize-to-image.
- nomacs - Qt, fast start, configurable panels, some editing. rel: HIGH. Also a strong ORGANIZER candidate
  (owner). STUDIED -> RESEARCH_nomacs.md. Steal: rate-to-cull (0-5 on number keys -> opt-in DB), grid as a
  file manager (range multi-select + drag-drop move/copy + trash-confirm + live filter), pattern-rename,
  fast-preview-first RAW. Avoid: XMP/EXIF write-back, DAM batch engine, TCP sync mesh, C++ plugin marketplace.
- PhotoQt - Qt, highly configurable. rel: MED.
- pqiv - GTK3, CLI, images inside archives. rel: HIGH. STUDIED -> RESEARCH_pqiv.md. Steal: two-phase backend
  (enumerate/decode) + archive-as-virtual-nodes (cbz), action-enum keymap (key->[actions] + contexts +
  chords), follow-mode (vimium thumb labels) + Unix glue (stdin/filelist/output-selection). Avoid:
  whole-archive-in-RAM + O(N^2) rescan, dlopen plugins, custom INI grammar, image-filter-pipe.
- qimgv - Qt, webm/mp4 via mpv. rel: MED (video-in-viewer idea).
- Ristretto - GTK/Xfce, lightweight. rel: MED.
- Viewnior - GTK, flip/rotate/animations, configurable mouse. rel: MED.
- Vimiv (GTK3/Python) and Vimiv Qt port - vim-like keybindings. rel: HIGH. STUDIED (Qt port) ->
  RESEARCH_vimiv-qt.md. Steal: key->named-command indirection + per-mode registry (the O-1 anchor), trie +
  count + which-key, marks-as-multiselect + %m + flat-text tags. Avoid: INI %% escaping, manipulate/editor
  mode, full miller-column library.
- shufti - saves/restores per-image zoom/rotation/window/pan in SQLite. rel: HIGH. STUDIED ->
  RESEARCH_shufti.md. Steal: central SQLite for opt-in per-image view state (zoom/rotation/pan) - but key by
  realpath + optional content-hash, versioned, orphan-GC, in XDG_STATE_HOME (O-5). Avoid: window-geometry
  persistence (Wayland), path-only keying, SQL string interpolation.
- Others: ImageViewer, CoreImage (Qt), Deepin Image Viewer, Ephoto (EFL), Eye of GNOME, Eye of MATE,
  GNOME Image Viewer, GPicView, Gwenview (Qt/KDE), ida (Motif), ImageFan Reloaded, image-roll (GTK/Rust),
  Koko (Kirigami), KuickShow, LaternaMagica (GNUstep), LxImage-Qt, meh (XLib), Mirage (PyGTK),
  mpv-gallery-view, Quick Image Viewer, Xloadimage, XnView MP (proprietary; viewer+browser+converter -
  the tool blik most wants to replace), Xviewer.

## Image organizers / photo managers (16)
- nomacs - Qt, fast start; ORGANIZER surface: instance sync, EXIF/metadata panels, thumbnail preview,
  plugins, RAW/PSD loaders. rel: HIGH (owner-flagged for the browse/manage half; also under viewers).
- gThumb - GTK/GNOME, viewer+browser, some editing. rel: HIGH. STUDIED -> RESEARCH_gThumb.md. Steal:
  SELECTIONS (keyboard flag-buckets, Alt+n toss -> flush to target), CATALOGS (collections-without-a-DAM =
  ordered path-refs as a virtual folder), the FileSource one-trait-per-location abstraction. Avoid: sidecars
  + embedded write-back (the sidecar-sync tax in every copy/move/delete), import subsystem, editing batch tools.
- Geeqie - GTK, browser+viewer, RAW, fork of GQview. rel: HIGH (closest open tool to blik's culler). STUDIED
  -> RESEARCH_Geeqie.md. Steal: COLLECTIONS-as-nav-set (cross-folder path list), numbered MARKS + filter +
  set algebra, the SORT-BAR cull engine (target move/copy/trash + AUTO-ADVANCE + reversible UNDO), deferred
  write queue. Avoid: sidecar/XMP metadata, empty default keys, DAM sidebar panes.
- Phototonic - Qt, fast viewer+browser. rel: MED.
- KPhotoAlbum - Qt/KDE, cataloging/annotation/search. rel: MED (culling/marks ideas).
- Shotwell - GTK/GNOME (Vala), photo organizer. rel: MED.
- digiKam - Qt/KDE, heavy DAM + editing plugins, RAW. rel: LOW-MED (skim only; blik is not a DAM).
- Others: Fotema, Frogr (Flickr), GNOME Photos, Hydrus (tag/search), Memories (elementary), Pantheon
  Photos, PhotoPrism (Go/TensorFlow server), Pix (two entries), Rapid Photo Downloader (importer).

## Image processing (12)
Console: CairoSVG, dcraw (RAW ref), G'MIC, GraphicsMagick, ImageMagick, waifu2x.
Graphical: Converseen (Qt batch convert/resize), CropGUI (GTK lossless JPEG crop/rotate), ImPPG,
PosteRazor, Switcheroo (GTK convert+resize), XL Converter (modern formats).
rel: HIGH for the batch convert/resize/crop tools (Converseen, CropGUI, Switcheroo, XL Converter,
ImageMagick as a reference for operations); informs O-2.

## Image compression / optimizers (12)
Console: Guetzli, jpegoptim, optipng, oxipng (Rust, multithreaded), pngcrush, pngquant (lossy),
zopflipng. Graphical: Curtail (GTK), Halftone (dithered lossy), Image Optimizer (Vala/GTK), OptiImage,
Trimage (Qt). rel: HIGH for the batch compress path; oxipng is a candidate crate/backend (O-2).

## Color pickers and palettes (20) - last / maybe
ColorGrab, Color Palette, colorpicker, Color Picker (Pantheon), Contrast, Coulr, Deepin Picker,
delicolour, Eyedropper, Gcolor3, GPick, hyprpicker (Wayland/wlroots), KColorChooser, Kontrast, MATE
Color Selection, Pick, Pigment (palette extractor), PrestoPalette, sxcs, xcolor (Rust). rel: LOW for
blik core; Pigment (extract palette from an image) is the only one adjacent to a viewer.

## Out of scope - raster editors (for reference only)
GIMP, Krita, Pinta, MyPaint, Drawing, KolourPaint, AzPainter, mtPaint, Pixelitor, PhotoFlare, and the
annotation tools (Satty, Swappy, Gradia). blik defers all pixel/color editing to these.

## Positioning / market gap

### Why are there SO MANY image viewers?
The Linux image-viewer space fragments the way the terminal-file-manager space does (ranger/nnn/lf/yazi/
vifm) - and for parallel reasons (analogy drawn from the ds project's analysis of that space). Forces:
1. LOW BARRIER. "Put an image on screen" is a weekend project (decode + a textured quad), so anyone mildly
   dissatisfied writes their own. (A file manager's hard parts - live shells, safe recursive ops - deter
   casual rewrites, part of why mc endured.)
2. INDEPENDENT AXES (a matrix, not chaos): LAYOUT/job - single-image viewer (mpv/feh/swayimg) vs grid
   browser (gThumb/Geeqie) vs tag-organizer/DAM (digiKam/Shotwell/nomacs); INTERACTION CULTURE - keyboard/
   vim/CLI (feh/nsxiv/vimiv/imv) vs GUI/mouse/DE (Gwenview/gThumb/nomacs/XnViewMP). Orthogonal -> every
   cell is occupied.
3. TOOLKIT / DE LOCK-IN (image-specific, no FM equivalent): GTK vs Qt vs EFL vs no-toolkit, each bound to a
   desktop; and the X11 -> WAYLAND transition orphaned most of them (the vast majority are X11-era; almost
   none are Wayland-native - swayimg, imv). Toolkit + display-server churn alone spawns a fresh generation.
4. FORMAT PULL (RAW/HEIF/comic/SVG/video) drags tools in different directions.
5. SCOPE OVERREACH ("natural home" test, from ds): a viewer's home = view/riffle/cull/light-edit/batch,
   DELEGATING content-work. Tools fragment by bolting on editing (nomacs) or DAM (digiKam/Shotwell) - or by
   staying too thin (feh: no cull, no GPU). Everyone draws the boundary differently -> more tools.

### Is there an "mc of image viewers"? No - that is blik's opening.
mc dominates the orthodox-dual-pane FM niche so thoroughly it needs no alternative; the FM fragmentation is
everyone else serving other niches. The image space has NO such single "good one" for the fast-viewer-
culler niche - and the feature-set blik wants is SPLIT across tools, none combining them:
- mpv *.png - fastest riffle, but no zoom/rotate/cull/edit; not an image tool.
- swayimg - fast, Wayland-native, no-toolkit - but VIEWER-ONLY; cull is left to Lua scripts.
- feh / nsxiv - fast, keyboard, scriptable cull - but X11, imlib2/CPU, no GPU, dated formats, cull = shell-out.
- XnViewMP - the closest FEATURE shape (view+browse+convert+light-organize) - but PROPRIETARY, heavy, slow,
  X11/cross-platform-generic, no Wayland-native path.
- nomacs / gThumb / Gwenview - open, capable browsers - but Qt/GTK-DE-bound, mouse-leaning, editor/DAM-
  drifting, no fast keyboard cull loop.
- Geeqie - the CLOSEST open tool to blik's culler (collections + numbered marks + a sort-bar move/copy/
  trash-to-target engine with auto-advance + undo) - but GTK/X11, heavier, marks/ratings ship with NO
  default keys, sidecar/XMP metadata.
No single tool is fast + light + Wayland-native + GPU + BUILT-IN keyboard cull + open. That intersection is
EMPTY. blik aims at exactly it.

### Most-similar programs (and how blik differs)
- XnViewMP - closest by FEATURE shape (the owner's prior tool). blik differs: open, Wayland-native GPU,
  faster, native keyboard cull loop, no closed unknown stack. ("Open XnViewMP-lite for Wayland, minus the
  DAM/editor bloat.")
- Geeqie - closest by CULL WORKFLOW. blik differs: Wayland/GPU + egui (not GTK), central-DB (not sidecars),
  sensible default cull keys, lighter.
- swayimg - closest by SPEED + Wayland-nativeness. blik differs: built-in cull/grid/light-edit vs
  viewer-only + Lua.
- nomacs - closest by ORGANIZER surface. blik differs: keyboard-first cull loop, no editor/DAM drift,
  GPU/Wayland.

### blik's honest position
blik is a PERSONAL tool that composes one workflow the owner already wants but no single tool provides:
mpv's riffle SPEED + XnViewMP's CULLING + IrfanView's LIGHTNESS + swayimg's WAYLAND-nativeness, GPU-
accelerated, with a BUILT-IN keyboard cull loop (marks / flag-buckets / collections -> move/copy/trash to
targets, auto-advance, undo), TOML config + language-agnostic scripting, opt-in central-DB state (no
sidecars). NOT a DAM, NOT an editor - that discipline is the point. The differentiator is narrow and
concrete (native cull loop + Wayland-GPU + open), like ds's (live per-pane shells + NAS-awareness) - not
"prettier." What every existing viewer SIDESTEPS rather than solves: swayimg sidesteps cull (punts to Lua),
XnViewMP sidesteps open + Wayland + speed, feh/nsxiv sidestep GPU/modern-formats/Wayland, nomacs sidesteps
the fast keyboard cull loop. blik solves that one intersection.

Success bar is modest and honest: ~5 users who share the owner's preferences and accept the vibe-designed /
LLM-coded origin. Credibility path: the vibe-coded prototype is a spike; a clean human rewrite from the
source (the planned final step) is what makes it trustworthy. blik need not be a market disruptor - filling
one empty intersection for a handful of kindred keyboard-driven Wayland users is the whole goal, and that
is enough.

And success is broader still: even if blik ITSELF gains no users, if the code is FORKED, REUSED, or
clean-room REIMPLEMENTED into a better fast+lite viewer (by a human, from scratch, learning from the scanned
landscape), that is a win too. blik can be a throwaway 2026-vibe-coded spike whose lasting value is a
distilled REFERENCE DESIGN - "every open-source viewer scanned; this is the best-of-2026 we can do" - value
independent of blik's own adoption. The planned clean human rewrite from the source is itself the first such
reimplementation.

### Audit note (2026-08-28)
A second-model review of this section against the corpus (DESIGN sec 7 "Research gaps"): (1) "almost none
are Wayland-native - swayimg, imv" holds only for no-toolkit clients; every GTK4 (Loupe, gThumb) and Qt6
(Gwenview, qView, nomacs, vimiv-qt) app is a native Wayland client and GPU-rendered, so the "Wayland-GPU"
leg of the intersection is weaker than written. (2) "faster" (vs XnViewMP, mpv) is asserted, never timed;
XnViewMP and IrfanView, the anchors of this section, have no RESEARCH file. (3) The culling-native tools
(Photo Mechanic, FastRawViewer, Narrative Select, the darktable / digiKam light tables) and the Rust / GPU
peers (oculante, Emulsion, Loupe, swiv) were not studied; "the intersection is EMPTY" has not been checked
against them. The honest position above (a personal tool, ~5 users, a reference design) stands; the
stronger claim is downgraded to a hypothesis until the v1.0 research re-check (ROADMAP).
