# RESEARCH: Satty

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-09-22. Changelog: 2026-11-24 the edit back in the original's format (T-362,
D-356, journal 0404); 2026-11-24 the PNG edit copy flipped to HAVE (`copy = "png"`,
T-356, D-354, journal 0401); 2026-11-24 the PNG-only output re-checked in satty 0.22.0,
the example's limit and T-356 noted; 2026-10-01 crop grammar flipped to HAVE (blik v0.6 crop,
journal 0032); 2026-09-22 written (owner asked for the annotation study; clone at
v0.22.0-42); 2026-09-22 unbound-key feedback flipped to HAVE (built in blik v0.6, journal
0030). Source: reference/Satty/ = full clone, HEAD 2bcd911 (2026-09-19), `git describe`
v0.22.0-42-g2bcd911; workspace version 0.22.0 [reference/Satty/Cargo.toml:70]. Behavior +
ideas only, no code copied. License: MPL-2.0 [reference/Satty/Cargo.toml:76]. Lang: Rust
edition 2024, GTK4 + libadwaita via relm4 0.11, femtovg 0.27 over OpenGL (glow; GTK GLArea,
epoxy loader) [reference/Satty/Cargo.toml:25,45-48; src/epoxy.rs]. Wayland: native via GTK4;
explicitly aimed at wlroots compositors (sway, hyprland, river) with a `floating-hack`
config and `fullscreen = "current-screen" | "all"` [reference/Satty/README.md:12; README
config section]. Identity: a screenshot ANNOTATION tool (successor of Swappy, inspired by
Flameshot [README.md:3]): ONE image in (file arg or stdin `-`), draw arrows/text/blur over
it, PNG out (clipboard or file), exit. Not a viewer, not an organizer - the complement of
blik's scope. Maintained: pushes to 2026-09-19, releases ~monthly (0.20 -> 0.22 across 2026
README version tags).

## 1. The pipe model (in -> annotate -> out)
- Input: a filename or `-` = read the whole image from stdin
  [reference/Satty/cli/src/command_line.rs:20; src/main.rs:572-573] - the `grim - | satty
  --filename -` flow.
- Output: PNG ONLY - a non-.png `output-filename` is rejected ("The only supported format is
  png") [src/sketch_board.rs:643-651]; `output-filename` takes chrono `%Y-%m-%d_%H:%M:%S`
  format specifiers and a leading `~` [README config]. Save-as remembers the last directory
  in a state file [src/sketch_board.rs:582-621]. Re-checked 2026-11-24 in the installed
  satty 0.22.0 (the message is in /usr/bin/satty). blik: HAVE - the shipped `[open_with]`
  satty example is `copy = "png"` (T-356, D-354): satty gets `<stem> (edit).png` from any
  format blik decodes; at satty's exit a saved PNG goes back to the original's format
  (`<stem> (edit).jpg`) and the PNG is deleted (T-362, D-356).
- Clipboard: NOT a clipboard crate - the PNG bytes are piped to an external `copy-command`
  (default `wl-copy`) [README config; src/sketch_board.rs:807]. Zero clipboard protocol code
  in-tree.
- Exit choreography: `actions-on-enter` / `actions-on-escape` / `actions-on-right-click` are
  ordered ACTION LISTS (save-to-clipboard, save-to-file, save-to-file-as,
  copy-filepath-to-clipboard, exit) and `early-exit` triggers exit after chosen actions
  [README config] - the whole app is one funnel to "get the annotated PNG out fast".
- blik: different scope (blik opens folders and navigates; satty consumes one image and
  dies). Clipboard copy of the CURRENT IMAGE is a blik v1.0 TABLE STAKE (ROADMAP) and still
  MISSING. PROPOSED: ADD at v1.0 the satty mechanism verbatim - pipe encoded bytes to a
  configurable external command, default `wl-copy` - instead of a clipboard crate
  (wl-clipboard-rs / arboard are heavy and protocol-fiddly; a shell-out is 20 lines, zero
  deps, and the user can point it at xclip on X11). REJECT stdin image input for blik
  (blik's unit is the folder, not the pipe).

## 2. Tool set + selection model (what "annotation" means in 2026)
- 13 tools under src/tools/ (12,336 LoC total): pointer (select/move/resize/layer), crop,
  brush, line, arrow, rectangle, ellipse, text (1,927 LoC alone), numbered marker, blur,
  pixelate (+ "fringe inpaint" variant), highlight (block + freehand), image-insert
  (paste/drop another image as an annotation) [reference/Satty/src/tools/; README tool
  sections].
- Annotations are VECTOR OBJECTS on a femtovg GPU canvas, not painted pixels: each
  implements `trait Tool { handle_event, draw(canvas, ...) }` [src/tools/mod.rs:54-210],
  stays selectable/movable/resizable/re-layerable after creation (pointer tool, mouse-wheel
  changes z-order), and undo/redo walks an operation stack [src/sketch_board.rs:863-894].
  Pixels are only baked at save time.
- Text tool is a full mini-editor (word jump, selection, clipboard, effects:
  outline/shadow) - the LoC sink of the whole program.
- Censoring honesty note in the README: blur/pixelate can be reversible on text; "for the
  paranoid" use a solid rectangle; pixel block should match line height [README "Additional
  note on blur"].
- blik: MISSING entirely, and D-003 scopes blik to STRUCTURAL edit only - annotation is
  raster-adjacent scope creep with a 12k-LoC floor (satty measures it) and a text-editor
  sink. PROPOSED: POST-1.0 at most, as "annotate a COPY, never the original" (blik's
  no-pixel-harm promise), and honestly: REJECT building it in-app while satty exists - the
  cheap integration is an O-3 hook / opener that pipes the current image TO satty (`satty
  --filename <current>` or via stdin) and reloads on save. One config line of glue beats 12k
  LoC of tools.

## 3. Rendering (evidence for "GPU vector overlay over an image is cheap")
- femtovg (NanoVG-style GPU vector canvas) draws the base image + every annotation each
  frame over OpenGL inside GTK's GLArea; smoothness is a headline feature [README.md:11;
  Cargo.toml:45-48]. Fonts via fontconfig + embedded emoji PNG decode [Cargo.toml:46,49-50].
- blik: wgpu/egui already draws the image as a textured quad; egui's painter is the same
  class of vector overlay. Nothing to adopt; the data point is that a compare-view /
  crop-handles overlay (v0.6.x crop, v0.9 compare) costs frame-paint only, no re-decode -
  blik's S1/S6 numbers already showed this.

## 4. Config + keys (parallel evolution, blik parity)
- TOML config in `XDG_CONFIG_DIR/satty/config.toml`, CLI flags override file [README.md:42];
  `[keybinds]` table rebinds tools/commands in GTK chord syntax, `"none"` unbinds, an
  unbound key press PRINTS ITS NAME to the console [README "Overwriting Keybindings"].
- Single-letter tool shortcuts (p/c/b/i/z/r/e/t/m/u/x/g/o), digits 1..9,0 select palette
  colors [README shortcut sections].
- blik: HAVE the same shape (TOML overlay, `"none"` unbind, warnings on typos) AND, since
  v0.6 (2026-09-22, journal 0030), the discoverability trick itself: an unbound key press
  shows its own config spelling in the status line ("unbound: alt+k"), so users learn chord
  spelling without docs. DESIGN sec 5 "Annotation" records the ruling.

## 5. Crop tool (UI reference for blik's v0.6.x crop slice)
- Crop is an output-crop: a rubber-band with resize handles, applied to the final PNG at
  save [src/tools/crop.rs:30,254-299]. Modifier grammar shared with all box tools: Alt =
  centered on origin, Shift = snap to a configurable `aspect-ratios` list
  ([[1,1],[4,3],[16,9],...], inverses match too), Ctrl = preserve aspect / draw square
  [README "Tool Modifiers"; config `aspect-ratios`].
- blik: HAVE since v0.6 (2026-10-01, journal 0032): the modifier grammar was adopted (Alt
  centered, Shift ratio-snap to a builtin list - config list later - Ctrl square) with 8
  resize handles; the crop ORIGIN snaps to the MCU grid live (spike S9 proved only the
  origin is constrained, w/h free, and the region is destination-space - satty-style WYSIWYG
  came for free). DESIGN sec 5 "Structural edit" carries the verdict.

## Top steals (mechanism, not code)
1. Clipboard = pipe to `copy-command` (default wl-copy) - blik's v1.0 clipboard table stake
   with zero new dependencies [sec 1].
2. Crop modifier grammar: Alt centered, Shift aspect-snap from a config ratio list, Ctrl
   preserve-aspect [sec 5] - TAKEN (blik v0.6 crop, journal 0032; ratio list still builtin).
3. Unbound-key feedback: press an unbound chord, see its config spelling [sec 4] - TAKEN
   (blik v0.6, journal 0030).
4. Annotation itself: DELEGATE - an opener/hook that hands the current image to satty is the
   whole feature [sec 2].

## Reject / overkill for blik
- Building an annotation tool-set in-app (12k LoC, a text editor inside; D-003 says
  structural only); femtovg/GTK stack (blik is wgpu/egui); stdin image input; PNG-only
  output funnel; auto-copy-on-change; notification thumbnails.
