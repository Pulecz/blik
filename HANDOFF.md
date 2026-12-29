# blik - HANDOFF

Onboarding for a fresh session: what is carried in-head, plus a self-test. Do the self-test
first; if any item fails, stop and fix your understanding before touching anything.

## What blik is
A fast, keyboard-driven image VIEWER + light file-operations ORGANIZER for Linux/Wayland.
Views, riffles, culls. NOT a raster editor, NOT a DAM. Full scope: DESIGN.md sections 1-2.

## Where status and work live (since 2026-10-06, journal 0033)
- Current status: CLAUDE.md "Status" paragraph. Release history: ROADMAP.md milestones and
  the journal (docs/journal/, JOURNAL.md index). The long status log this section used to
  carry was deleted then - every line of it is in a journal entry.
- One line again since 2026-12-27 (D-508): the branch `next` went into `main`, and 0.7.0 does not go out by itself. The
  public one is 0.8: 0.8.3 is built, with every package and the Windows zip tried (D-458, T-616), and more comes into it
  first (D-515 to D-518);
  left are the copy, auditer and the owner's push (docs/public-release.md). The ids T-596 to T-599, D-493 to D-495 and
  journals 0568, 0569 are 0.7.0's.
- What the friend's branch `macos` brought (merged 2026-12-29, D-515) is DESIGN 61; its audit, at
  the end of this file, leaves it entry by entry with T-621 to T-626.
- LLM work queue: TASKS.md. Owner queue (package tests, real-folder runs, decisions):
  TODO_human.md. Rulings: DESIGN "Decisions ledger" (D-nnn).
- Read order and commands: CLAUDE.md.

## Knowledge carried in-head, not obvious from the repo
- Origin: the owner is dissatisfied with existing viewers. mpv *.png is fast but dumb;
  xnviewmp is powerful but slow/closed; GIMP/Krita are editors. swayimg (C, Wayland, no
  toolkit) is the closest usable tool and the main thing to learn from. IrfanView is the
  reference feel.
- The dominant real-world action is riffling next/next/next through a folder - hence the
  lazy-load + prefetch obsession (principle 2).
- The organizer is FILE OPERATIONS, not metadata. Culling = move files to target folders by
  keypress.
- GUI toolkit was chosen by spike S1 = egui/eframe on wgpu (crates.io eframe 0.37.0 since
  0.6.103, T-292; 0.36.2 first carried the PR #8398 Wayland occluded-CPU fix; blik vendored
  it until T-017, D-212). blik-core stays toolkit-agnostic (R-1) so a future
  TUI/softbuffer front-end can reuse it.
- The reusable decode crates (image, fast_image_resize, kamadak-exif, libheif-rs, resvg,
  thumbhash, notify, sqlx) were chosen on their own merit, not copied from any other
  project.
- Spike code is throwaway reference. Lift patterns and numbers into DESIGN + journal 0000;
  never copy a spike file into app code as v0.1.
- Four doors that new code goes through since the security read (DESIGN 52; tests/one_door.rs fails
  on a way around): a file is opened by `os.rs`, what goes to libmpv or ffmpeg is a `Playable`,
  `println!` is blik's own and prints one plain line (`print_text!` for several), a wait of a
  float comes from `units::wait`. A decoder asks `check_need` before it starts.

## Audit of 2026-12-27: 33 entries, 8 repaired
A read of the whole repo at `4a85aaa1` (branch `macos`; what it finds is in `main`'s code too). Then each one was run on
Arch Linux ARM, in a VM: a debug build, real libmpv 0.42, a headless sway. The entries hold 36 findings: 33 were
reproduced, 2 in part (22, 29), 1 is for Windows only (14). Paths are below `crates/`; `core` is `blik-core/src`,
`gui` is `blik/src`. The numbers of the repaired ones are gone from the list: 1, 2, 3, 5, 6, 7, 28 and 31 (T-621,
journal 0582). The others are T-622 to T-626.

Must fix: a file is lost, a wrong one is changed, or the result is plainly wrong.
4. **An Ultra HDR photo has a grey thumbnail** (`core/jpeg_thumb.rs:239-286`, `core/check.rs:297-356`). Its gain map is
   listed like a preview and is taken for one; with `thumb_cache` the grey picture also goes to the cache that file
   managers read. Fix: keep the entry's type and take only large thumbnails (`attr & 0xFF0000 == 0x010000`). Shown with
   a file made for the test: try a real phone photo first. Wrong pictures already in the cache stay until they are
   cleared.

Should fix.
8. **A quit cuts off exports** (`gui/app/quit.rs:35-40`). `writing()` lacks `export`, `save_rx` and the `png_backs`
   jobs. Fast disk: 2 to 6 of 8 files, no word about it. Slow disk: up to one cut file per job, under its final name.
   Fix: add the three, and let a second quit end a long export, as for videos.
9. **A failed "Save a copy" leaves a cut file** (`core/save.rs:55-75`), and the next try says that the name is taken.
   Fix: remove the file on a write error, never on AlreadyExists, and sync, as `fileops::write_new_retrying` does.
10. **The old picture stays after an edit** (`core/prefetch.rs:355-368`). u right after turning a large PNG: the screen
    stays turned, the file is not; F5 helps. Fix: the `in_flight` and `stale` of `core/thumbs.rs`, for both of a
    decode's results.
11. **A broken video stops the show** (`gui/video/threads.rs:77-140`). libmpv sends END_FILE with the reason error,
    nobody reads it: the slideshow and the collage wait for ever, black and without a word. On clip screens one broken
    reference keeps all tiles black, at 44 frames a second, even paused. Fix: read it (the reason error only), alert, go
    on; all three places.
12. **`blik check` calls whole files damaged** (`core/check.rs:106-129`): every .jxl while the JPEG XL module is
    missing, and pictures over `decode_max_mb`. Exit 1. Fix: a verdict "not checked", also on the libjpeg-turbo path.
13. **Flags before a subcommand are dropped** (`gui/app/flags.rs:178-192`). `blik -r check p` missed a damaged file
    below p and ended with 0. Fix: refuse any flag but `--config` there, once the word is known to be a command.
14. **`~/keep` on Windows becomes a folder named `~`** (`core/config/read.rs:1246-1260`, `core/batch.rs:906` and
    `:993`). Not run on Windows; Linux without HOME does just that. Fix: `os::home()` in all three.
15. **Many files freeze the window** (each file against every other). Delete with 10,000 marked: 17 s
    (`core/cull.rs:138-162`; 20,000: the planning alone 33 s). 5,000 files gone under a filter: 6 s
    (`gui/list_filter.rs:122-143`, the same in `core/watch.rs:311-323`). F2 on 20,000: 5.4 s (`gui/rename.rs:538-550`).
    Fix: one map or set before each loop; tried for the last two: 5 ms and 0.2 s. `--verbose` does not show the first
    one, it starts to count after it.
16. **Stars are lost after F2** (`gui/list_filter.rs:370-381`, `gui/rename.rs:538`), and files that join count as
    unrated, until the folder is opened again; alt+d finds no near duplicates. Fix: read what the map lacks and merge
    it.
17. **One folder that cannot be made ends datefolders** (`core/organize.rs:918-927`). A file named `2026` is in the way:
    the run stops half-way, and u takes back the action before it. Fix: count it as that file's failure and go on.
18. **The list is emptied when the folder goes during an overflow** (`gui/folder_watch.rs:122`), with its marks and no
    alert, in any order of the two. Fix: no rescan when `root_gone` or the folder is not there; and a rescan that finds
    nothing where files were counts as "gone", because the mount folder stays after an unmount.
19. **Collage, spread and compare keep a coarse picture** (`gui/collage.rs:529-541`, `gui/spreads.rs:243`,
    `gui/compare.rs:20` and `:449`), after a start in a small window that then grows. Compare past 200 %: one pane has
    hard pixels, the other is smooth. Fix: the uploaded size and `want_nearest` in those keys.
20. **Code that nothing needs**, about 38 lines: `BUILT_IN` (`core/plugin.rs:15-28`), `compare::auto_split`,
    `Playlist::invert_marks`, and `next_is_redraw` (`gui/video/stills.rs:372-386`, a copy of `calls::next_frame_flags`).
    Mind the doc links in `core/compare.rs` and the row in `docs/unsafe-inventory.md`.
21. **One mount with a name that is not UTF-8 breaks Delete everywhere.** The `trash` crate 5.4.0 panics while it reads
    the mounts: Delete and alt+r fail in every folder, alt+r leaves a `.blik-tmp` file. blik's own two reads fail as
    well (`core/tree.rs:624-643`, `mount_of` in `core/fileops.rs`). Rare. Fix: catch the panic around the crate's call
    and report it; read the table as bytes, with one decoder in place of two.

Small.
22. GIFs with delay 0 play at 50 frames a second (`core/decode.rs:987-994`); ffmpeg takes 10. Unchecked: what browsers
    do at 10 ms.
23. `"-"` and `"="` as keys are taken without a warning and never fire, nor do `'`, `\`, the backtick and F13
    (`core/input/key.rs:62-98`); `minus` and `equals` work.
24. A video of half a second or less holds the collage slideshow for ever (`gui/collage_video.rs:300-308`).
    `seeks_ended() > 1` is right for two frames and more; a video of one frame needs its own rule, it never loops.
25. A video whose name is not UTF-8 does not play: viewer, collage and tiles (`gui/video/player.rs:384-404`).
26. Reorder mode: a tile that closes or moves shifts the picks to other tiles (`gui/video_tiles.rs:750-1066`).
27. After `loadlist` on a tile's socket, its `i` panel and `shown` event tell of the old list
    (`gui/video_tiles/socket.rs:491-503`).
29. The undo of a bulk turn runs on the window's thread (`gui/app/edits.rs:431-515`): 0.4 s for 1,000 files on a RAM
    disk; not measured on a real one.
30. The window draws without end while a `[clipboard]` program stays in the foreground (`gui/app/frame.rs:457-472`).
32. A quit does not wait for a controller that reads slowly, once any client has left (`gui/ipc.rs:287-312`).
33. `blik NAME` from inside the folder, or a RAW beside its JPEG, asks the disk for every file before the window opens
    (`gui/app/args.rs:64-73`): 10,002 calls, 8 s at 0.8 ms each.

Not read: most of `chrome.rs`, `dialog.rs`, `style.rs` and the tiles' drawing, `video/ffi.rs` against libmpv's headers,
the fuzz targets, `scripts/`, `spikes/`; MANUAL.md was not held against every setting.
A lead, not looked at in blik: when mpv's default scaler enlarges an HDR video, the pixels beside a bright edge come out
nearly black, and how dark changes from frame to frame. Measured in libmpv 0.42's output on macOS, outside blik;
`scale-antiring=1` ends it there. It is not the black line that a tester saw run with a moving bar: that one was also
there on a bar drawn without mpv or HDR, and gone when the film stood still.

## Self-test (answer before working)
1. Is blik allowed to do brightness/contrast in v0? (Answer: no - D-003, structural only;
   maybe later.)
2. Where does a per-tool competitive finding get recorded, and where does the resulting
   verdict go? (Answer: finding -> RESEARCH_<tool>.md, a LIVING inventory with a `Last
   verified:` header (unfrozen 2026-08-29); verdict -> DESIGN feature catalog. A code change
   that flips a `blik:` status line in a RESEARCH file updates it in the same commit.)
3. Which GUI toolkit does blik use? (Answer: egui/eframe on wgpu - crates.io eframe 0.37.0
   (T-292); 0.36.2 first carried the PR #8398 Wayland occluded-CPU fix (vendored until
   T-017) - decided by spike S1 (D-005). blik-core
   stays toolkit-agnostic so a TUI/softbuffer front-end can follow; the app paints one
   full-rect canvas via the fork's `ui()`. S6 proved `egui::Panel::left(..).show(ui, ..)` +
   `CentralPanel` work inside that root `Ui` - there is no `SidePanel` in egui 0.36 - which
   is how v0.5 added the tree panel: `crates/blik/src/tree.rs` paints the panel,
   `App::content` in app/picture_view.rs paints the viewer / grid into the `CentralPanel`; where
   what lies: DESIGN section 4 and `just code-map`.)
4. Can you run a 50k-image scan benchmark yourself and paste the numbers? (Answer: not on
   the owner's REAL folders - write the code + exact command, the owner runs it and reports.
   Bounded, self-exiting checks on a sandbox - unit tests, `--selftest*` on generated
   images, a fullscreen GUI capture driven by swaymsg + wtype + grim - you run yourself.)
5. What does blik store per image on disk for tags/ratings? (Answer: nothing by default;
   opt-in CENTRAL SQLite only. No per-file sidecars - D-002.)
6. The owner must run a package test before a tag. Where does that request go, and what
   happens to it afterwards? (Answer: an `H-n` item in TODO_human.md with the exact
   commands and what to report back; when the owner confirms, the agent tags and DELETES
   the item in the commit that records the result - TODO_human is a queue, not a log.)
