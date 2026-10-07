# TASKS - work born from rulings

Fed by DESIGN rulings (open questions, parity verdicts) and spike results. A row leaves this
list only by landing as a journal entry, whose number replaces the status. Nothing here is
a commitment; order is the owner's priority. Milestone grouping: ROADMAP.md. The owner's
own queue: TODO_human.md.

Columns: id | status (open / next / done NNNN) | size (S / M / L) | title | source (D-nnn,
defect Dn, RESEARCH section, spike, owner ask) | what (ending with `done when: ...`).

## Now
| id | status | size | title | source | what |
|----|--------|------|-------|--------|------|
| T-001 | done 0038 | M | Broken AVIF report | owner ask 2026-10-06 (`tmp_broken_avifs/`, untracked) | Find why blik fails on the owner's AVIF set; a read-only decode probe first, then a fix or a clear refusal message as its own slice. done when: every file classified (blik bug / damaged file / unsupported feature) with evidence, and the fix or message ships with a test on a synthetic reproducer |
| T-020 | done 0043 | M | Undo for destructive edits (crop, lossy re-encode) | D-048, D-053 | Single-level undo on `u` shared with cull; `[edit] undo = "trash"` default / "memory" (capped by `undo_memory_mb`, default 512, bigger refuses) / "off"; trash mode: temp write -> trash original -> rename; undo trashes the edited version and restores the RECORDED trash item; record persisted in the state dir; lossless rotate/flip undo = inverse transform. done when: unit tests for both backends (bytes + mtime round trip), trash refusal (write refused, file untouched), memory cap refusal, record survives a reload, changed-file refusal, occupied path refused (D-019), inverse rotate undo; GUI proof crop -> u restores the original bytes + mtime; ships as 0.6.2 |
| T-024 | done 0044 | S | Configurable companions (`[cull] companion_exts`) | D-056, owner 2026-10-06 | The owner's JSON sidecars (`image-1245.json`, `image-1245.jpeg.json`) travel with the image on move / copy / trash / undo. Default = the built-in list + json; same-stem and full-name forms for xmp + json. done when: parser + warnings tests, companions tests for both JSON names, never another image; ships with T-020 in 0.6.2 |
| T-029 | done 0047 | M | Undo history + redo | D-061, owner 2026-10-07 | Session stack of cull ops + edits, `[undo] depth` (default 100), `U` redo, detached entries after a folder switch, memory records share one budget. done when: history / cull / edit redo tests, real-trash test, GUI proof, ships as 0.6.4 |

## v0.7 CLI batch
| id | status | size | title | source | what |
|----|--------|------|-------|--------|------|
| T-006 | done 0049 | M | Batch-use research sweep + ranked cut list | D-014, D-054, D-055 | RESEARCH_batch-uses.md (8414e05); owner ruling D-064..D-068 |
| T-007 | done 0050 (produce family; organize flags land with T-031) | L | CLI batch front-end | D-014, D-054, D-066 | `blik <subcommand>` over blik-core ops + encoders. PRODUCE commands: `-o DIR` required, sources untouched, collisions ` (n)`; ORGANIZE commands: dry run by default, `--apply`, undo log + `blik undo LOG` (D-066); aggregate summary on exit. done when: DESIGN section + tier ruling, then tests on generated images |
| T-002 | done 0050 (CLI) + 0052 (GUI) | M | Shrink / resize (core op: GUI key + CLI) | D-003, D-035, D-036, D-054, D-064, D-067 | One blik-core resize op (fast_image_resize, orientation baked in); `--max-size` searches the turbojpeg quality for a byte budget, `--fill WxH` centre-crops to the aspect; metadata kept (D-067). The GUI writes the current image (JPEG re-encodes - tier 3 policy question first, PNG exact), the CLI writes into `-o DIR`. done when: a ruled policy + tests + GUI proof, mtime updates |
| T-003 | done 0050 (CLI) + 0052 (GUI) | M | Format convert (core op: GUI key + CLI) | D-003, D-014, D-054, D-064, D-067 | One blik-core convert op to jpeg / png / webp (lossless) / avif (the linked ravif); animated input refused + counted unless `--first-frame` (D-067); GUI writes next to the image, CLI into `-o DIR`. done when: collision rule (D-019) + round-trip tests per target |
| T-031 | open | M | Rename by capture date + date folders (organize) | D-055, D-064, D-066, D-067 | EXIF DateTimeOriginal -> CreateDate (kamadak-exif), pattern `%Y%m%d_%H%M%S` configurable, undated skipped + counted (`--mtime-fallback`), date folders `%Y/%m/%d` configurable; companions travel; dry run / `--apply` / undo log. done when: tests on generated EXIF files incl. collisions, companions, undated, undo-log round trip |
| T-032 | open | M | Strip metadata + lossless auto-orient (produce) | D-064, D-067 | Strip: JPEG APPn / COM marker filter without re-encode (ICC kept unless asked), PNG text / eXIf chunks; groups selectable (GPS, all). Auto-orient: `edit::write_transform` with no view rotation, D-038 fallback rule for batches. done when: byte-level tests (pixels untouched, chosen markers gone, ICC kept) |
| T-033 | open | M | `blik check DIR` + folder stats (read-only) | D-064 | Spike S12 first: truncated / bit-flipped fixtures through each decoder - which report damage and which pad silently. Then check = ok / damaged / unsupported counts + damaged paths; stats = formats, sizes, pixel and date ranges, cameras, undated count. done when: S12 PASS, tests on generated damaged files |
| T-042 | open | S | Shrink size prompt + settings dialog (GUI) | D-070, owner 2026-10-07 | alt+s uses `[batch] shrink_size` with no prompt; later: an optional typed size prompt (default prefilled) and a small settings dialog for the `[batch]` defaults. done when: owner ruling on the dialog, then key + GUI proof |
| T-004 | open | S | `[edit] crop_aspect_ratios` config list | journal 0032 open question | Make the builtin crop aspect list configurable; unruled nicety, owner decides first. done when: owner ruling, then key + parser test |
| T-005 | open | M | Bulk rotate / flip over marks - research | D-043, D-054 | Research only: how other tools confirm mixed aligned / unaligned sets. done when: findings in a RESEARCH file, PROPOSED line for the owner |
| T-025 | open | S | Leaner builds - research | D-059, owner 2026-10-07 | Measure binary size and idle / browsing RSS of core, standard, full and a pure-Rust build; say plainly what each saves (expectation: RSS barely moves - the 155 MB toolkit floor, D3; levers are S10 `--no-gpu` and O-7). done when: numbers in BENCHMARKS or a RESEARCH section + a PROPOSED line |
| T-027 | open | M | Build tiers in Cargo + PKGBUILD + Makefile | D-059, D-060 | Cargo features for the standard pieces (tree, edit, svg, anim) over a core build; `pure-rust` preset; dist/PKGBUILD `_features=` presets (default full); `make test-minimal`, `make test-features` (cargo-hack). done when: core / standard / full / pure-Rust all build and test, the PKGBUILD documents the presets |
| T-028 | open | S | `?` key help overlay | owner 2026-10-07 | Every binding of the live keymap for the current mode, grouped; Esc / `?` closes. done when: keymap-listing unit test + GUI proof |
| T-026 | open | M | Spike S11 burst / similar grouping | D-058, R-10 | spikes/burst/: group by capture-time gap (EXIF incl. sub-seconds), split / merge by perceptual hash (dHash Hamming); generated bursts + an owner-run pass on real ones (aggregate counts only). done when: RESULTS.md Verdict PASS or FAIL with false-merge / false-split rates |

## v0.7.x later batch (D-065, after v0.7.0)
| id | status | size | title | source | what |
|----|--------|------|-------|--------|------|
| T-034 | open | S | Fix wrong extensions + RAW+JPEG split (organize) | D-065, D-066 | Magic-byte sniff -> rename to the real extension; RAW halves of RAW+JPEG pairs into `RAW/`. done when: tests on generated mislabelled files and pairs, dry run / undo log |
| T-035 | open | M | Duplicate finder | D-065, D-058 | Exact (size then hash) + near-duplicates (image_hasher); threshold shared with S11 (T-026). done when: S11 verdict, then tests on generated near-copies; report only, aggregate output |
| T-036 | open | M | Pack to CBZ + PDF (produce) | D-065, D-068 | CBZ: zip with stored entries, zero-padded natural order; PDF: lopdf, JPEG pages without re-encode. done when: archives open in a reader / pdfinfo, tests on generated pages |
| T-037 | open | M | Contact sheet (produce) | D-065, D-068 | Thumbnail grid + filename labels (ab_glyph + a bundled font). done when: golden-image test on generated thumbnails |
| T-038 | open | S | Lossless JPEG optimize + PNG squeeze (produce) | D-065, D-068 | turbojpeg `optimize` / `progressive` with all markers copied; oxipng crate (CLI features off), full tier. done when: pixels identical, metadata kept, size never grows (else the original is copied) |
| T-039 | done 0054 | M | Lossy WebP output (stills; D-072) | D-065, D-068, D-072, owner H-13 | Pulled forward 2026-10-07 into v0.7.0 (D-073): system libwebp via an own FFI + pkg-config, feature `libwebp`; lossy at `[batch] webp_quality` 80 by default, `--lossless` / chooser `W`; EXIF + ICC in the RIFF container; without the feature lossless + a note. Animated = T-043. done when: see journal 0054 (lossy PSNR floor, lossless exact, chunk order, chooser `W`, config) |
| T-043 | open | M | Animated WebP output (GIF / animated WebP -> animated WebP) | D-068, D-072 | Split from T-039 (2026-10-07): libwebp's animation encoder (WebPAnimEncoder, libwebpmux) behind the `libwebp` feature. done when: round-trip tests incl. frame count and delays |
| T-040 | open | M | JPEG XL view + `cjxl` recompress hook | D-065, D-068, D-051 | jxl-oxide decoder with fixture tests (D-051); `blik recompress` = argv hook `cjxl --lossless_jpeg=1` into `-o DIR`, `djxl` restore; refusal when the tool is missing; PKGBUILD optdepends libjxl. done when: decode fixtures pass, hook round trip restores identical JPEG bytes |
| T-041 | open | M | Convert to sRGB | D-065 | With the v0.9 colour-management work: embedded ICC -> sRGB (moxcms or lcms2), spike first. done when: spike PASS, then tests with a wide-gamut fixture |

## v0.8 table stakes + perf debts
| id | status | size | title | source | what |
|----|--------|------|-------|--------|------|
| T-021 | open | M | Open with / external editors | D-046, D-040 | `[open_with]` argv entries with `{path}`, keys open_with_1..9, "Open with..." menu incl. xdg image/* apps, xdg-open default, reload on change, in-place or on a copy; commented presets satty / swappy / GIMP / Krita / Inkscape / Patchy. done when: argv build + desktop-file parse unit-tested, GUI proof with satty edit -> reload |
| T-008 | open | S | Clipboard copy | D-041 | Pipe the current image (or path) to a configurable `copy-command`, default wl-copy. done when: config key + test of the argv build + GUI proof |
| T-009 | open | S | Fullscreen toggle with its own fit | D-024, ROADMAP v0.8 | done when: command + default bind + GUI proof |
| T-010 | open | S | Chessboard background for transparency | D-024 | done when: config switch + GUI proof on an alpha PNG |
| T-011 | open | S | Drag-and-drop a file into the window to open it | D-024 | done when: dropping a file loads it, GUI proof |
| T-012 | open | M | Resume last session (folder + cursor) | D-024 | O-5-lite in the state dir, no DB. done when: restart restores folder + cursor, opt-out key |
| T-013 | open | S | Nearest / linear filter toggle | D-024 | done when: command + GUI proof at 400% |
| T-014 | open | S | Magic-byte format sniffing | D-024, RESEARCH_Loupe | done when: a misnamed file decodes, unit test |
| T-015 | open | L | On-disk freedesktop thumbnail cache | D-013, O-4 | done when: grid reads + writes the shared cache, peak RSS re-measured on the owner's go |
| T-016 | open | M | Startup cost tuning | D2, D-029, O-13 | After T-017. done when: window maps under 100 ms on this rig (`--verbose` stamps + `--quick`) |

## v1.0 gate
Order: T-030 audit -> T-017 drop eframe -> R-7 slow box (H-4) -> T-022 full bench (D-063).
| id | status | size | title | source | what |
|----|--------|------|-------|--------|------|
| T-030 | open | L | Pre-v1.0 deep audit | owner 2026-10-07, D-063 | Every feature this cycle surfaced a bug found while building something else (T-001 HEIF, the cull undo freeze, the 0.6.3 trash slowdown, the selftest relative path, README drift). Read-through with evidence: every file op (cull, trash ids, companions, edit undo, history, D-019), panic paths, error messages, config strictness, hot-path blocking calls on the UI thread, docs vs behaviour, the D-nnn ledger vs the code. done when: findings list with evidence, each fixed or a TASKS row - BEFORE the T-022 full bench run (the bench measures the code that ships) |
| T-022 | open | M | Full-bench image matrix + panel idle sample | owner 2026-10-06 (H-2 review), D-049, T-001 | Today: g80-jpeg (16 MP camera JPEG) + pics2 (tall PNG, small PNG, WebP). Add small / medium / huge (50+ MP) JPEG, AVIF, HEIC, animated GIF, SVG and a ~10k-file folder (scan, grid, thumbs), generated from the g80 photos (gitignored, SET.toml tracked; a viewer without a format = n/a); a bench mode for idle CPU with the tree panel open (D-049, not measured in the 0.6.0 quick run); a display-free decode check over the format set (would have caught T-001). done when: owner-ruled set list, generator script, SET.toml files, the panel-idle mode, all used by the v1.0 full run |
| T-023 | open | S | Packaging driver Makefile -> justfile | make-dist.md 7b, D-052 | Rust projects drive packaging with a justfile (`just dist`); blik's Makefile is listed drift. Move every target (standard.just for docs-check / hook) and every `make ...` reference in CLAUDE / docs. done when: `just` lists the same targets, `just dist` passes its guards, docs say `just`, Makefile deleted |
| T-017 | open | M | Drop the vendored eframe | O-7, D3 | When an eframe release carries PR #8398: crates.io eframe, `ui()` -> `update()`, re-measure occluded CPU. done when: vendor/eframe deleted, idle + occluded 0% re-measured |
| T-018 | open | S | EXIF pixel-dimension tags after edits | D1, S9 finding 5 | Ruled "not patched in v1"; revisit only if a tool is seen trusting them. done when: owner ruling to patch or close |
| T-019 | open | L | `--no-gpu` low-VRAM fallback (S10 first) | D-047, D4, R-9 | Tier 3: spike S10 measures blik's VRAM per process (/proc/<pid>/fdinfo drm-memory-vram) and compares a softbuffer CPU renderer vs the wgpu UI on Mesa lavapipe (idle, zoom, RSS, VRAM 0); then build the winner in v0.8. done when: S10 RESULTS Verdict + the flag ships with a GUI proof showing 0 VRAM |
