# blik - SURVEY

The competitive landscape and the steal/avoid sweep. Source: Arch Wiki List_of_applications/Multimedia
(local snapshot dated 2025-07-02). This file starts as the raw enumerated inventory (the research
backlog); each tool gets Steal/Avoid/relevance notes filled during the Phase 1 sweep, and a per-tool
frozen RESEARCH_<tool>.md when studied in depth. Verdicts land in DESIGN.md, not here.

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
- gThumb - GTK/GNOME, viewer+browser, some editing. rel: HIGH.
- Geeqie - GTK, browser+viewer, RAW, fork of GQview. rel: HIGH.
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

## Most-similar program + market gap (TO FILL after the sweep)
The bonus deliverable: which existing program is closest to blik's exact scope (fast viewer + light
file-op organizer + structural edit + batch, no DAM, no editor), and is there a real gap? Leading
hypotheses to test during the sweep: XnView MP (closest in feature-shape, but proprietary/slow),
gThumb / Geeqie (open, but heavier and GTK-desktop-bound), nomacs (fast, but Qt and more editor-leaning),
swayimg (fast/Wayland, but viewer-only, no organizer/edit/batch). Conclusion goes here + DESIGN.
