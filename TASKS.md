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
| T-006 | next | M | Batch-use research sweep + ranked cut list | D-014, D-054, D-055 | For each owner use - shrink for web, archive recompress, format convert, strip metadata, animated GIF -> WebP/AVIF, PNG / screenshot squeeze, auto-orient lossless, rename by capture date, sort into date folders, to sRGB, contact sheet, fit/crop to aspect, integrity check (`blik check DIR`), size-budget encode, lossless JPEG optimize, fix wrong extensions, RAW+JPEG pair split, folder stats, pack to CBZ / PDF - how ImageMagick / libvips / oxipng / mozjpeg / jpegli / exiftool / gallery tools do it, which crate blik would use, what it costs. done when: RESEARCH file with one PROPOSED line per use (v0.7.0 / later / extra (O-15) / out, spike needed y/n), owner-ruled in DESIGN. Findings: RESEARCH_batch-uses.md (2026-10-07), ruling pending |
| T-007 | open | L | CLI batch front-end | D-014, D-054 | `blik <subcommand>` over blik-core structural ops + encoders; `-o DIR` required, sources untouched, collisions ` (n)`. done when: DESIGN section + tier ruling, then tests on generated images |
| T-002 | open | M | Resize (core op: GUI key + CLI) | D-003, D-035, D-036, D-054 | One blik-core resize op; the GUI writes the current image (JPEG re-encodes - tier 3 policy question first, PNG exact), the CLI writes into `-o DIR`. done when: a ruled policy + tests + GUI proof, mtime updates |
| T-003 | open | M | Format convert (core op: GUI key + CLI) | D-003, D-014, D-054 | One blik-core convert op; GUI writes next to the image, CLI into `-o DIR`. done when: ruled target list + collision rule (D-019) + tests |
| T-004 | open | S | `[edit] crop_aspect_ratios` config list | journal 0032 open question | Make the builtin crop aspect list configurable; unruled nicety, owner decides first. done when: owner ruling, then key + parser test |
| T-005 | open | M | Bulk rotate / flip over marks - research | D-043, D-054 | Research only: how other tools confirm mixed aligned / unaligned sets. done when: findings in a RESEARCH file, PROPOSED line for the owner |
| T-025 | open | S | Leaner builds - research | D-059, owner 2026-10-07 | Measure binary size and idle / browsing RSS of core, standard, full and a pure-Rust build; say plainly what each saves (expectation: RSS barely moves - the 155 MB toolkit floor, D3; levers are S10 `--no-gpu` and O-7). done when: numbers in BENCHMARKS or a RESEARCH section + a PROPOSED line |
| T-027 | open | M | Build tiers in Cargo + PKGBUILD + Makefile | D-059, D-060 | Cargo features for the standard pieces (tree, edit, svg, anim) over a core build; `pure-rust` preset; dist/PKGBUILD `_features=` presets (default full); `make test-minimal`, `make test-features` (cargo-hack). done when: core / standard / full / pure-Rust all build and test, the PKGBUILD documents the presets |
| T-028 | open | S | `?` key help overlay | owner 2026-10-07 | Every binding of the live keymap for the current mode, grouped; Esc / `?` closes. done when: keymap-listing unit test + GUI proof |
| T-026 | open | M | Spike S11 burst / similar grouping | D-058, R-10 | spikes/burst/: group by capture-time gap (EXIF incl. sub-seconds), split / merge by perceptual hash (dHash Hamming); generated bursts + an owner-run pass on real ones (aggregate counts only). done when: RESULTS.md Verdict PASS or FAIL with false-merge / false-split rates |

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
