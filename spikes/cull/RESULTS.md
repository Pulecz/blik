# Cull spike: RESULTS

**Verdict: PASS.** The mutable list-model + id-keyed prefetch keeps idle 0.0% (reactive), and
trash/undo/move/collision/batch/permanent all round-trip correctly on the sandbox (12/12 headless selftest
checks + a GUI input-path check). The v0.2 cull data-model + file-ops shape is de-risked; write the app code
fresh, adopting the takeaways below.

## Risk
Prove the v0.2 cull SHAPE before app code: a mutable playlist with stable IDs + an id-keyed prefetch over it
(replacing the frozen `Arc<[Source]>` + index-keyed cache) that keeps the reactive ~0%-idle bet, plus trash
+ single-level undo, move-to-target with collision + cross-fs safety, and marks/batch.

## Environment
- Box: 32-core; sway; Vulkan via radv. RELEASE build, run directly.
- Data: `gen_cull_sandbox.sh` throwaway sandbox (40 dummy PNGs + `.blik-cull-sandbox` sentinel + target_1..3
  + a seeded `img_001.png` collision in target_1).
- `trash` crate 5.2.6.

## Results (headless `--selftest` = deterministic; idle = measure.sh; GUI input = one wtype key)
| check | expected | got |
|-------|----------|-----|
| nav after culls (id vs index) | consistent list, correct image | PASS (remove/restore keeps stable id) |
| idle CPU at rest | ~0% | 0.0% (measure.sh; no repaints - reactive) |
| trash + undo round-trip | XDG trash; restore re-inserts at old index | PASS (trash::os_limited restore) |
| move + name collision | `img_001 (1).png` | PASS |
| cross-fs EXDEV copy+delete | falls back (if a 2nd fs is used) | code present; NOT exercised (same fs) |
| batch trash over marks | all trashed; one undo restores all | PASS (trash 3 -> undo 3) |
| permanent (Shift+Delete) | removed, no undo | PASS |
| GUI input path | key -> command -> file op | PASS (wtype fired a real `CULL trash`) |

12/12 headless checks PASS; idle 0.0%. (wtype GUI-key injection was flaky + leaks keys into the focused
window - the headless `--selftest` is the authoritative functional proof; wtype only confirmed the input
path once.)

## Decision
<PASS -> the app-code v0.2 rewrite adopts: a stable-id list-model; an id-keyed prefetch reworked from
blik-core/prefetch.rs; a fileops module (trash crate + collision + EXDEV + single-level undo); marks by id.
FAIL -> what broke (prefetch rework cost idle? undo-restore fragile? collision/EXDEV wrong?) + the fix.>

## Gotchas found
- **Undo-restore does a full `trash::os_limited::list()`** and matches on original path + newest
  `time_deleted`. This is O(whole XDG trash) and gets slow as the trash fills - app code should keep the
  `TrashItem` handle returned/derivable at delete time and restore THAT, rather than re-listing. (This also
  made a wtype test race a `kill`.)
- **EXDEV is hardcoded as `18`** (Linux) for the cross-filesystem fallback; app code should use a portable
  source for the errno (or just always try rename, then copy+delete on any rename error that is a
  cross-device signal).
- **`remove_at` gives auto-advance for free**: removing at the cursor slides the next item into the cursor
  slot (DESIGN's "then advances"), with a clamp at the end.
- **Batch undo must reinsert in reverse** so ascending original indices land correctly.
- egui: mapped both `Delete` and `Backspace` to trash; `Shift+Delete` = permanent via `modifiers.shift`.
- **wtype key-injection is unsafe for GUI testing** (delivers to the focused window; leaks into the user's
  session if focus is wrong) - the headless `--selftest` is the right tool.

## App-code takeaways (fold into DESIGN + journal on verdict)
- DESIGN gaps this spike closes with concrete choices: undo-restore mechanism (trash::os_limited match on
  original path, most-recent), collision policy (` (n)` rename), cross-fs (EXDEV copy+delete),
  permanent-delete = no undo. These want an O-* (cull mechanism) + an R-* (destructive-op data loss).
- The prefetch rework: id-keyed cache + a live `id -> path` map, `forget(id)` on trash/delete, `repath(id)`
  on move; window computed by id over the mutable list. Re-verify D-5b in app code.
