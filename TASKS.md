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
| T-020 | next | M | Undo for destructive edits (crop, lossy re-encode) | D-048 | Single-level undo on `u` shared with cull; `[edit] undo = "trash"` default / "memory" / "off"; lossless rotate/flip undo = inverse transform. Status: next. done when: unit tests for both backends, trash refusal (write refused, file untouched), occupied path refused (D-019), trash undo after a restart; GUI proof crop -> u restores the original bytes + mtime |

## v0.6.x structural edit (remaining slices)
| id | status | size | title | source | what |
|----|--------|------|-------|--------|------|
| T-002 | open | M | Resize write-back | D-003, D-035, D-036 | Resize the current image on disk (JPEG re-encodes - tier 3 policy question first, PNG exact). done when: a ruled policy + tests + GUI proof, mtime updates |
| T-003 | open | M | Format-convert write-back | D-003, D-014 | Convert the current image to another format next to it. done when: ruled target list + collision rule (D-019) + tests |
| T-004 | open | S | `[edit] crop_aspect_ratios` config list | journal 0032 open question | Make the builtin crop aspect list configurable; unruled nicety, owner decides first. done when: owner ruling, then key + parser test |
| T-005 | open | M | Bulk rotate / flip over marks - research | D-043 | Research only: how other tools confirm mixed aligned / unaligned sets. done when: findings in a RESEARCH file, PROPOSED line for the owner |

## v0.7 CLI batch
| id | status | size | title | source | what |
|----|--------|------|-------|--------|------|
| T-006 | open | M | Processing + compression research sweep | D-014, ROADMAP v0.7 | The ImageMagick / G'MIC / oxipng / mozjpeg sweep that refines the native op list. done when: RESEARCH file(s) with PROPOSED lines ruled in DESIGN |
| T-007 | open | L | CLI batch front-end | D-014 | Thin CLI over blik-core structural ops + encoders. done when: DESIGN section + tier ruling, then tests on generated images |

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
| id | status | size | title | source | what |
|----|--------|------|-------|--------|------|
| T-022 | open | M | Full-bench image matrix + panel idle sample | owner 2026-10-06 (H-2 review), D-049, T-001 | Today: g80-jpeg (16 MP camera JPEG) + pics2 (tall PNG, small PNG, WebP). Add small / medium / huge (50+ MP) JPEG, AVIF, HEIC, animated GIF, SVG and a ~10k-file folder (scan, grid, thumbs), generated from the g80 photos (gitignored, SET.toml tracked; a viewer without a format = n/a); a bench mode for idle CPU with the tree panel open (D-049, not measured in the 0.6.0 quick run); a display-free decode check over the format set (would have caught T-001). done when: owner-ruled set list, generator script, SET.toml files, the panel-idle mode, all used by the v1.0 full run |
| T-023 | open | S | Packaging driver Makefile -> justfile | make-dist.md 7b, D-052 | Rust projects drive packaging with a justfile (`just dist`); blik's Makefile is listed drift. Move every target (standard.just for docs-check / hook) and every `make ...` reference in CLAUDE / docs. done when: `just` lists the same targets, `just dist` passes its guards, docs say `just`, Makefile deleted |
| T-017 | open | M | Drop the vendored eframe | O-7, D3 | When an eframe release carries PR #8398: crates.io eframe, `ui()` -> `update()`, re-measure occluded CPU. done when: vendor/eframe deleted, idle + occluded 0% re-measured |
| T-018 | open | S | EXIF pixel-dimension tags after edits | D1, S9 finding 5 | Ruled "not patched in v1"; revisit only if a tool is seen trusting them. done when: owner ruling to patch or close |
| T-019 | open | L | `--no-gpu` low-VRAM fallback (S10 first) | D-047, D4, R-9 | Tier 3: spike S10 measures blik's VRAM per process (/proc/<pid>/fdinfo drm-memory-vram) and compares a softbuffer CPU renderer vs the wgpu UI on Mesa lavapipe (idle, zoom, RSS, VRAM 0); then build the winner in v0.8. done when: S10 RESULTS Verdict + the flag ships with a GUI proof showing 0 VRAM |
