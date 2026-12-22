# RESEARCH - WASM plugins for blik: what others do, what blik could run

Last verified: 2026-10-13 (three web searches 2026-10-12; Luminary's code read 2026-10-13;
the rest of the survey is marked UNVERIFIED where it comes from memory).
Changelog:
- 2026-11-11: F's BRISQUE built as its own plugin `brisque` (T-199, D-287, journal 0295) on
  OpenCV contrib's features and LIVE model, within 0.0234 points of cv2; Luminary's score below
  was not BRISQUE's (D-251).
- 2026-11-10: C (rename rule) built as pattern tokens plus a `genre` plugin (T-094, D-272,
  journal 0278), not a whole-rule plugin; a rule of one's own waits for a user plugin folder.
- 2026-11-05: B (focus peaking + clipping) built as T-092 (journal 0218): a 3 x 3 Laplacian of the
  luma, not a Sobel slope, so a blurred edge of the same contrast stays unmarked.
- 2026-10-13: section 6, the ruling (H-66, D-160: all eight) and what Luminary (../luminer)
  already computes; its functions relicensed for blik (D-161).
- 2026-10-12: created for the owner's "plan more wasm plugins, 3 new, brainstorm, research, what
  can we do?" (D-151: they come before 1.0). Three proposals at the end; the owner picks (H-66).

Findings only; the verdicts go to DESIGN 14 and a D-row once the owner picks.

## 1. Where blik stands
- **Plugins today are cargo features** (D-128, DESIGN 14): compiled in or not, some with a
  `[plugins]` off-switch. No runtime code from outside.
- **Running another program on a file** already exists as "open with" (T-021, D-089) and the
  CLI verbs; that is what most viewers call plugins (section 2).
- **The WASM runtime is measured** (S19 PASS, D-143): wasmtime runs a 24 MP blur in 1.84x the
  native time, costs nothing at start and adds 11.3 MB to the binary; wasmi adds 2.4 MB but runs
  about 20x slower. The drafted contract (O-9) is for pixel plugins only: the frame copied in as
  RGBA8, copied back; imports `params_get`, `log`, `progress`; no files, network or clock.
- **The boundary:** blik never becomes a raster editor (D-003). A plugin may look at pixels,
  measure them, draw a view-time overlay or name a file; it never writes edited pixels to disk.

## 2. What other viewers' plugins do
| viewer | plugin form | what the plugins do | source |
|---|---|---|---|
| nomacs | C++ shared libraries (OpenCV) | affine transform, RGB from greyscale channels, fake miniature, page extraction, paint, composite | [Fedora nomacs-plugins](https://packages.fedoraproject.org/pkgs/nomacs/nomacs-plugins/), [nomacs README](https://cdn.jsdelivr.net/gh/nomacs/nomacs@master/README.md) |
| Geeqie | desktop files that run any command on a file or a selection; special names replace built-in commands | symlink, open in GIMP, camera download, user scripts | [Geeqie: plugins](https://www.geeqie.org/help/GuideImageManagementPlugins.html), [configuration](https://www.geeqie.org/help/GuidePluginsConfig.html) |
| gThumb | extensions (some built-in features are extensions) and external scripts in any language | batch rename, format conversion, date edit, duplicate finder, web albums | [gThumb on Wikipedia](https://en.wikipedia.org/wiki/GThumb), [GNOME/gthumb](https://github.com/GNOME/gthumb) |
| IrfanView | Windows DLLs | extra formats, effects filters, OCR (UNVERIFIED, from memory) | - |
| XnView MP | format plugins | extra and legacy formats (UNVERIFIED) | - |
| darktable, digiKam | Lua scripts; DPlugins | export targets, tagging, batch tools (UNVERIFIED) | - |
| sxiv / nsxiv, feh | a key-handler shell script; `--action` | run a command on the shown file (UNVERIFIED) | - |

Two kinds stand out: **running a command on a file** (Geeqie, nsxiv, feh, gThumb's scripts;
blik's "open with" already does it) and **in-process code that sees pixels** (nomacs, IrfanView;
mostly editing, which blik excludes). Nobody in this list runs sandboxed plugins: every native
plugin runs with the viewer's full rights. WASM's point for blik is the sandbox: a plugin from
anyone sees a frame and returns a frame or a number, and nothing else.

## 3. What a contract can allow
- **O-9 pixel (drafted, S19):** frame in, frame out. Good for overlays drawn while viewing.
- **Measure (new, small):** frame in, a few numbers out (a score, a histogram summary), no frame
  back. Cheaper (one copy) and the result can sort, mark or filter.
- **Metadata (new):** EXIF fields, size, file name tokens in, a string or a number out; no pixels.
  wasmi's speed is enough here, so it could ship in the `default` preset (+2.4 MB).
- Bytes-to-frame (a decoder plugin, for a format blik does not read) is possible but runs on every
  open, where the copies and the sandbox cost more; not proposed.

## 4. Candidates (brainstorm)
1. **Sharpness score** (measure): a per-picture focus number (variance of the Laplacian on a
   fit-size copy); sorts a burst sharpest first, marks the blurry ones for the cull.
2. **Focus peaking and clipping** (pixel overlay): in-focus edges in a colour, blown highlights
   and crushed shadows shown while viewing; toggled by a key. Cameras and raw cullers have it.
3. **Rename rule** (metadata): a user's own naming scheme for `blik rename` and the GUI's rename
   from EXIF date, camera, lens, a counter; beyond the built-in templates.
4. **LUT preview** (pixel): a .cube film look applied while viewing, never saved.
5. **Exposure hints** (measure): histogram clipping and mean exposure as numbers for the info
   overlay and a "too dark / too bright" filter.
6. **Duplicate hash variants** (measure): pHash or blockhash beside blik-dhash-v1 (the media
   library organizer's contract, D-093) for other tools' indexes.
7. **Watermark preview / fake miniature**: editing; left out (D-003).

## 5. Three proposals (the owner picks; H-66)
- **A. Sharpness score** (measure contract). Why: culling is blik's core; picking the sharpest of
  a burst is the most-asked cull aid (FastRawViewer and Photo Mechanic sell on it, UNVERIFIED).
  Cost: wasmtime (+11.3 MB) behind a `wasm` feature; about 30 ms a picture on a 2 MP copy (S19's
  per-pixel rate, UNVERIFIED for this kernel). Done when (draft): a `s` sort / mark-below key, the
  score in the info overlay, a headless test on a sharp and a blurred copy.
- **B. Focus peaking and clipping** (O-9 pixel overlay). Why: judging focus and exposure at a
  glance while riffling; a viewing aid, not an edit. Cost: the same runtime; a frame copy per
  picture shown with the overlay on. Done when (draft): a key toggles it, the overlay is drawn over
  the picture and never saved, a headless pixel probe sees the peaking colour on a sharp edge.
- **C. Rename rule** (metadata contract). Why: blik's organizer half; a rule file of one's own
  for `blik rename` and the GUI. Cost: wasmi (+2.4 MB) or the same wasmtime. Done when (draft): a
  plugin maps EXIF tokens to a name, `blik rename --plugin X` dry-runs and applies through
  fileops (never overwrite), a test on generated files.
- Alternates: D (LUT preview) for B, E (exposure hints) for A.

## 6. The ruling (H-66, D-160) and Luminary (2026-10-13)
The owner picked all eight and pointed at Luminary (../luminer, the owner's photo workflow
tool, AGPL-3.0-only), which already computes part of them at import:
- `luminary-core/src/assess.rs`:
  - `laplacian_variance`: a 3x3 Laplacian on grey; low variance means blur, threshold
    100-400;
  - `exposure_stats`: mean brightness, the share of pixels >= 250 and <= 5;
  - `channel_noise` and `mad`: noise per colour channel;
  - a BRISQUE score from 36 features and SVR weights (`brisque_weights.rs`,
    "OpenCV/LIVE-R2", terms UNVERIFIED); its features were not the model's (D-251), blik's
    `brisque` plugin ports OpenCV's (T-199, journal 0295).
- `comp_photo.rs` `detect` (phone processing from EXIF: HDR+, Night Sight, ...),
  `genre.rs` `classify` (a genre from EXIF), `xmp.rs` (`read_sidecar` / `write_sidecar`:
  xmp:Rating, xmp:Label, dc:description).
- Its thresholds are not yet tuned for the owner's G80 / G85 (its O-4).
- Optional ONNX models (faces, blinks, NIMA aesthetics) stay in Luminary: not for a WASM
  plugin.
The owner relicensed those functions for blik under GPL-3.0-or-later (D-161). The picks,
by contract:
- **measure** (one assess plugin): A sharpness, E exposure, F noise / quality;
- **pixel** (O-9): B focus peaking + clipping, D LUT preview;
- **metadata**: C rename rule (Luminary's genre can be one of its tokens), H phone badge;
- **built in, not a plugin**: G reading Luminary's XMP sidecars.
Tasks: T-090 (runtime + contracts) .. T-096, after T-083 (D-160 amends D-158).

