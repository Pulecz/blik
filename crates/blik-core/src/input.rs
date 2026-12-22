//! The command-indirection input architecture (DESIGN O-1). Keys map to named `Command`s through a
//! per-`Mode` `Keymap`; a front-end translates its own key events into a toolkit-agnostic `KeyChord`, looks
//! up the command, and executes it. This lives in blik-core (not the egui bin) so a future TUI front-end
//! reuses the same commands + config (R-1, D-006).
//!
//! Scope: single-key chords with modifiers, two wired modes (Viewer + Grid, v0.3), TOML override. Deferred
//! (the types leave room): multi-key chord sequences + count prefixes, which-key, the command palette,
//! presets, and the Command (palette) mode.

use std::collections::HashMap;
use std::str::FromStr;

/// A direct pick of shift+o's order (T-332, DESIGN 36.3 item 1): the state by name, where shift+o
/// cycles through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrderPick {
    List,
    Sharpest,
    Colour,
    Time,
}

impl OrderPick {
    pub const ALL: [OrderPick; 4] = [
        OrderPick::List,
        OrderPick::Sharpest,
        OrderPick::Colour,
        OrderPick::Time,
    ];
}

/// A shipped theme by name for the session (T-332, D-324's three; `[colors]` stays over it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemePick {
    Dark,
    Black,
    Grey,
    HighContrast,
}

impl ThemePick {
    pub const ALL: [ThemePick; 4] = [
        ThemePick::Dark,
        ThemePick::Black,
        ThemePick::Grey,
        ThemePick::HighContrast,
    ];

    /// The shipped theme's name (`[ui] theme`).
    pub fn theme(self) -> &'static str {
        match self {
            ThemePick::Dark => "dark",
            ThemePick::Black => "black",
            ThemePick::Grey => "grey",
            ThemePick::HighContrast => "high-contrast",
        }
    }
}

/// A named action the viewer can perform. Keys bind to these (not to functions directly), so rebinding is
/// data and every front-end shares one vocabulary. New actions are added here as features land.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Next,
    Prev,
    First,
    Last,
    /// The strip view (T-085, D-177): in a tall strip, a screen down (less a tenth) and at its bottom the
    /// next picture; on any other picture exactly `next`.
    ScrollPageDown,
    /// In a strip a screen up, at its top the previous picture; elsewhere `prev`.
    ScrollPageUp,
    /// In a strip its top; elsewhere `first`.
    ScrollTop,
    /// In a strip its bottom; elsewhere `last`.
    ScrollBottom,
    ZoomIn,
    ZoomOut,
    Fit,
    ScaleFit,
    ScaleFill,
    ScaleActual,
    ScaleWidth,
    ScaleHeight,
    RotateCW,
    RotateCCW,
    // --- write-back (v0.6): rotate/flip the FILE on disk (JPEG lossless / PNG re-encode; EXIF and the
    // view rotation are baked in, see `edit::write_transform`) ---
    WriteRotateCW,
    WriteRotateCCW,
    WriteFlipHorizontal,
    WriteFlipVertical,
    /// Export smaller copies of the marked images (else the shown one) into `[batch] export_dir`
    /// (v0.7, D-070): the GUI face of `blik shrink`.
    Shrink,
    /// Shrink with a typed size: a one-line prompt prefilled with `[batch] shrink_size` (N or WxH),
    /// Enter exports like [`Command::Shrink`] (T-042).
    ShrinkPrompt,
    /// T-337: `blik optimize` / `strip` / `orient` / `recompress` on the marked (else the shown)
    /// pictures, into the export folder as alt+s writes; a confirm line counts the files first.
    OptimizeMarked,
    StripMarked,
    OrientMarked,
    RecompressMarked,
    /// Open the format chooser, then export copies of the marked images (else the shown one) in the
    /// picked format (v0.7, D-070): the GUI face of `blik convert`.
    Convert,
    /// On a video, the video-tools chooser (T-118, T-120..T-122, D-197): cut the A-B range, save it
    /// as an animated WebP / GIF, turn the rotation flag, swap MKV / MP4, drop the audio, a sheet.
    VideoTools,
    /// Enter crop mode (viewer only): rubber-band + handles over the image, Enter writes the crop to
    /// disk (`edit::write_crop`), Escape cancels. While the mode is up it owns the keyboard.
    Crop,
    TogglePlay,
    /// Step one animation frame back / forward (mpv-style `,` / `.`), pausing playback. No-op on a still.
    FramePrev,
    FrameNext,
    ToggleInfo,
    /// On a video, mpv's own stats page on / off (shift+i, D-274; stats.lua's
    /// `display-stats-toggle`); `i` there is blik's info overlay, as on a picture.
    VideoStats,
    /// The next 3D LUT of the config folder's `luts/` over the shown picture, then none (T-093): a
    /// preview, never saved.
    LutNext,
    /// Focus peaking and clipping over the shown picture, on / off (T-092): a preview, never saved.
    PeakingToggle,
    /// T-461 (D-414): the loupe: off, panel, lens, off.
    Loupe,
    /// Toggle the timed slideshow (auto-advance every `[view] slideshow_secs`).
    ToggleSlideshow,
    /// Toggle between the single-image viewer and the thumbnail grid overview (Enter). From the grid it
    /// opens the selected cell in the viewer.
    ToggleGrid,
    /// Compare view (T-051, D-136): open with the shown picture as the reference, or close.
    CompareToggle,
    /// Swap the active and the reference pane.
    CompareSwap,
    /// The active picture becomes the reference; the active pane moves on to the next one.
    ComparePromote,
    /// While held: the reference drawn in the active pane's place at the same view.
    CompareBlink,
    /// Flip the split (side by side / stacked).
    CompareFlip,
    /// Unlink / relink the two panes' zoom and pan.
    CompareLink,
    /// Switch the link between same region and same pixel scale.
    CompareLinkMode,
    /// `a` (T-331, D-350): the active picture held as a new pane (four at most), the active pane on.
    ComparePin,
    /// shift+a: the active pane goes, the next one is active (two panes stay).
    CompareUnpin,
    /// ctrl+tab: the next pane is the active one; the pictures stay where they are.
    CompareNextPane,
    /// Collage (T-065, D-133, D-141): open over the folder or the marks, or close.
    CollageToggle,
    /// The next layout of `[collage] layouts`.
    CollageLayout,
    /// One picture more / fewer on a page (`[collage] count`; zoom while a picture is open full size).
    CollageMore,
    CollageFewer,
    /// The cursor to the neighbouring picture on the screen; left / right turn the page at its edge.
    CollageLeft,
    CollageRight,
    CollageUp,
    CollageDown,
    /// The next / previous page.
    CollagePageNext,
    CollagePagePrev,
    /// The collage slideshow between pages (all cells change) and rolling (one cell at a time).
    CollageSlideshowMode,
    /// The cursor's picture full size, and back to the collage.
    CollageOpen,
    /// Video tiles (T-161, D-226, DESIGN 25): the marked videos (else the folder's videos from the
    /// cursor on) as tiles, each its own mpv; again closes them.
    TilesToggle,
    /// The keyboard focus to the next / previous tile.
    TileNext,
    TilePrev,
    /// The keyboard focus to the neighbouring tile on the screen.
    TileLeft,
    TileRight,
    TileUp,
    TileDown,
    /// The focused tile fills the window, and back.
    TileFill,
    /// Close the focused tile; the last one quits blik (or returns to the viewer after shift+w).
    TileClose,
    /// The tiles' next layout: grid -> centre -> best (T-170, D-229).
    TilesLayout,
    /// The focused tile takes the layout's big place: best's first cell, centre's middle, grid's
    /// first (T-225, D-275).
    TileBig,
    /// The focused tile swaps places with its neighbour that way; the focus moves with it (D-275).
    TileMoveLeft,
    TileMoveRight,
    TileMoveUp,
    TileMoveDown,
    /// The focused tile the big one beside a column of the others, its share of the width one step
    /// larger: 1/2, 3/5, 2/3, 3/4, 4/5 (T-226, D-276).
    TileGrow,
    /// One step smaller; from 1/2 back to the layout.
    TileShrink,
    /// T-364 (D-358, D-363): any tile playing -> every tile paused; all paused -> every tile plays.
    TilesPauseAll,
    /// T-364 (D-363): `[video] tile_sound` flips between "focused" and "all" for the session.
    TilesSound,
    /// T-365 (D-359, D-363): the reorder mode: click the tiles in their new order; again leaves it.
    TilesReorder,
    /// T-388 (D-375): close every tile; under `[video] tiles_close_all_confirm` the first press asks.
    TilesCloseAll,
    /// Clip screens (T-216, D-291): the next / previous screen of `--clip-screens` or `loadlist FILE
    /// clip-screens`; without screens the key goes to the focused tile's mpv as before.
    ClipScreenNext,
    ClipScreenPrev,
    /// Clip screens' pick (T-219): the focused tile preferred / "no visible difference" on the screen
    /// shown, reported on the socket (`blik-clip-pick`) and to `--clip-picks FILE`; without screens
    /// the key goes to the focused tile's mpv as before.
    ClipPick,
    ClipPickSame,
    /// The slideshow interval `[view] slideshow_step` seconds longer / shorter (mpv's `[` / `]`).
    SlideshowSlower,
    SlideshowFaster,
    /// The slideshow order between in order and shuffled.
    SlideshowShuffle,
    PanLeft,
    PanRight,
    PanUp,
    PanDown,
    /// Step the scale mode forward / backward through `ScaleMode::CYCLE` (the `0` / `shift+0` keys).
    ScaleCycleNext,
    ScaleCyclePrev,
    // --- grid overview nav (v0.3) ---
    // Row/page moves of the grid cursor. The front-end resolves the actual index step against the runtime
    // column count (which core cannot know), so these carry no amount.
    /// Move the grid cursor one ROW up (same column, previous row).
    GridUp,
    /// Move the grid cursor one ROW down.
    GridDown,
    /// Move the grid cursor one PAGE up (one visible-rows worth).
    GridPageUp,
    /// Move the grid cursor one PAGE down.
    GridPageDown,
    /// The grid's cells one step (x1.25) larger, up to `[grid] cell`'s top (T-307, D-324).
    GridLarger,
    /// The grid's cells one step smaller, down to `[grid] cell`'s bottom.
    GridSmaller,
    /// The names under the grid's pictures on or off, as `[grid] name_format` says (T-514, D-422).
    GridNames,
    // --- cull (v0.2) ---
    /// Send the target(s) to the XDG trash (recoverable, undoable).
    Trash,
    /// Permanently delete the target(s) - the only non-undoable op.
    DeletePermanent,
    /// Undo the newest action in the history (cull op or on-disk edit, D-061).
    Undo,
    /// Redo what the last undo brought back (D-061).
    Redo,
    /// Toggle the mark on the current image.
    MarkToggle,
    /// Clear all marks.
    MarkClear,
    /// T-329 (D-341 R1): mark every picture from the last marked one to the shown one.
    MarkRange,
    /// T-329 (D-341 R1): flip every mark of the shown list (a filter's hidden pictures keep theirs).
    MarkInvert,
    /// T-463 (D-424): the marks inside the shown picture's burst swapped: mark the ones to keep, then this.
    BurstSwapMarks,
    /// T-463 (D-424): every burst in one cell, or all open again.
    BurstFold,
    /// T-164 (D-253): the list's order, then sharpest first (the folder pass measures it), then back.
    SortNext,
    /// T-328 (D-341 R5): the first picture of the next time group (in shift+o's time order).
    GroupNext,
    /// T-328 (D-341 R5): the first picture of the previous time group.
    GroupPrev,
    /// T-164 (D-253): mark every picture less sharp than the shown one (after the pass).
    MarkBelow,
    /// T-101 (D-271): mark every picture of a near-duplicate group but its sharpest (the pass first).
    MarkDupesKeepSharpest,
    /// T-462 (D-423): the filter's bar: stars, labels, kinds and typed words.
    FilterBar,
    /// T-330 (D-341 R2): the `rated` filter's threshold one star up, 1+ .. 5+ and round; `rated` on.
    FilterStars,
    /// T-227 (D-281): plan a rename of the marked (else the shown) pictures; Enter carries it out.
    RenameMarked,
    /// T-338: plan `blik datefolders` on the marked (else the shown) pictures, by `[organize]
    /// folder_pattern`; its count line waits for Enter.
    DateFoldersMarked,
    /// Arm / disarm the cull digit keys (1-9 move, shift+1-9 copy) - a lock against accidental moves.
    ToggleCullArm,
    /// Move the target(s) into configured target slot `n` (1..=9).
    MoveToTarget(u8),
    /// Copy the target(s) into configured target slot `n` (1..=9), leaving the originals.
    CopyToTarget(u8),
    // --- folder tree (v0.5); the `Tree*` commands live in the `[keys.tree]` table and act only while the
    // panel has the focus, so a digit in the tree can never cull ---
    /// Show / hide the folder-tree side panel (bound in every table; showing it takes the focus).
    ToggleTree,
    /// Hop the keyboard focus between the tree and the content (Tab). A no-op while the panel is hidden.
    TreeHop,
    /// Tree cursor moves (repeating).
    TreeUp,
    TreeDown,
    TreePageUp,
    TreePageDown,
    TreeHome,
    TreeEnd,
    /// Expand the cursor folder, or step into its first child when it is already expanded (l / Right).
    TreeExpand,
    /// Collapse the cursor folder, or step to its parent when it is already collapsed (h / Left).
    TreeCollapse,
    /// Toggle the cursor folder's expansion (space).
    TreeToggleExpand,
    /// Load the cursor folder into the viewer / grid and give the content the focus (Enter).
    TreeOpen,
    /// Load the cursor folder WITH its subfolders (shift+Enter).
    TreeOpenRecursive,
    /// Set cull target slot `n` (1..=9) to the cursor folder (runtime targets, saved on request at exit).
    SetTarget(u8),
    /// Prompt for a new folder under the cursor folder.
    TreeNewFolder,
    /// Show / hide dot-directories in the tree.
    TreeToggleHidden,
    /// Turn the per-folder image counts on / off.
    TreeToggleCounts,
    /// Open the recent-folders picker (bound in every table).
    Recent,
    /// Leave a comic book opened from its folder: that folder again, the cursor on the book (T-182,
    /// D-237).
    LeaveBook,
    /// Two-page spreads on / off for the session, in a book or a folder (T-180, D-233, D-241).
    SpreadToggle,
    /// On a spread's pair: its first page shows alone from now on, the pairing after it moves by one
    /// page; on a page alone by that shift, it pairs again (T-180, D-241).
    SpreadShift,
    /// The list's reading order flipped for the session: right to left, Left goes on and a spread's
    /// pages trade sides (T-181, D-234, D-242).
    ReadingOrder,
    /// Cycle the texture filter: auto (smooth up to 200 %, sharp pixels above) -> nearest ->
    /// linear (T-013).
    ToggleFilter,
    /// Fullscreen on / off; entering applies `[view] fullscreen_fit` (T-009).
    ToggleFullscreen,
    /// Leave fullscreen; windowed, nothing (mpv's Esc, the `mpv` key profile, D-154).
    FullscreenOff,
    /// Copy the shown image (the file's bytes, with its MIME type) / its path to the clipboard
    /// (T-008, D-081).
    CopyImage,
    CopyPath,
    /// Read the shown picture from the disk again and decode it (T-459).
    Reload,
    /// The "Open with..." chooser: the `[open_with]` entries, then the desktop's image apps, then
    /// the default app (T-021, D-089).
    OpenWithMenu,
    /// Open the shown image with `[open_with]` entry `n` (1..=9) directly.
    OpenWith(u8),
    /// File > Open... / Open folder... / Save a copy as... (T-079, D-145): the in-app picker.
    OpenFile,
    OpenFolder,
    SaveCopy,
    /// The key help overlay: every live binding of the current mode, grouped (T-028).
    Help,
    /// Switch the chrome mode for the session (T-062, D-124); `[ui] chrome` keeps it.
    SetChrome(crate::chrome::Chrome),
    /// Show / hide the menu bar in the `toolbar` mode (F10, D-124).
    MenuBar,
    /// T-332 (D-330): the command palette, every command by name (`:` everywhere, ctrl+p but on a
    /// video and in the tiles).
    Palette,
    /// T-332 (DESIGN 36.3 item 1): shift+o's order by name.
    OrderTo(OrderPick),
    /// T-332: ctrl+f's filter by name.
    FilterTo(crate::filter::ListFilter),
    /// T-332: the collage's layout by name (one of `collage::Layout::ALL`).
    CollageLayoutTo(crate::collage::Layout),
    /// T-332: the tiles' layout by name (one of `collage::Layout::TILES`).
    TilesLayoutTo(crate::collage::Layout),
    /// T-332: a shipped theme for the session.
    Theme(ThemePick),
    /// T-340 (DESIGN 36.3 item 5): `[view] colour_management` on / off for the running session.
    ColourManagementToggle,
    /// T-339 (DESIGN 36.3 item 4): `blik stats`'s report on a plate, for the marked files, else
    /// the list.
    StatsReport,
    /// T-340: `[video] tile_sound` by name for the running session (the tiles and the collage's videos).
    TileSoundTo(crate::config::TileSound),
    Quit,
}

/// Config names for `move_to_1..9` (index 0 -> slot 1).
const MOVE_NAMES: [&str; 9] = [
    "move_to_1",
    "move_to_2",
    "move_to_3",
    "move_to_4",
    "move_to_5",
    "move_to_6",
    "move_to_7",
    "move_to_8",
    "move_to_9",
];
/// Config names for `copy_to_1..9` (index 0 -> slot 1).
const COPY_NAMES: [&str; 9] = [
    "copy_to_1",
    "copy_to_2",
    "copy_to_3",
    "copy_to_4",
    "copy_to_5",
    "copy_to_6",
    "copy_to_7",
    "copy_to_8",
    "copy_to_9",
];

/// Config names for `set_target_1..9` (index 0 -> slot 1).
const SET_NAMES: [&str; 9] = [
    "set_target_1",
    "set_target_2",
    "set_target_3",
    "set_target_4",
    "set_target_5",
    "set_target_6",
    "set_target_7",
    "set_target_8",
    "set_target_9",
];

/// Config names for `open_with_1..9` (index 0 -> entry 1).
const OPEN_WITH_NAMES: [&str; 9] = [
    "open_with_1",
    "open_with_2",
    "open_with_3",
    "open_with_4",
    "open_with_5",
    "open_with_6",
    "open_with_7",
    "open_with_8",
    "open_with_9",
];

/// The static config name for a target command in slot `n` (clamped to 1..=9).
fn target_name(names: &'static [&'static str; 9], n: u8) -> &'static str {
    names[(n.clamp(1, 9) - 1) as usize]
}

/// Parse `"<prefix><n>"` (n in 1..=9) into the slot number, e.g. `parse_target("move_to_3", "move_to_")`.
fn parse_target(s: &str, prefix: &str) -> Option<u8> {
    let n: u8 = s.strip_prefix(prefix)?.parse().ok()?;
    (1..=9).contains(&n).then_some(n)
}

impl Command {
    /// The tiles' commands that are blik's only while clip screens are open (T-216, T-219); without
    /// screens their keys go to the focused tile's mpv (PageDown / PageUp its chapters).
    pub fn clip_screens_only(self) -> bool {
        matches!(
            self,
            Command::ClipScreenNext
                | Command::ClipScreenPrev
                | Command::ClipPick
                | Command::ClipPickSame
        )
    }

    /// The canonical lowercase name used in config files.
    pub fn name(self) -> &'static str {
        match self {
            Command::Next => "next",
            Command::Prev => "prev",
            Command::First => "first",
            Command::Last => "last",
            Command::ScrollPageDown => "scroll_page_down",
            Command::ScrollPageUp => "scroll_page_up",
            Command::ScrollTop => "scroll_top",
            Command::ScrollBottom => "scroll_bottom",
            Command::ZoomIn => "zoom_in",
            Command::ZoomOut => "zoom_out",
            Command::Fit => "fit",
            Command::ScaleFit => "scale_fit",
            Command::ScaleFill => "scale_fill",
            Command::ScaleActual => "scale_actual",
            Command::ScaleWidth => "scale_width",
            Command::ScaleHeight => "scale_height",
            Command::RotateCW => "rotate_cw",
            Command::RotateCCW => "rotate_ccw",
            Command::WriteRotateCW => "write_rotate_cw",
            Command::WriteRotateCCW => "write_rotate_ccw",
            Command::WriteFlipHorizontal => "write_flip_horizontal",
            Command::WriteFlipVertical => "write_flip_vertical",
            Command::Shrink => "shrink",
            Command::ShrinkPrompt => "shrink_prompt",
            Command::OptimizeMarked => "optimize_marked",
            Command::StripMarked => "strip_marked",
            Command::OrientMarked => "orient_marked",
            Command::RecompressMarked => "recompress_marked",
            Command::Convert => "convert",
            Command::VideoTools => "video_tools",
            Command::Crop => "crop",
            Command::TogglePlay => "toggle_play",
            Command::FramePrev => "frame_prev",
            Command::FrameNext => "frame_next",
            Command::ToggleInfo => "toggle_info",
            Command::VideoStats => "video_stats",
            Command::LutNext => "lut_next",
            Command::PeakingToggle => "peaking_toggle",
            Command::Loupe => "loupe",
            Command::ToggleSlideshow => "toggle_slideshow",
            Command::CompareToggle => "compare",
            Command::CompareSwap => "compare_swap",
            Command::ComparePromote => "compare_promote",
            Command::CompareBlink => "compare_blink",
            Command::CompareFlip => "compare_flip",
            Command::CompareLink => "compare_link",
            Command::CompareLinkMode => "compare_link_mode",
            Command::ComparePin => "compare_pin",
            Command::CompareUnpin => "compare_unpin",
            Command::CompareNextPane => "compare_next_pane",
            Command::CollageToggle => "collage",
            Command::CollageLayout => "collage_layout",
            Command::CollageMore => "collage_more",
            Command::CollageFewer => "collage_fewer",
            Command::CollageLeft => "collage_left",
            Command::CollageRight => "collage_right",
            Command::CollageUp => "collage_up",
            Command::CollageDown => "collage_down",
            Command::CollagePageNext => "collage_page_next",
            Command::CollagePagePrev => "collage_page_prev",
            Command::CollageSlideshowMode => "collage_slideshow_mode",
            Command::CollageOpen => "collage_open",
            Command::TilesToggle => "tiles",
            Command::TileNext => "tile_next",
            Command::TilePrev => "tile_prev",
            Command::TileLeft => "tile_left",
            Command::TileRight => "tile_right",
            Command::TileUp => "tile_up",
            Command::TileDown => "tile_down",
            Command::TileFill => "tile_fill",
            Command::TileClose => "tile_close",
            Command::TilesLayout => "tiles_layout",
            Command::TileBig => "tile_big",
            Command::TileMoveLeft => "tile_move_left",
            Command::TileMoveRight => "tile_move_right",
            Command::TileMoveUp => "tile_move_up",
            Command::TileMoveDown => "tile_move_down",
            Command::TileGrow => "tile_grow",
            Command::TileShrink => "tile_shrink",
            Command::TilesPauseAll => "tiles_pause_all",
            Command::TilesSound => "tiles_sound",
            Command::TilesReorder => "tiles_reorder",
            Command::TilesCloseAll => "tiles_close_all",
            Command::ClipScreenNext => "clip_screen_next",
            Command::ClipScreenPrev => "clip_screen_prev",
            Command::ClipPick => "clip_pick",
            Command::ClipPickSame => "clip_pick_same",
            Command::SlideshowSlower => "slideshow_slower",
            Command::SlideshowFaster => "slideshow_faster",
            Command::SlideshowShuffle => "slideshow_shuffle",
            Command::ToggleGrid => "toggle_grid",
            Command::PanLeft => "pan_left",
            Command::PanRight => "pan_right",
            Command::PanUp => "pan_up",
            Command::PanDown => "pan_down",
            Command::ScaleCycleNext => "scale_cycle",
            Command::ScaleCyclePrev => "scale_cycle_rev",
            Command::GridUp => "grid_up",
            Command::GridDown => "grid_down",
            Command::GridPageUp => "grid_page_up",
            Command::GridPageDown => "grid_page_down",
            Command::GridLarger => "grid_larger",
            Command::GridSmaller => "grid_smaller",
            Command::GridNames => "grid_names",
            Command::BurstFold => "burst_fold",
            Command::BurstSwapMarks => "burst_swap_marks",
            Command::Trash => "trash",
            Command::DeletePermanent => "delete_permanent",
            Command::Undo => "undo",
            Command::Redo => "redo",
            Command::MarkToggle => "mark_toggle",
            Command::MarkClear => "mark_clear",
            Command::MarkRange => "mark_range",
            Command::MarkInvert => "mark_invert",
            Command::SortNext => "sort_next",
            Command::GroupNext => "group_next",
            Command::GroupPrev => "group_prev",
            Command::MarkBelow => "mark_below",
            Command::MarkDupesKeepSharpest => "mark_dupes_keep_sharpest",
            Command::FilterBar => "filter_bar",
            Command::FilterStars => "filter_stars",
            Command::RenameMarked => "rename_marked",
            Command::DateFoldersMarked => "datefolders_marked",
            Command::ToggleCullArm => "toggle_cull_arm",
            Command::MoveToTarget(n) => target_name(&MOVE_NAMES, n),
            Command::CopyToTarget(n) => target_name(&COPY_NAMES, n),
            Command::OpenWith(n) => target_name(&OPEN_WITH_NAMES, n),
            Command::OpenWithMenu => "open_with",
            Command::ToggleTree => "toggle_tree",
            Command::TreeHop => "tree_hop",
            Command::TreeUp => "tree_up",
            Command::TreeDown => "tree_down",
            Command::TreePageUp => "tree_page_up",
            Command::TreePageDown => "tree_page_down",
            Command::TreeHome => "tree_home",
            Command::TreeEnd => "tree_end",
            Command::TreeExpand => "tree_expand",
            Command::TreeCollapse => "tree_collapse",
            Command::TreeToggleExpand => "tree_toggle_expand",
            Command::TreeOpen => "tree_open",
            Command::TreeOpenRecursive => "tree_open_recursive",
            Command::SetTarget(n) => target_name(&SET_NAMES, n),
            Command::TreeNewFolder => "tree_new_folder",
            Command::TreeToggleHidden => "tree_toggle_hidden",
            Command::TreeToggleCounts => "tree_toggle_counts",
            Command::Recent => "recent",
            Command::LeaveBook => "leave_book",
            Command::SpreadToggle => "spread_toggle",
            Command::SpreadShift => "spread_shift",
            Command::ReadingOrder => "reading_order",
            Command::ToggleFilter => "toggle_filter",
            Command::ToggleFullscreen => "toggle_fullscreen",
            Command::FullscreenOff => "fullscreen_off",
            Command::CopyImage => "copy_image",
            Command::CopyPath => "copy_path",
            Command::Reload => "reload",
            Command::Help => "help",
            Command::SetChrome(c) => match c {
                crate::chrome::Chrome::Minimal => "chrome_minimal",
                crate::chrome::Chrome::Menus => "chrome_menus",
                crate::chrome::Chrome::Toolbar => "chrome_toolbar",
                crate::chrome::Chrome::Full => "chrome_full",
            },
            Command::MenuBar => "menu_bar",
            Command::Palette => "palette",
            Command::OrderTo(o) => match o {
                OrderPick::List => "order_list",
                OrderPick::Sharpest => "order_sharpest",
                OrderPick::Colour => "order_colour",
                OrderPick::Time => "order_time",
            },
            Command::FilterTo(f) => match f {
                crate::filter::ListFilter::All => "filter_all",
                crate::filter::ListFilter::Rated => "filter_rated",
                crate::filter::ListFilter::Labelled => "filter_labelled",
                crate::filter::ListFilter::NoScreenshots => "filter_no_screenshots",
            },
            Command::CollageLayoutTo(l) => match l {
                crate::collage::Layout::Justified => "collage_layout_justified",
                crate::collage::Layout::Grid => "collage_layout_grid",
                crate::collage::Layout::Masonry => "collage_layout_masonry",
                crate::collage::Layout::Featured => "collage_layout_featured",
                crate::collage::Layout::Centre => "collage_layout_centre",
                crate::collage::Layout::Best => "collage_layout_best",
            },
            Command::TilesLayoutTo(l) => match l {
                crate::collage::Layout::Justified => "tiles_layout_justified",
                crate::collage::Layout::Grid => "tiles_layout_grid",
                crate::collage::Layout::Masonry => "tiles_layout_masonry",
                crate::collage::Layout::Featured => "tiles_layout_featured",
                crate::collage::Layout::Centre => "tiles_layout_centre",
                crate::collage::Layout::Best => "tiles_layout_best",
            },
            Command::Theme(t) => match t {
                ThemePick::Dark => "theme_dark",
                ThemePick::Black => "theme_black",
                ThemePick::Grey => "theme_grey",
                ThemePick::HighContrast => "theme_high_contrast",
            },
            Command::ColourManagementToggle => "colour_management_toggle",
            Command::StatsReport => "stats_report",
            Command::TileSoundTo(s) => match s {
                crate::config::TileSound::Focused => "tile_sound_focused",
                crate::config::TileSound::All => "tile_sound_all",
            },
            Command::OpenFile => "open_file",
            Command::OpenFolder => "open_folder",
            Command::SaveCopy => "save_copy",
            Command::Quit => "quit",
        }
    }

    /// The help overlay's section for this command (T-028), one of [`Command::GROUPS`]. No wildcard:
    /// a new command must pick its section here or the build fails.
    pub fn group(self) -> &'static str {
        use Command::*;
        match self {
            Next | Prev | First | Last | ScrollPageDown | ScrollPageUp | ScrollTop
            | ScrollBottom | GridUp | GridDown | GridPageUp | GridPageDown | PanLeft | PanRight
            | PanUp | PanDown | GroupNext | GroupPrev => "navigate",
            ZoomIn
            | ZoomOut
            | GridLarger
            | GridSmaller
            | GridNames
            | BurstFold
            | Fit
            | ScaleFit
            | ScaleFill
            | ScaleActual
            | ScaleWidth
            | ScaleHeight
            | ScaleCycleNext
            | ScaleCyclePrev
            | RotateCW
            | RotateCCW
            | TogglePlay
            | FramePrev
            | FrameNext
            | ToggleInfo
            | VideoStats
            | LutNext
            | PeakingToggle
            | Loupe
            | ToggleSlideshow
            | ToggleGrid
            | ToggleFilter
            | ToggleFullscreen
            | FullscreenOff
            | SlideshowSlower
            | SlideshowFaster
            | SlideshowShuffle
            | SetChrome(_)
            | MenuBar
            | SpreadToggle
            | SpreadShift
            | ReadingOrder
            | SortNext
            | FilterBar
            | FilterStars
            | OrderTo(_)
            | FilterTo(_)
            | Theme(_)
            | ColourManagementToggle
            | Reload
            | StatsReport => "view",
            CompareToggle | CompareSwap | ComparePromote | CompareBlink | CompareFlip
            | CompareLink | CompareLinkMode | ComparePin | CompareUnpin | CompareNextPane => {
                "compare"
            }
            CollageToggle | CollageLayout | CollageMore | CollageFewer | CollageLeft
            | CollageRight | CollageUp | CollageDown | CollagePageNext | CollagePagePrev
            | CollageSlideshowMode | CollageOpen | CollageLayoutTo(_) => "collage",
            TilesToggle | TileNext | TilePrev | TileLeft | TileRight | TileUp | TileDown
            | TileFill | TileClose | TilesLayout | TileBig | TileMoveLeft | TileMoveRight
            | TileMoveUp | TileMoveDown | TileGrow | TileShrink | TilesPauseAll | TilesSound
            | TilesReorder | TilesCloseAll | ClipScreenNext | ClipScreenPrev | ClipPick
            | ClipPickSame | TilesLayoutTo(_) | TileSoundTo(_) => "tiles",
            Trash
            | DeletePermanent
            | MarkToggle
            | MarkClear
            | MarkRange
            | MarkInvert
            | BurstSwapMarks
            | MarkBelow
            | MarkDupesKeepSharpest
            | RenameMarked
            | DateFoldersMarked
            | ToggleCullArm
            | MoveToTarget(_)
            | CopyToTarget(_)
            | Undo
            | Redo => "cull",
            WriteRotateCW | WriteRotateCCW | WriteFlipHorizontal | WriteFlipVertical | Crop => {
                "edit the file"
            }
            Shrink | ShrinkPrompt | Convert | VideoTools | CopyImage | CopyPath | SaveCopy
            | OptimizeMarked | StripMarked | OrientMarked | RecompressMarked => "export copies",
            OpenWithMenu | OpenWith(_) => "open with",
            ToggleTree | TreeHop | TreeUp | TreeDown | TreePageUp | TreePageDown | TreeHome
            | TreeEnd | TreeExpand | TreeCollapse | TreeToggleExpand | TreeOpen
            | TreeOpenRecursive | SetTarget(_) | TreeNewFolder | TreeToggleHidden
            | TreeToggleCounts | Recent | OpenFile | OpenFolder | LeaveBook => "folders",
            Help | Quit | Palette => "app",
        }
    }

    /// The help overlay's words for this command (T-305, D-324): a short phrase, its config id dimmed
    /// after it. No wildcard: a new command must say what it does here or the build fails.
    pub fn phrase(self) -> String {
        use Command::*;
        let s = match self {
            Next => "next picture",
            Prev => "previous picture",
            First => "first picture",
            Last => "last picture",
            ScrollPageDown => "a screen down in a strip, else next",
            ScrollPageUp => "a screen up in a strip, else previous",
            ScrollTop => "a strip's top, else first",
            ScrollBottom => "a strip's bottom, else last",
            GridUp => "grid: a row up",
            GridDown => "grid: a row down",
            GridPageUp => "grid: a page up",
            GridPageDown => "grid: a page down",
            GridLarger => "grid: larger cells",
            GridSmaller => "grid: smaller cells",
            GridNames => "grid: names under the pictures",
            BurstFold => "grid: fold the bursts, or open them",
            PanLeft => "pan left",
            PanRight => "pan right",
            PanUp => "pan up",
            PanDown => "pan down",
            ZoomIn => "zoom in",
            ZoomOut => "zoom out",
            Fit => "fit the window (reset the view)",
            ScaleFit => "scale: fit",
            ScaleFill => "scale: fill",
            ScaleActual => "scale: 100 %",
            ScaleWidth => "scale: the width",
            ScaleHeight => "scale: the height",
            ScaleCycleNext => "next scale mode",
            ScaleCyclePrev => "previous scale mode",
            RotateCW => "turn the view right",
            RotateCCW => "turn the view left",
            TogglePlay => "play / pause",
            FramePrev => "a frame back",
            FrameNext => "a frame forward",
            ToggleInfo => "the information panel on / off",
            VideoStats => "mpv's stats page on / off",
            LutNext => "next LUT preview",
            PeakingToggle => "focus peaking on / off",
            Loupe => "loupe: the pixels under the pointer, 16 times",
            ToggleSlideshow => "slideshow on / off",
            ToggleGrid => "grid on / off",
            ToggleFilter => "smoothing: auto, sharp, smooth",
            ToggleFullscreen => "fullscreen on / off",
            FullscreenOff => "leave fullscreen",
            SlideshowSlower => "slideshow slower",
            SlideshowFaster => "slideshow faster",
            SlideshowShuffle => "slideshow: in order / shuffled",
            SetChrome(c) => match c {
                crate::chrome::Chrome::Minimal => "chrome: minimal",
                crate::chrome::Chrome::Menus => "chrome: menus",
                crate::chrome::Chrome::Toolbar => "chrome: toolbar",
                crate::chrome::Chrome::Full => "chrome: full",
            },
            MenuBar => "menu bar on / off",
            SpreadToggle => "two-page spreads on / off",
            SpreadShift => "shift the spreads' pairing",
            ReadingOrder => "right to left / left to right",
            SortNext => "order: list, sharpest, colour, time",
            GroupNext => "next time group (in the time order)",
            GroupPrev => "previous time group",
            FilterBar => "the filter: stars, labels, kinds and typed words",
            FilterStars => "filter: one more star, 1 .. 5 or more, then all",
            CompareToggle => "compare on / off",
            CompareSwap => "swap the panes",
            ComparePromote => "the shown one becomes the reference",
            CompareBlink => "hold: the reference in its place",
            CompareFlip => "side by side / stacked",
            CompareLink => "link the panes' zoom on / off",
            CompareLinkMode => "link: same region / same scale",
            ComparePin => "hold the shown one as a new pane",
            CompareUnpin => "drop the active pane",
            CompareNextPane => "the next pane active",
            CollageToggle => "collage on / off",
            CollageLayout => "next layout",
            CollageMore => "one picture more",
            CollageFewer => "one picture fewer",
            CollageLeft => "cursor left",
            CollageRight => "cursor right",
            CollageUp => "cursor up",
            CollageDown => "cursor down",
            CollagePageNext => "next page",
            CollagePagePrev => "previous page",
            CollageSlideshowMode => "slideshow: pages / rolling",
            CollageOpen => "the picture full size, and back",
            TilesToggle => "video tiles on / off",
            TileNext => "focus the next tile",
            TilePrev => "focus the previous tile",
            TileLeft => "focus the tile on the left",
            TileRight => "focus the tile on the right",
            TileUp => "focus the tile above",
            TileDown => "focus the tile below",
            TileFill => "the tile fills the window, and back",
            TileClose => "close the tile",
            TilesLayout => "next layout",
            TileBig => "the tile takes the big place",
            TileMoveLeft => "move the tile left",
            TileMoveRight => "move the tile right",
            TileMoveUp => "move the tile up",
            TileMoveDown => "move the tile down",
            TileGrow => "the tile larger",
            TileShrink => "the tile smaller",
            TilesPauseAll => "pause / play every tile",
            TilesSound => "sound on every tile / the focused one",
            TilesReorder => "reorder the tiles by clicks",
            TilesCloseAll => "close every tile",
            ClipScreenNext => "next clip screen",
            ClipScreenPrev => "previous clip screen",
            ClipPick => "pick this screen",
            ClipPickSame => "no visible difference",
            Trash => "to the trash",
            DeletePermanent => "delete for good (no undo)",
            MarkToggle => "mark on / off",
            MarkClear => "clear the marks",
            MarkRange => "mark from the last marked to here",
            MarkInvert => "invert the marks",
            BurstSwapMarks => "swap the marks inside this burst",
            MarkBelow => "mark the less sharp ones",
            MarkDupesKeepSharpest => "mark near duplicates but the sharpest",
            RenameMarked => "rename",
            DateFoldersMarked => "move into date folders",
            ToggleCullArm => "arm / disarm the digit keys",
            MoveToTarget(n) => return format!("move to target {n}"),
            CopyToTarget(n) => return format!("copy to target {n}"),
            Undo => "undo",
            Redo => "redo",
            WriteRotateCW => "turn the file right",
            WriteRotateCCW => "turn the file left",
            WriteFlipHorizontal => "flip the file left to right",
            WriteFlipVertical => "flip the file upside down",
            Crop => "crop the file",
            Shrink => "smaller copies",
            ShrinkPrompt => "smaller copies, a typed size",
            OptimizeMarked => "optimize: smaller copies, same pixels",
            StripMarked => "strip: copies without metadata",
            OrientMarked => "orient: copies turned upright",
            RecompressMarked => "recompress: JPEG XL copies of JPEGs",
            Convert => "copies in another format",
            VideoTools => "video tools: cut, frames",
            CopyImage => "copy the picture",
            CopyPath => "copy its path",
            Reload => "read the picture again",
            SaveCopy => "save a copy as...",
            OpenWithMenu => "open with...",
            OpenWith(n) => return format!("open with entry {n}"),
            ToggleTree => "folder tree on / off",
            TreeHop => "focus: tree / content",
            TreeUp => "tree: up",
            TreeDown => "tree: down",
            TreePageUp => "tree: a page up",
            TreePageDown => "tree: a page down",
            TreeHome => "tree: top",
            TreeEnd => "tree: bottom",
            TreeExpand => "open the folder's branch",
            TreeCollapse => "close the folder's branch",
            TreeToggleExpand => "open / close the branch",
            TreeOpen => "load the folder",
            TreeOpenRecursive => "load the folder with its subfolders",
            SetTarget(n) => return format!("set target {n} to this folder"),
            TreeNewFolder => "new folder",
            TreeToggleHidden => "hidden folders on / off",
            TreeToggleCounts => "picture counts on / off",
            Recent => "recent folders",
            OpenFile => "open a file...",
            OpenFolder => "open a folder...",
            LeaveBook => "back out of the comic book",
            Help => "this help",
            Palette => "command palette",
            OrderTo(o) => match o {
                OrderPick::List => "order: the list's own",
                OrderPick::Sharpest => "order: sharpest first",
                OrderPick::Colour => "order: by colour",
                OrderPick::Time => "order: by time",
            },
            FilterTo(f) => match f {
                crate::filter::ListFilter::All => "filter: off, every picture",
                crate::filter::ListFilter::Rated => "filter: the rated",
                crate::filter::ListFilter::Labelled => "filter: the labelled",
                crate::filter::ListFilter::NoScreenshots => "filter: no screenshots",
            },
            CollageLayoutTo(l) => return format!("collage layout: {}", l.name()),
            TilesLayoutTo(l) => return format!("tiles layout: {}", l.name()),
            Theme(t) => match t {
                ThemePick::Dark => "theme: dark",
                ThemePick::Black => "theme: black",
                ThemePick::Grey => "theme: grey",
                ThemePick::HighContrast => "theme: high contrast",
            },
            ColourManagementToggle => "colour management (embedded profiles to sRGB)",
            StatsReport => "stats: a report on the marked or the list",
            TileSoundTo(s) => match s {
                crate::config::TileSound::Focused => "tile sound: the focused tile only",
                crate::config::TileSound::All => "tile sound: every tile",
            },
            Quit => "quit",
        };
        s.to_string()
    }

    /// Every command (T-332, D-331): each plain one in the parser's order, then the numbered ones
    /// (move / copy / set target 1-9, open with 1-9), the four chrome modes and the layouts by name.
    /// A test holds it equal to the parser's names, so a new command cannot be left out.
    pub fn all() -> Vec<Command> {
        let mut all = vec![
            Command::Next,
            Command::Prev,
            Command::First,
            Command::Last,
            Command::ScrollPageDown,
            Command::ScrollPageUp,
            Command::ScrollTop,
            Command::ScrollBottom,
            Command::ZoomIn,
            Command::ZoomOut,
            Command::Fit,
            Command::ScaleFit,
            Command::ScaleFill,
            Command::ScaleActual,
            Command::ScaleWidth,
            Command::ScaleHeight,
            Command::RotateCW,
            Command::RotateCCW,
            Command::WriteRotateCW,
            Command::WriteRotateCCW,
            Command::WriteFlipHorizontal,
            Command::WriteFlipVertical,
            Command::Shrink,
            Command::ShrinkPrompt,
            Command::OptimizeMarked,
            Command::StripMarked,
            Command::OrientMarked,
            Command::RecompressMarked,
            Command::Convert,
            Command::VideoTools,
            Command::Crop,
            Command::TogglePlay,
            Command::FramePrev,
            Command::FrameNext,
            Command::ToggleInfo,
            Command::VideoStats,
            Command::LutNext,
            Command::PeakingToggle,
            Command::Loupe,
            Command::ToggleSlideshow,
            Command::CompareToggle,
            Command::CompareSwap,
            Command::ComparePromote,
            Command::CompareBlink,
            Command::CompareFlip,
            Command::CompareLink,
            Command::CompareLinkMode,
            Command::ComparePin,
            Command::CompareUnpin,
            Command::CompareNextPane,
            Command::CollageToggle,
            Command::CollageLayout,
            Command::CollageMore,
            Command::CollageFewer,
            Command::CollageLeft,
            Command::CollageRight,
            Command::CollageUp,
            Command::CollageDown,
            Command::CollagePageNext,
            Command::CollagePagePrev,
            Command::CollageSlideshowMode,
            Command::CollageOpen,
            Command::TilesToggle,
            Command::TileNext,
            Command::TilePrev,
            Command::TileLeft,
            Command::TileRight,
            Command::TileUp,
            Command::TileDown,
            Command::TileFill,
            Command::TileClose,
            Command::TilesLayout,
            Command::TileBig,
            Command::TileMoveLeft,
            Command::TileMoveRight,
            Command::TileMoveUp,
            Command::TileMoveDown,
            Command::TileGrow,
            Command::TileShrink,
            Command::TilesPauseAll,
            Command::TilesSound,
            Command::TilesReorder,
            Command::TilesCloseAll,
            Command::ClipScreenNext,
            Command::ClipScreenPrev,
            Command::ClipPick,
            Command::ClipPickSame,
            Command::SlideshowSlower,
            Command::SlideshowFaster,
            Command::SlideshowShuffle,
            Command::ToggleGrid,
            Command::PanLeft,
            Command::PanRight,
            Command::PanUp,
            Command::PanDown,
            Command::ScaleCycleNext,
            Command::ScaleCyclePrev,
            Command::GridUp,
            Command::GridDown,
            Command::GridPageUp,
            Command::GridPageDown,
            Command::GridLarger,
            Command::GridSmaller,
            Command::GridNames,
            Command::BurstFold,
            Command::Trash,
            Command::DeletePermanent,
            Command::Undo,
            Command::Redo,
            Command::MarkToggle,
            Command::MarkClear,
            Command::MarkRange,
            Command::MarkInvert,
            Command::BurstSwapMarks,
            Command::SortNext,
            Command::GroupNext,
            Command::GroupPrev,
            Command::MarkBelow,
            Command::MarkDupesKeepSharpest,
            Command::FilterBar,
            Command::FilterStars,
            Command::RenameMarked,
            Command::DateFoldersMarked,
            Command::ToggleCullArm,
            Command::ToggleTree,
            Command::TreeHop,
            Command::TreeUp,
            Command::TreeDown,
            Command::TreePageUp,
            Command::TreePageDown,
            Command::TreeHome,
            Command::TreeEnd,
            Command::TreeExpand,
            Command::TreeCollapse,
            Command::TreeToggleExpand,
            Command::TreeOpen,
            Command::TreeOpenRecursive,
            Command::TreeNewFolder,
            Command::TreeToggleHidden,
            Command::TreeToggleCounts,
            Command::Recent,
            Command::LeaveBook,
            Command::SpreadToggle,
            Command::SpreadShift,
            Command::ReadingOrder,
            Command::ToggleFilter,
            Command::ToggleFullscreen,
            Command::FullscreenOff,
            Command::CopyImage,
            Command::CopyPath,
            Command::Reload,
            Command::OpenWithMenu,
            Command::Help,
            Command::MenuBar,
            Command::OpenFile,
            Command::OpenFolder,
            Command::SaveCopy,
            Command::Palette,
            Command::OrderTo(OrderPick::List),
            Command::OrderTo(OrderPick::Sharpest),
            Command::OrderTo(OrderPick::Colour),
            Command::OrderTo(OrderPick::Time),
            Command::FilterTo(crate::filter::ListFilter::All),
            Command::FilterTo(crate::filter::ListFilter::Rated),
            Command::FilterTo(crate::filter::ListFilter::Labelled),
            Command::FilterTo(crate::filter::ListFilter::NoScreenshots),
            Command::Theme(ThemePick::Dark),
            Command::Theme(ThemePick::Black),
            Command::Theme(ThemePick::Grey),
            Command::Theme(ThemePick::HighContrast),
            Command::ColourManagementToggle,
            Command::StatsReport,
            Command::TileSoundTo(crate::config::TileSound::Focused),
            Command::TileSoundTo(crate::config::TileSound::All),
            Command::Quit,
        ];
        for n in 1..=9 {
            all.extend([
                Command::MoveToTarget(n),
                Command::CopyToTarget(n),
                Command::SetTarget(n),
                Command::OpenWith(n),
            ]);
        }
        all.extend(crate::chrome::Chrome::ALL.map(Command::SetChrome));
        all.extend(crate::collage::Layout::ALL.map(Command::CollageLayoutTo));
        all.extend(crate::collage::Layout::TILES.map(Command::TilesLayoutTo));
        all
    }

    /// The help overlay's sections, in display order.
    pub const GROUPS: [&'static str; 11] = [
        "navigate",
        "view",
        "compare",
        "collage",
        "tiles",
        "cull",
        "edit the file",
        "export copies",
        "open with",
        "folders",
        "app",
    ];

    /// It takes a file away: the trash or for good. Its button, menu row and palette line draw in the
    /// palette's `alert` (T-445).
    pub fn destroys(self) -> bool {
        matches!(self, Command::Trash | Command::DeletePermanent)
    }

    /// Whether a HELD key may auto-repeat this command. Only movement-like commands repeat (riffle, grid
    /// rows/pages, zoom, pan, frame-step); everything else - cull, marks, toggles, quit - fires once per
    /// press, so a held `1` can never empty a folder.
    pub fn repeats(self) -> bool {
        matches!(
            self,
            Command::Next
                | Command::Prev
                | Command::ScrollPageDown
                | Command::ScrollPageUp
                | Command::GridUp
                | Command::GridDown
                | Command::GridPageUp
                | Command::GridPageDown
                | Command::ZoomIn
                | Command::ZoomOut
                | Command::GridLarger
                | Command::GridSmaller
                | Command::PanLeft
                | Command::PanRight
                | Command::PanUp
                | Command::PanDown
                | Command::FramePrev
                | Command::FrameNext
                | Command::TreeUp
                | Command::TreeDown
                | Command::TreePageUp
                | Command::TreePageDown
                | Command::CollageLeft
                | Command::CollageRight
                | Command::CollageUp
                | Command::CollageDown
                | Command::CollagePageNext
                | Command::CollagePagePrev
        )
    }
}

impl FromStr for Command {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        Ok(match s.trim() {
            "next" => Command::Next,
            "prev" => Command::Prev,
            "first" => Command::First,
            "last" => Command::Last,
            "scroll_page_down" => Command::ScrollPageDown,
            "scroll_page_up" => Command::ScrollPageUp,
            "scroll_top" => Command::ScrollTop,
            "scroll_bottom" => Command::ScrollBottom,
            "zoom_in" => Command::ZoomIn,
            "zoom_out" => Command::ZoomOut,
            "fit" => Command::Fit,
            "scale_fit" => Command::ScaleFit,
            "scale_fill" => Command::ScaleFill,
            "scale_actual" => Command::ScaleActual,
            "scale_width" => Command::ScaleWidth,
            "scale_height" => Command::ScaleHeight,
            "rotate_cw" => Command::RotateCW,
            "rotate_ccw" => Command::RotateCCW,
            "write_rotate_cw" => Command::WriteRotateCW,
            "write_rotate_ccw" => Command::WriteRotateCCW,
            "write_flip_horizontal" => Command::WriteFlipHorizontal,
            "write_flip_vertical" => Command::WriteFlipVertical,
            "shrink" => Command::Shrink,
            "shrink_prompt" => Command::ShrinkPrompt,
            "optimize_marked" => Command::OptimizeMarked,
            "strip_marked" => Command::StripMarked,
            "orient_marked" => Command::OrientMarked,
            "recompress_marked" => Command::RecompressMarked,
            "convert" => Command::Convert,
            "video_tools" => Command::VideoTools,
            "crop" => Command::Crop,
            "toggle_play" => Command::TogglePlay,
            "frame_prev" => Command::FramePrev,
            "frame_next" => Command::FrameNext,
            "toggle_info" => Command::ToggleInfo,
            "video_stats" => Command::VideoStats,
            "lut_next" => Command::LutNext,
            "peaking_toggle" => Command::PeakingToggle,
            "loupe" => Command::Loupe,
            "toggle_slideshow" => Command::ToggleSlideshow,
            "compare" => Command::CompareToggle,
            "compare_swap" => Command::CompareSwap,
            "compare_promote" => Command::ComparePromote,
            "compare_blink" => Command::CompareBlink,
            "compare_flip" => Command::CompareFlip,
            "compare_link" => Command::CompareLink,
            "compare_link_mode" => Command::CompareLinkMode,
            "compare_pin" => Command::ComparePin,
            "compare_unpin" => Command::CompareUnpin,
            "compare_next_pane" => Command::CompareNextPane,
            "collage" => Command::CollageToggle,
            "collage_layout" => Command::CollageLayout,
            "collage_more" => Command::CollageMore,
            "collage_fewer" => Command::CollageFewer,
            "collage_left" => Command::CollageLeft,
            "collage_right" => Command::CollageRight,
            "collage_up" => Command::CollageUp,
            "collage_down" => Command::CollageDown,
            "collage_page_next" => Command::CollagePageNext,
            "collage_page_prev" => Command::CollagePagePrev,
            "collage_slideshow_mode" => Command::CollageSlideshowMode,
            "collage_open" => Command::CollageOpen,
            "tiles" => Command::TilesToggle,
            "tile_next" => Command::TileNext,
            "tile_prev" => Command::TilePrev,
            "tile_left" => Command::TileLeft,
            "tile_right" => Command::TileRight,
            "tile_up" => Command::TileUp,
            "tile_down" => Command::TileDown,
            "tile_fill" => Command::TileFill,
            "tile_close" => Command::TileClose,
            "tiles_layout" => Command::TilesLayout,
            "tile_big" => Command::TileBig,
            "tile_move_left" => Command::TileMoveLeft,
            "tile_move_right" => Command::TileMoveRight,
            "tile_move_up" => Command::TileMoveUp,
            "tile_move_down" => Command::TileMoveDown,
            "tile_grow" => Command::TileGrow,
            "tile_shrink" => Command::TileShrink,
            "tiles_pause_all" => Command::TilesPauseAll,
            "tiles_sound" => Command::TilesSound,
            "tiles_reorder" => Command::TilesReorder,
            "tiles_close_all" => Command::TilesCloseAll,
            "clip_screen_next" => Command::ClipScreenNext,
            "clip_screen_prev" => Command::ClipScreenPrev,
            "clip_pick" => Command::ClipPick,
            "clip_pick_same" => Command::ClipPickSame,
            "slideshow_slower" => Command::SlideshowSlower,
            "slideshow_faster" => Command::SlideshowFaster,
            "slideshow_shuffle" => Command::SlideshowShuffle,
            "toggle_grid" => Command::ToggleGrid,
            "pan_left" => Command::PanLeft,
            "pan_right" => Command::PanRight,
            "pan_up" => Command::PanUp,
            "pan_down" => Command::PanDown,
            "scale_cycle" => Command::ScaleCycleNext,
            "scale_cycle_rev" => Command::ScaleCyclePrev,
            "grid_up" => Command::GridUp,
            "grid_down" => Command::GridDown,
            "grid_page_up" => Command::GridPageUp,
            "grid_page_down" => Command::GridPageDown,
            "grid_larger" => Command::GridLarger,
            "grid_smaller" => Command::GridSmaller,
            "grid_names" => Command::GridNames,
            "burst_fold" => Command::BurstFold,
            "burst_swap_marks" => Command::BurstSwapMarks,
            "trash" => Command::Trash,
            "delete_permanent" => Command::DeletePermanent,
            "undo" => Command::Undo,
            "redo" => Command::Redo,
            "mark_toggle" => Command::MarkToggle,
            "mark_clear" => Command::MarkClear,
            "mark_range" => Command::MarkRange,
            "mark_invert" => Command::MarkInvert,
            "sort_next" => Command::SortNext,
            "group_next" => Command::GroupNext,
            "group_prev" => Command::GroupPrev,
            "mark_below" => Command::MarkBelow,
            "mark_dupes_keep_sharpest" => Command::MarkDupesKeepSharpest,
            // its name until 0.6.148, when it stepped through four filters
            "filter_bar" | "filter_next" => Command::FilterBar,
            "filter_stars" => Command::FilterStars,
            "rename_marked" => Command::RenameMarked,
            "datefolders_marked" => Command::DateFoldersMarked,
            "toggle_cull_arm" => Command::ToggleCullArm,
            "toggle_tree" => Command::ToggleTree,
            "tree_hop" => Command::TreeHop,
            "tree_up" => Command::TreeUp,
            "tree_down" => Command::TreeDown,
            "tree_page_up" => Command::TreePageUp,
            "tree_page_down" => Command::TreePageDown,
            "tree_home" => Command::TreeHome,
            "tree_end" => Command::TreeEnd,
            "tree_expand" => Command::TreeExpand,
            "tree_collapse" => Command::TreeCollapse,
            "tree_toggle_expand" => Command::TreeToggleExpand,
            "tree_open" => Command::TreeOpen,
            "tree_open_recursive" => Command::TreeOpenRecursive,
            "tree_new_folder" => Command::TreeNewFolder,
            "tree_toggle_hidden" => Command::TreeToggleHidden,
            "tree_toggle_counts" => Command::TreeToggleCounts,
            "recent" => Command::Recent,
            "leave_book" => Command::LeaveBook,
            "spread_toggle" => Command::SpreadToggle,
            "spread_shift" => Command::SpreadShift,
            "reading_order" => Command::ReadingOrder,
            "toggle_filter" => Command::ToggleFilter,
            "toggle_fullscreen" => Command::ToggleFullscreen,
            "fullscreen_off" => Command::FullscreenOff,
            "copy_image" => Command::CopyImage,
            "copy_path" => Command::CopyPath,
            "reload" => Command::Reload,
            "open_with" => Command::OpenWithMenu,
            "help" => Command::Help,
            "menu_bar" => Command::MenuBar,
            "open_file" => Command::OpenFile,
            "open_folder" => Command::OpenFolder,
            "save_copy" => Command::SaveCopy,
            "palette" => Command::Palette,
            "order_list" => Command::OrderTo(OrderPick::List),
            "order_sharpest" => Command::OrderTo(OrderPick::Sharpest),
            "order_colour" => Command::OrderTo(OrderPick::Colour),
            "order_time" => Command::OrderTo(OrderPick::Time),
            "filter_all" => Command::FilterTo(crate::filter::ListFilter::All),
            "filter_rated" => Command::FilterTo(crate::filter::ListFilter::Rated),
            "filter_labelled" => Command::FilterTo(crate::filter::ListFilter::Labelled),
            "filter_no_screenshots" => Command::FilterTo(crate::filter::ListFilter::NoScreenshots),
            "theme_dark" => Command::Theme(ThemePick::Dark),
            "theme_black" => Command::Theme(ThemePick::Black),
            "theme_grey" => Command::Theme(ThemePick::Grey),
            "theme_high_contrast" => Command::Theme(ThemePick::HighContrast),
            "colour_management_toggle" => Command::ColourManagementToggle,
            "stats_report" => Command::StatsReport,
            "tile_sound_focused" => Command::TileSoundTo(crate::config::TileSound::Focused),
            "tile_sound_all" => Command::TileSoundTo(crate::config::TileSound::All),
            "quit" => Command::Quit,
            other => {
                if let Some(l) = other
                    .strip_prefix("collage_layout_")
                    .and_then(crate::collage::Layout::from_name)
                    .filter(|l| crate::collage::Layout::ALL.contains(l))
                {
                    return Ok(Command::CollageLayoutTo(l));
                }
                if let Some(l) = other
                    .strip_prefix("tiles_layout_")
                    .and_then(crate::collage::Layout::from_name)
                    .filter(|l| crate::collage::Layout::TILES.contains(l))
                {
                    return Ok(Command::TilesLayoutTo(l));
                }
                if let Some(c) = other
                    .strip_prefix("chrome_")
                    .and_then(crate::chrome::Chrome::from_name)
                {
                    return Ok(Command::SetChrome(c));
                }
                if let Some(n) = parse_target(other, "move_to_") {
                    return Ok(Command::MoveToTarget(n));
                }
                if let Some(n) = parse_target(other, "copy_to_") {
                    return Ok(Command::CopyToTarget(n));
                }
                if let Some(n) = parse_target(other, "set_target_") {
                    return Ok(Command::SetTarget(n));
                }
                if let Some(n) = parse_target(other, "open_with_") {
                    return Ok(Command::OpenWith(n));
                }
                return Err(format!("unknown command '{other}'"));
            }
        })
    }
}

/// A toolkit-agnostic key. A front-end maps its own key type onto this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// A printable key by its lowercase character: letters, digits, punctuation ('l', '0', '/').
    Char(char),
    Left,
    Right,
    Up,
    Down,
    Space,
    Enter,
    Esc,
    Backspace,
    Delete,
    Tab,
    Home,
    End,
    PageUp,
    PageDown,
    Plus,
    Minus,
    Equals,
    /// Function key F1..F24.
    F(u8),
}

impl Key {
    /// The config spelling of this key - a token [`Key::from_token`] parses back to the same key.
    pub fn config_name(self) -> String {
        match self {
            // '+' is the chord separator and ' ' is invisible; their named spellings parse back.
            Key::Char('+') => "plus".to_string(),
            Key::Char(' ') => "space".to_string(),
            Key::Char(c) => c.to_string(),
            Key::Left => "left".to_string(),
            Key::Right => "right".to_string(),
            Key::Up => "up".to_string(),
            Key::Down => "down".to_string(),
            Key::Space => "space".to_string(),
            Key::Enter => "enter".to_string(),
            Key::Esc => "esc".to_string(),
            Key::Backspace => "backspace".to_string(),
            Key::Delete => "delete".to_string(),
            Key::Tab => "tab".to_string(),
            Key::Home => "home".to_string(),
            Key::End => "end".to_string(),
            Key::PageUp => "pageup".to_string(),
            Key::PageDown => "pagedown".to_string(),
            Key::Plus => "plus".to_string(),
            Key::Minus => "minus".to_string(),
            Key::Equals => "equals".to_string(),
            Key::F(n) => format!("f{n}"),
        }
    }

    /// Parse a single key token (no modifiers): "left", "space", "plus", "f5", or a single char "l".
    fn from_token(tok: &str) -> Result<Key, String> {
        let t = tok.trim().to_ascii_lowercase();
        Ok(match t.as_str() {
            "left" => Key::Left,
            "right" => Key::Right,
            "up" => Key::Up,
            "down" => Key::Down,
            "space" => Key::Space,
            "enter" | "return" => Key::Enter,
            "esc" | "escape" => Key::Esc,
            "backspace" => Key::Backspace,
            "delete" | "del" => Key::Delete,
            "tab" => Key::Tab,
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" => Key::PageUp,
            "pagedown" => Key::PageDown,
            "plus" => Key::Plus,
            "minus" => Key::Minus,
            "equals" | "equal" => Key::Equals,
            _ => {
                // f1..f24 ?
                if let Some(n) = t.strip_prefix('f').and_then(|d| d.parse::<u8>().ok()) {
                    if (1..=24).contains(&n) {
                        return Ok(Key::F(n));
                    }
                }
                // single character ?
                let mut chars = t.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => Key::Char(c),
                    _ => return Err(format!("unknown key '{tok}'")),
                }
            }
        })
    }
}

/// Keyboard modifiers held with a key. `super_` is the Logo/Cmd key (not all front-ends can report it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_: bool,
}

impl Mods {
    pub const NONE: Mods = Mods {
        ctrl: false,
        alt: false,
        shift: false,
        super_: false,
    };
}

/// A key plus its modifiers - the thing a keymap is keyed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyChord {
    pub key: Key,
    pub mods: Mods,
}

impl KeyChord {
    pub fn new(key: Key, mods: Mods) -> Self {
        KeyChord { key, mods }
    }
    pub fn plain(key: Key) -> Self {
        KeyChord {
            key,
            mods: Mods::NONE,
        }
    }

    /// The config spelling of the whole chord ("alt+shift+r") - exactly what a `[keys.*]` line binds it
    /// with, and it parses back to `self`. The status line shows it when an UNBOUND chord is pressed, so
    /// the user learns the spelling without docs (a satty idea, RESEARCH_satty sec 4).
    /// The key's name in mpv's input.conf (`Ctrl+LEFT`, `Q`, `SPACE`, `9`), for the `keypress`
    /// command that hands a key to libmpv on a video (T-116, D-180). A shifted letter is mpv's
    /// capital; other shifted printable keys keep `Shift+` (mpv names the symbol the layout types,
    /// which blik does not know: `{` on a US Shift+[ is not reached). `None` for `super+` chords.
    pub fn mpv_name(&self) -> Option<String> {
        if self.mods.super_ {
            return None;
        }
        let mut shift = self.mods.shift;
        let base = match self.key {
            Key::Char(' ') | Key::Space => "SPACE".to_string(),
            Key::Char('#') => "SHARP".to_string(),
            Key::Char(c) if c.is_ascii_alphabetic() && shift => {
                shift = false;
                c.to_ascii_uppercase().to_string()
            }
            // `<` / `>` / `?` come from the typed text, already shifted (D-154)
            Key::Char(c @ ('<' | '>' | '?')) => {
                shift = false;
                c.to_string()
            }
            Key::Char(c) => c.to_string(),
            Key::Left => "LEFT".to_string(),
            Key::Right => "RIGHT".to_string(),
            Key::Up => "UP".to_string(),
            Key::Down => "DOWN".to_string(),
            Key::Enter => "ENTER".to_string(),
            Key::Esc => "ESC".to_string(),
            Key::Backspace => "BS".to_string(),
            Key::Delete => "DEL".to_string(),
            Key::Tab => "TAB".to_string(),
            Key::Home => "HOME".to_string(),
            Key::End => "END".to_string(),
            Key::PageUp => "PGUP".to_string(),
            Key::PageDown => "PGDWN".to_string(),
            Key::Plus => "+".to_string(),
            Key::Minus => "-".to_string(),
            Key::Equals => "=".to_string(),
            Key::F(n) => format!("F{n}"),
        };
        let mut out = String::new();
        if self.mods.ctrl {
            out.push_str("Ctrl+");
        }
        if self.mods.alt {
            out.push_str("Alt+");
        }
        if shift {
            out.push_str("Shift+");
        }
        out.push_str(&base);
        Some(out)
    }

    pub fn config_name(&self) -> String {
        let mut out = String::new();
        if self.mods.ctrl {
            out.push_str("ctrl+");
        }
        if self.mods.alt {
            out.push_str("alt+");
        }
        if self.mods.shift {
            out.push_str("shift+");
        }
        if self.mods.super_ {
            out.push_str("super+");
        }
        out.push_str(&self.key.config_name());
        out
    }
}

impl FromStr for KeyChord {
    type Err = String;
    /// "l", "ctrl+p", "shift+right", "plus". Tokens are joined by '+'; the last is the key, the rest are
    /// modifiers. The literal '+' key is written "plus" (since '+' is the separator).
    fn from_str(s: &str) -> Result<Self, String> {
        let parts: Vec<&str> = s
            .split('+')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        let (key_tok, mod_toks) = parts
            .split_last()
            .ok_or_else(|| format!("empty key chord '{s}'"))?;
        let mut mods = Mods::NONE;
        for m in mod_toks {
            match m.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => mods.ctrl = true,
                "alt" | "meta" => mods.alt = true,
                "shift" => mods.shift = true,
                "super" | "cmd" | "win" | "logo" => mods.super_ = true,
                other => return Err(format!("unknown modifier '{other}' in '{s}'")),
            }
        }
        Ok(KeyChord {
            key: Key::from_token(key_tok)?,
            mods,
        })
    }
}

/// Input mode - which keymap table is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Viewer,
    /// Thumbnail grid overview (v0.3).
    Grid,
    /// The folder-tree panel has the keyboard focus (v0.5). Not a view mode: the content stays in Viewer
    /// or Grid underneath; the front-end consults this table while the panel is focused.
    Tree,
    /// The compare view (T-051, D-136): its own keys first, then the viewer's.
    Compare,
    /// The collage (T-065, D-141): its own keys first, then the viewer's.
    Collage,
    /// A video is the current file (T-116, D-180): ONLY these keys stay blik's (its file actions);
    /// every other key goes to libmpv, whose own bindings (mpv's defaults, input.conf) act on it.
    Video,
    /// Video tiles (T-161, D-226): ONLY these keys stay blik's (the focus, fill, close); every other
    /// key goes to the focused tile's mpv.
    Tiles,
    // Command (palette) - reserved for later.
}

impl Mode {
    /// The `[keys.<name>]` table name.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Viewer => "viewer",
            Mode::Grid => "grid",
            Mode::Tree => "tree",
            Mode::Compare => "compare",
            Mode::Collage => "collage",
            Mode::Video => "video",
            Mode::Tiles => "tiles",
        }
    }
}

/// A built-in key profile, laid over the keymap after the config (`--keys=NAME`, T-080, D-154).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyProfile {
    /// mpv's keys for the same actions, for a list a controller such as a media library organizer opens: a key whose
    /// mpv action shows on a picture does it; a key mpv spends on video, audio or subtitles keeps
    /// blik's action.
    Mpv,
}

/// The `mpv` profile as config lines: (table, chord, command); "none" unbinds. `<` and `>` are the
/// typed characters (the front-end reads them from the text, any layout). mpv's Alt+arrows move the
/// picture the other way from blik's shift+arrows: Alt+Left moves it right.
const MPV_PROFILE: &[(Mode, &str, &str)] = &[
    (Mode::Viewer, ">", "next"),
    (Mode::Viewer, "enter", "next"),
    (Mode::Viewer, "<", "prev"),
    (Mode::Viewer, "shift+home", "first"),
    (Mode::Viewer, "shift+end", "last"),
    (Mode::Viewer, "f", "toggle_fullscreen"),
    (Mode::Viewer, "esc", "fullscreen_off"),
    (Mode::Viewer, "space", "toggle_play"),
    (Mode::Viewer, "shift+q", "quit"),
    (Mode::Viewer, "ctrl+w", "quit"),
    (Mode::Viewer, "alt+left", "pan_right"),
    (Mode::Viewer, "alt+right", "pan_left"),
    (Mode::Viewer, "alt+up", "pan_down"),
    (Mode::Viewer, "alt+down", "pan_up"),
    // mpv's Alt++: `+` comes with shift on most layouts, or alone from the keypad.
    (Mode::Viewer, "alt+plus", "zoom_in"),
    (Mode::Viewer, "alt+shift+plus", "zoom_in"),
    (Mode::Viewer, "alt+equals", "zoom_in"),
    (Mode::Viewer, "alt+shift+equals", "zoom_in"),
    (Mode::Viewer, "alt+minus", "zoom_out"),
    (Mode::Viewer, "alt+backspace", "fit"),
    // The grid: mpv's F8 (its playlist), and Shift+Enter since blik's own Enter is the grid (D-155).
    (Mode::Viewer, "f8", "toggle_grid"),
    (Mode::Viewer, "shift+enter", "toggle_grid"),
    (Mode::Viewer, "delete", "none"),
    (Mode::Grid, "esc", "fullscreen_off"),
    (Mode::Grid, "f8", "toggle_grid"),
    (Mode::Grid, "shift+enter", "toggle_grid"),
    (Mode::Grid, "delete", "none"),
    (Mode::Compare, "ctrl+d", "compare_link"),
    // On a video (T-195, D-247): the same rule, Esc never quits, Enter is the next file, Delete
    // reaches mpv (its on-screen controls' key); every other video key is mpv's already (D-180).
    (Mode::Video, "esc", "fullscreen_off"),
    (Mode::Video, "enter", "next"),
    (Mode::Video, "delete", "none"),
    // The grid on a video as on a picture (T-207, D-259): mpv's F8 and Shift+Enter.
    (Mode::Video, "f8", "toggle_grid"),
    (Mode::Video, "shift+enter", "toggle_grid"),
    // The tiles window: a config written before 0.6.74 still says `escape = "quit"` there.
    (Mode::Tiles, "esc", "fullscreen_off"),
];

impl KeyProfile {
    /// Every profile's name, for the usage line.
    pub const NAMES: [&'static str; 1] = ["mpv"];

    pub fn name(self) -> &'static str {
        match self {
            KeyProfile::Mpv => "mpv",
        }
    }

    fn entries(self) -> &'static [(Mode, &'static str, &'static str)] {
        match self {
            KeyProfile::Mpv => MPV_PROFILE,
        }
    }
}

impl FromStr for KeyProfile {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim() {
            "mpv" => Ok(KeyProfile::Mpv),
            other => Err(format!(
                "unknown key profile '{other}' (profiles: {})",
                KeyProfile::NAMES.join(", ")
            )),
        }
    }
}

/// mpv's own keys on a video as blik hands them over (D-180's list; T-128, D-245): (keys in config
/// spelling, what mpv's defaults do with them). The help lists the keys blik does not take.
pub const MPV_VIDEO_KEYS: [(&[&str], &str); 10] = [
    (&["left", "right"], "seek 5 s back / ahead"),
    (
        &["shift+left", "shift+right"],
        "seek 1 s back / ahead, exact",
    ),
    (&["down", "up"], "seek 1 min back / ahead"),
    (&["home"], "back to the start"),
    (&["space", "p"], "pause"),
    (&["m"], "mute"),
    (&["9", "0"], "volume down / up"),
    (&[",", "."], "one frame back / ahead"),
    (&["[", "]"], "slower / faster"),
    (&["l"], "A-B loop: set A, set B, clear"),
];

/// The pointer on a video goes to mpv as well (D-180): (what, what mpv's defaults do). mpv 0.42 binds
/// the right click to its context menu (0.41: pause); `--keys=mpv` keeps the pause (D-337). Under blik's
/// strip (`blik_strip`) the right click is blik's menu (T-507).
pub fn video_pointer(blik_strip: bool) -> [(&'static str, &'static str); 2] {
    let menu = if blik_strip {
        "a menu (with --keys=mpv: pause, ctrl + right click the menu)"
    } else {
        "mpv's menu (pause with --keys=mpv)"
    };
    [("right click", menu), ("wheel", "volume")]
}

/// The mouse buttons blik reads, toolkit-free (D-337).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

/// What a click on a picture does (D-337). Normal mode: middle = fit; with `[mouse]
/// click_navigates`, left = next and right = prev. `--keys=mpv` (a media library organizer mode): right always pauses the
/// slideshow (what space does there) and middle is the previous picture, since right is taken.
pub fn picture_click(
    profile: Option<KeyProfile>,
    navigates: bool,
    button: MouseButton,
) -> Option<Command> {
    let mpv = profile == Some(KeyProfile::Mpv);
    match button {
        MouseButton::Left if navigates => Some(Command::Next),
        MouseButton::Right if mpv => Some(Command::TogglePlay),
        MouseButton::Right if navigates => Some(Command::Prev),
        MouseButton::Middle if mpv && navigates => Some(Command::Prev),
        MouseButton::Middle => Some(Command::Fit),
        _ => None,
    }
}

/// Whether a press on a video is blik's pause instead of mpv's own button (D-337): under
/// `--keys=mpv` the right click is `cycle pause`, mpv 0.41's binding (0.42 opens its context menu
/// there); every other button, and every button in normal mode, goes to mpv as it is.
pub fn video_click_pauses(profile: Option<KeyProfile>, button: MouseButton) -> bool {
    profile == Some(KeyProfile::Mpv) && button == MouseButton::Right
}

/// Key-chord -> command tables, one per mode. Built from `defaults()` then overridden/extended by config.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Keymap {
    viewer: HashMap<KeyChord, Command>,
    grid: HashMap<KeyChord, Command>,
    tree: HashMap<KeyChord, Command>,
    /// Only the compare view's own keys; every other key falls through to `viewer` (D-136).
    compare: HashMap<KeyChord, Command>,
    /// Only the collage's own keys; every other key falls through to `viewer` (D-141).
    collage: HashMap<KeyChord, Command>,
    /// blik's keys on a video (D-180); no fall-through: the rest is mpv's.
    video: HashMap<KeyChord, Command>,
    /// blik's keys over video tiles (D-226); no fall-through: the rest is the focused tile's mpv.
    tiles: HashMap<KeyChord, Command>,
    /// The profile laid over the tables (`--keys=NAME`), for what the mouse does (D-337).
    profile: Option<KeyProfile>,
}

impl Keymap {
    /// The built-in defaults: discoverable (arrows, Home/End, +/-, f, digits for scale modes, q/Esc) with
    /// vim-style extras (hjkl, g/G) bound alongside. Preset packs (vim/mc/emacs) come later, on top of this.
    pub fn defaults() -> Self {
        use Command::*;
        use Key::*;
        let p = KeyChord::plain;
        let s = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    shift: true,
                    ..Mods::NONE
                },
            )
        };
        let c = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    ctrl: true,
                    ..Mods::NONE
                },
            )
        };
        let cs = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    ctrl: true,
                    shift: true,
                    ..Mods::NONE
                },
            )
        };
        let a = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    alt: true,
                    ..Mods::NONE
                },
            )
        };
        let as_ = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    alt: true,
                    shift: true,
                    ..Mods::NONE
                },
            )
        };
        let binds: &[(KeyChord, Command)] = &[
            // navigation
            (p(Right), Next),
            (p(Char('l')), Next),
            (p(Char('j')), Next),
            (p(Space), ScrollPageDown),
            (p(PageDown), ScrollPageDown),
            (p(PageUp), ScrollPageUp),
            (p(Left), Prev),
            (p(Char('h')), Prev),
            (p(Char('k')), Prev),
            (p(Backspace), Prev),
            // mpv's playlist keys, the same on pictures and videos (D-185): hold > through a folder
            (p(Char('<')), Prev),
            (p(Char('>')), Next),
            (p(Home), ScrollTop),
            (p(Char('g')), First),
            (p(End), ScrollBottom),
            (s(Char('g')), Last),
            // zoom
            (p(Plus), ZoomIn),
            (p(Equals), ZoomIn),
            (p(Minus), ZoomOut),
            // view reset + scale-mode cycle (0 / shift+0). The four exact modes (scale_actual/fill/width/
            // height) stay config-bindable but are off the digit row - the digits are cull target slots.
            (p(Char('f')), Fit),
            (p(Char('0')), ScaleCycleNext),
            (s(Char('0')), ScaleCyclePrev),
            // rotate (view only)
            (p(Char('r')), RotateCW),
            (s(Char('r')), RotateCCW),
            // write-back (v0.6): alt = "act on the file". alt+r / alt+shift+r rotate ON DISK,
            // alt+h / alt+v flip ON DISK (h/l alone stay navigation), alt+c crops (viewer only -
            // the crop needs the full-size view; `c` alone stays the cull arm toggle).
            (a(Char('r')), WriteRotateCW),
            (as_(Char('r')), WriteRotateCCW),
            (a(Char('h')), WriteFlipHorizontal),
            (a(Char('v')), WriteFlipVertical),
            (a(Char('c')), Crop),
            // batch exports (v0.7): copies into [batch] export_dir, originals untouched
            (a(Char('s')), Shrink),
            (as_(Char('s')), ShrinkPrompt),
            (a(Char('x')), Convert),
            // animation + info + slideshow
            (p(Char('p')), TogglePlay),
            (p(Char(',')), FramePrev),
            (p(Char('.')), FrameNext),
            (p(Char('i')), ToggleInfo),
            // a LUT preview over the picture (T-093): shift+l, l being next
            (s(Char('l')), LutNext),
            // focus peaking + clipping (T-092): shift+f, f being fit
            (s(Char('f')), PeakingToggle),
            // the loupe (T-461): shift+z, z being the compare view's same pixel
            (s(Char('z')), Loupe),
            (p(Char('s')), ToggleSlideshow),
            // slideshow speed and order (D-141): mpv's `[` / `]`
            (p(Char('[')), SlideshowSlower),
            (p(Char(']')), SlideshowFaster),
            (s(Char('s')), SlideshowShuffle),
            // collage (T-065, D-141): w for wall; its own keys are in the collage table below
            (p(Char('w')), CollageToggle),
            // video tiles (T-161, D-226): the videos as tiles, each its own mpv
            (s(Char('w')), TilesToggle),
            // compare view (T-051, D-136): d as in `vim -d`; its own keys are in the compare table below
            (p(Char('d')), CompareToggle),
            (p(Char('n')), ToggleFilter),
            (p(F(11)), ToggleFullscreen),
            // the menu bar in the `toolbar` chrome mode (T-062, D-124)
            (p(F(10)), MenuBar),
            (c(Char('c')), CopyImage),
            // the file dialogs (T-079, D-145)
            (c(Char('o')), OpenFile),
            (cs(Char('o')), OpenFolder),
            (c(Char('s')), SaveCopy),
            (
                KeyChord::new(
                    Char('c'),
                    Mods {
                        ctrl: true,
                        shift: true,
                        ..Mods::NONE
                    },
                ),
                CopyPath,
            ),
            // pan
            (s(Left), PanLeft),
            (s(Right), PanRight),
            (s(Up), PanUp),
            (s(Down), PanDown),
            // cull (v0.2): Delete trashes, Shift+Delete permanently deletes, u undoes. The digit-row
            // move/copy binds (1..9 move, shift+1..9 copy) are added by the loop below.
            (p(Delete), Trash),
            (s(Delete), DeletePermanent),
            (p(Char('u')), Undo),
            (s(Char('u')), Redo),
            (p(Char('m')), MarkToggle),
            (s(Char('m')), MarkClear),
            // T-329 (D-341 R1): a range from the last marked picture, the list's marks inverted
            (as_(Char('m')), MarkRange),
            (cs(Char('m')), MarkInvert),
            // T-463 (D-424): the marks of this burst swapped
            (c(Char('g')), BurstSwapMarks),
            // T-164 (D-253): sort by sharpness, mark below the shown picture
            (s(Char('o')), SortNext),
            // T-328 (D-341 R5): time group to time group; on a video ctrl+arrows stay mpv's
            (c(Right), GroupNext),
            (c(Left), GroupPrev),
            (a(Char('m')), MarkBelow),
            // T-101 (D-271): keep the sharpest of each near-duplicate group, mark the rest
            (a(Char('d')), MarkDupesKeepSharpest),
            // T-200 (D-279): filter by rating, label, screenshots; T-227 (D-281): rename
            (c(Char('f')), FilterBar),
            (a(Char('f')), FilterStars),
            (p(F(2)), RenameMarked),
            // T-459: the shown picture from the disk again
            (p(F(5)), Reload),
            // cull safety: `c` arms/disarms the 1-9 move/copy keys (locked by default, see [cull] config)
            (p(Char('c')), ToggleCullArm),
            // grid overview toggle (Enter); Shift+Enter too, the mpv profile's key (T-207, D-259)
            (p(Enter), ToggleGrid),
            (s(Enter), ToggleGrid),
            // folder tree (v0.5): t shows the panel and focuses it, Tab hops focus, ctrl+r = recent dirs
            // (`r` is rotate here)
            (p(Char('t')), ToggleTree),
            (p(Tab), TreeHop),
            (c(Char('r')), Recent),
            // a comic book opened from its folder (T-182, D-237): alt+Up goes back to it there
            (a(Up), LeaveBook),
            // two-page spreads (T-180, D-241): b on / off, shift+b shifts the pairing by a page
            (p(Char('b')), SpreadToggle),
            (s(Char('b')), SpreadShift),
            // right to left (T-181, D-242): alt+b flips the reading order for the session
            (a(Char('b')), ReadingOrder),
            // open with (T-021, D-089): o = the chooser, e = [open_with] entry 1 (the editor)
            (p(Char('o')), OpenWithMenu),
            (p(Char('e')), OpenWith(1)),
            // key help (T-028): `?` (some layouts send shift+/), F1
            (p(Char('?')), Help),
            (s(Char('/')), Help),
            (p(F(1)), Help),
            // the command palette (T-332, D-330)
            (p(Char(':')), Palette),
            (c(Char('p')), Palette),
            // quit
            (p(Char('q')), Quit),
            (p(Esc), Quit),
        ];
        let mut viewer = HashMap::new();
        for (chord, cmd) in binds {
            viewer.insert(*chord, *cmd);
        }
        // Digit row: N moves the current/marked to target slot N; shift+N copies (slots 1..=9).
        for n in 1..=9u8 {
            let c = char::from_digit(n as u32, 10).expect("1..=9 is a decimal digit");
            viewer.insert(KeyChord::plain(Key::Char(c)), Command::MoveToTarget(n));
            viewer.insert(
                KeyChord::new(
                    Key::Char(c),
                    Mods {
                        shift: true,
                        ..Mods::NONE
                    },
                ),
                Command::CopyToTarget(n),
            );
        }
        // Grid overview keymap (v0.3): the grid cursor IS the playlist cursor. Enter returns to the viewer
        // at the selected cell; left/right (h/l) step one cell, up/down (k/j) one row, PageUp/PageDown a
        // page. Cull keys mirror the viewer - they act on the marked-or-current set, same as in the viewer.
        let grid_binds: &[(KeyChord, Command)] = &[
            (p(Enter), ToggleGrid),
            (s(Enter), ToggleGrid),
            // video tiles (T-161, D-226): the marked videos, else the videos from the cursor on
            (s(Char('w')), TilesToggle),
            // cell + row + page nav
            (p(Right), Next),
            (p(Char('l')), Next),
            (p(Left), Prev),
            (p(Char('h')), Prev),
            (p(Up), GridUp),
            (p(Char('k')), GridUp),
            (p(Down), GridDown),
            (p(Char('j')), GridDown),
            (p(PageUp), GridPageUp),
            (p(PageDown), GridPageDown),
            // the cells' size (T-307, D-324): + / = larger, - smaller; ctrl+wheel and a pinch too
            (p(Plus), GridLarger),
            (p(Equals), GridLarger),
            (p(Minus), GridSmaller),
            // T-514 (D-422): the names under the pictures
            (s(Char('n')), GridNames),
            // T-463 (D-424): every burst in one cell
            (a(Char('g')), BurstFold),
            (p(Home), First),
            (p(Char('g')), First),
            (p(End), Last),
            (s(Char('g')), Last),
            (p(Char('s')), ToggleSlideshow),
            (p(F(11)), ToggleFullscreen),
            // the menu bar in the `toolbar` chrome mode (T-062, D-124)
            (p(F(10)), MenuBar),
            (c(Char('c')), CopyImage),
            // the file dialogs (T-079, D-145)
            (c(Char('o')), OpenFile),
            (cs(Char('o')), OpenFolder),
            (c(Char('s')), SaveCopy),
            (
                KeyChord::new(
                    Char('c'),
                    Mods {
                        ctrl: true,
                        shift: true,
                        ..Mods::NONE
                    },
                ),
                CopyPath,
            ),
            // write-back on the cursor image (v0.6)
            (a(Char('r')), WriteRotateCW),
            (as_(Char('r')), WriteRotateCCW),
            (a(Char('h')), WriteFlipHorizontal),
            (a(Char('v')), WriteFlipVertical),
            // batch exports (v0.7) of the marked-or-current set
            (a(Char('s')), Shrink),
            (as_(Char('s')), ShrinkPrompt),
            (a(Char('x')), Convert),
            // cull from the grid (marked-or-current set)
            (p(Delete), Trash),
            (s(Delete), DeletePermanent),
            (p(Char('u')), Undo),
            (s(Char('u')), Redo),
            (p(Char('m')), MarkToggle),
            (s(Char('m')), MarkClear),
            // T-329 (D-341 R1): a range from the last marked picture, the list's marks inverted
            (as_(Char('m')), MarkRange),
            (cs(Char('m')), MarkInvert),
            // T-463 (D-424): the marks of this burst swapped
            (c(Char('g')), BurstSwapMarks),
            // T-164 (D-253): sort by sharpness, mark below the shown picture
            (s(Char('o')), SortNext),
            // T-328 (D-341 R5): time group to time group; on a video ctrl+arrows stay mpv's
            (c(Right), GroupNext),
            (c(Left), GroupPrev),
            (a(Char('m')), MarkBelow),
            // T-101 (D-271): keep the sharpest of each near-duplicate group, mark the rest
            (a(Char('d')), MarkDupesKeepSharpest),
            // T-200 (D-279): filter by rating, label, screenshots; T-227 (D-281): rename
            (c(Char('f')), FilterBar),
            (a(Char('f')), FilterStars),
            (p(F(2)), RenameMarked),
            // T-459: the shown picture from the disk again
            (p(F(5)), Reload),
            (p(Char('c')), ToggleCullArm),
            // folder tree (v0.5)
            // T-106 (D-282): the selected picture's panel, as [info] shows says
            (p(Char('i')), ToggleInfo),
            (p(Char('t')), ToggleTree),
            (p(Tab), TreeHop),
            (c(Char('r')), Recent),
            // a comic book opened from its folder (T-182, D-237): alt+Up goes back to it there
            (a(Up), LeaveBook),
            // open with (T-021, D-089): o = the chooser, e = [open_with] entry 1 (the editor)
            (p(Char('o')), OpenWithMenu),
            (p(Char('e')), OpenWith(1)),
            // key help (T-028): `?` (some layouts send shift+/), F1
            (p(Char('?')), Help),
            (s(Char('/')), Help),
            (p(F(1)), Help),
            // the command palette (T-332, D-330)
            (p(Char(':')), Palette),
            (c(Char('p')), Palette),
            // quit
            (p(Char('q')), Quit),
            (p(Esc), Quit),
        ];
        let mut grid = HashMap::new();
        for (chord, cmd) in grid_binds {
            grid.insert(*chord, *cmd);
        }
        // Digit row in the grid too: N moves the current/marked into slot N; shift+N copies (slots 1..=9).
        for n in 1..=9u8 {
            let c = char::from_digit(n as u32, 10).expect("1..=9 is a decimal digit");
            grid.insert(KeyChord::plain(Key::Char(c)), Command::MoveToTarget(n));
            grid.insert(
                KeyChord::new(
                    Key::Char(c),
                    Mods {
                        shift: true,
                        ..Mods::NONE
                    },
                ),
                Command::CopyToTarget(n),
            );
        }
        // Folder-tree keymap (v0.5, DESIGN sec 5 "Folder TREE"): live only while the panel has the focus.
        // vim-style + arrows for the cursor, l/h expand-or-child / collapse-or-parent, Enter loads the
        // folder, DIGITS SET TARGET N (never cull - the split the spike proved), n new folder, `.` hidden
        // dirs, c counts, Tab / Escape hop back to the content, t hides the panel, q quits.
        let tree_binds: &[(KeyChord, Command)] = &[
            (p(Down), TreeDown),
            (p(Char('j')), TreeDown),
            (p(Up), TreeUp),
            (p(Char('k')), TreeUp),
            (p(Right), TreeExpand),
            (p(Char('l')), TreeExpand),
            (p(Left), TreeCollapse),
            (p(Char('h')), TreeCollapse),
            (p(PageUp), TreePageUp),
            (p(PageDown), TreePageDown),
            (p(Home), TreeHome),
            (p(Char('g')), TreeHome),
            (p(End), TreeEnd),
            (s(Char('g')), TreeEnd),
            (p(Space), TreeToggleExpand),
            (p(Enter), TreeOpen),
            (s(Enter), TreeOpenRecursive),
            (p(Char('n')), TreeNewFolder),
            (p(Char('.')), TreeToggleHidden),
            (p(Char('c')), TreeToggleCounts),
            (p(Char('r')), Recent),
            (c(Char('r')), Recent),
            (p(Tab), TreeHop),
            (p(Esc), TreeHop),
            (p(Char('t')), ToggleTree),
            (p(F(10)), MenuBar),
            // key help (T-028): `?` (some layouts send shift+/), F1
            (p(Char('?')), Help),
            (s(Char('/')), Help),
            (p(F(1)), Help),
            // the command palette (T-332, D-330)
            (p(Char(':')), Palette),
            (c(Char('p')), Palette),
            (p(Char('q')), Quit),
        ];
        let mut tree = HashMap::new();
        for (chord, cmd) in tree_binds {
            tree.insert(*chord, *cmd);
        }
        for n in 1..=9u8 {
            let c = char::from_digit(n as u32, 10).expect("1..=9 is a decimal digit");
            tree.insert(KeyChord::plain(Key::Char(c)), Command::SetTarget(n));
        }
        // Compare view (T-051, D-136): these over the viewer's keys; Esc closes compare instead of quitting.
        let compare_binds: &[(KeyChord, Command)] = &[
            (p(Char('d')), CompareToggle),
            (p(Esc), CompareToggle),
            (p(Char('x')), CompareSwap),
            (s(Char('x')), ComparePromote),
            (p(Char('b')), CompareBlink),
            (p(Char('v')), CompareFlip),
            (s(Char('d')), CompareLink),
            (p(Char('z')), CompareLinkMode),
            (p(Char('a')), ComparePin),
            (s(Char('a')), CompareUnpin),
            (c(Tab), CompareNextPane),
        ];
        let compare = compare_binds.iter().copied().collect();
        // Collage (T-065, D-141): these over the viewer's keys; Esc closes the collage.
        let collage_binds: &[(KeyChord, Command)] = &[
            (p(Char('w')), CollageToggle),
            (p(Esc), CollageToggle),
            (p(Left), CollageLeft),
            (p(Char('h')), CollageLeft),
            (p(Right), CollageRight),
            (p(Char('l')), CollageRight),
            (p(Up), CollageUp),
            (p(Char('k')), CollageUp),
            (p(Down), CollageDown),
            (p(Char('j')), CollageDown),
            (p(Space), CollagePageNext),
            (p(Backspace), CollagePagePrev),
            (p(Plus), CollageMore),
            (p(Equals), CollageMore),
            (p(Minus), CollageFewer),
            (p(Char('v')), CollageLayout),
            (p(Char('r')), CollageSlideshowMode),
            (p(Enter), CollageOpen),
        ];
        let collage = collage_binds.iter().copied().collect();
        // A video (T-116, D-180): blik keeps its file actions, mpv gets every other key. m is mpv's
        // mute, so the mark moves to ctrl+m; the digits move / copy only while the cull is armed (the
        // front-end hands them to mpv otherwise).
        let ctrl = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    ctrl: true,
                    ..Mods::NONE
                },
            )
        };
        let ctrl_shift = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    ctrl: true,
                    shift: true,
                    ..Mods::NONE
                },
            )
        };
        let mut video: HashMap<KeyChord, Command> = [
            (p(Char('<')), Prev),
            (p(Char('>')), Next),
            (p(Delete), Trash),
            (s(Delete), DeletePermanent),
            (p(Char('u')), Undo),
            (s(Char('u')), Redo),
            (ctrl(Char('m')), MarkToggle),
            (a(Char('x')), VideoTools),
            // D-274: i is blik's info on a video as on a picture, shift+i mpv's stats page (its I)
            (p(Char('i')), ToggleInfo),
            (s(Char('i')), VideoStats),
            (p(Char('c')), ToggleCullArm),
            (p(Enter), ToggleGrid),
            (s(Enter), ToggleGrid),
            (p(Char('t')), ToggleTree),
            (p(Tab), TreeHop),
            // the collage from a video too (D-264): mpv's w (panscan -0.1) is given up, W stays mpv's
            (p(Char('w')), CollageToggle),
            (p(F(10)), MenuBar),
            (p(F(11)), ToggleFullscreen),
            (p(Char('?')), Help),
            (p(F(1)), Help),
            // the palette on `:` only: ctrl+p stays mpv's menu (D-330)
            (p(Char(':')), Palette),
            (ctrl(Char('o')), OpenFile),
            (ctrl_shift(Char('o')), OpenFolder),
            (p(Char('q')), Quit),
            (p(Esc), Quit),
        ]
        .into_iter()
        .collect();
        for n in 1..=9u8 {
            let c = char::from_digit(n as u32, 10).expect("1..=9 is a decimal digit");
            video.insert(KeyChord::plain(Key::Char(c)), Command::MoveToTarget(n));
            video.insert(s(Key::Char(c)), Command::CopyToTarget(n));
        }
        // Video tiles (T-161, D-226): the focus, fill and close stay blik's, mpv gets every other key
        // of the focused tile. q closes one tile as q closes an mpv window.
        let tiles: HashMap<KeyChord, Command> = [
            (p(Tab), TileNext),
            (s(Tab), TilePrev),
            // a controller may bind Tab on a tile (a media library organizer's info panel); mpv 0.41 binds no Ctrl+Tab (D-277)
            (c(Tab), TileNext),
            (cs(Tab), TilePrev),
            (a(Left), TileLeft),
            (a(Right), TileRight),
            (a(Up), TileUp),
            (a(Down), TileDown),
            (a(Enter), TileFill),
            (p(Char('q')), TileClose),
            // mpv 0.41 binds no Alt+l (D-229)
            (a(Char('l')), TilesLayout),
            // the tiles' order (T-225, D-275): mpv 0.41 binds no Alt+b and no Alt+Shift+arrows
            (a(Char('b')), TileBig),
            (as_(Left), TileMoveLeft),
            (as_(Right), TileMoveRight),
            (as_(Up), TileMoveUp),
            (as_(Down), TileMoveDown),
            // the size (T-226, D-276): mpv 0.41 binds no Alt+[ and no Alt+]
            (a(Char(']')), TileGrow),
            (a(Char('[')), TileShrink),
            // the bar's buttons (T-364, D-363): mpv 0.42 binds no Alt+p and no Alt+a
            (a(Char('p')), TilesPauseAll),
            (a(Char('a')), TilesSound),
            // the reorder mode (T-365, D-363): mpv 0.42 binds no Alt+o
            (a(Char('o')), TilesReorder),
            // close every tile (T-388, D-375): mpv 0.42 binds no Alt+q
            (a(Char('q')), TilesCloseAll),
            // clip screens (T-216, D-291): only while screens are open; else mpv's PGDWN / PGUP
            (p(PageDown), ClipScreenNext),
            (p(PageUp), ClipScreenPrev),
            // the pick (T-219): only while screens are open; mpv 0.41 binds neither y nor =
            (p(Char('y')), ClipPick),
            (p(Equals), ClipPickSame),
            (s(Char('w')), TilesToggle),
            // a tile's info as a single video's (T-231, D-278): i blik's panel, shift+i mpv's stats
            (p(Char('i')), ToggleInfo),
            (s(Char('i')), VideoStats),
            (p(F(10)), MenuBar),
            (p(F(11)), ToggleFullscreen),
            (p(Char('?')), Help),
            (p(F(1)), Help),
            // the palette on `:` only: ctrl+p stays the tile's mpv menu (D-330)
            (p(Char(':')), Palette),
            // Esc never quits the tiles window, with either key set (T-207, D-259): it leaves a
            // filled tile, else fullscreen, else nothing; q closes one tile at a time.
            (p(Esc), FullscreenOff),
        ]
        .into_iter()
        .collect();
        Keymap {
            viewer,
            grid,
            tree,
            compare,
            collage,
            video,
            tiles,
            profile: None,
        }
    }

    fn table_mut(&mut self, mode: Mode) -> &mut HashMap<KeyChord, Command> {
        match mode {
            Mode::Viewer => &mut self.viewer,
            Mode::Grid => &mut self.grid,
            Mode::Tree => &mut self.tree,
            Mode::Compare => &mut self.compare,
            Mode::Collage => &mut self.collage,
            Mode::Video => &mut self.video,
            Mode::Tiles => &mut self.tiles,
        }
    }

    /// The command bound to `chord` in `mode`, if any. `+` is typed with shift on a US keyboard and
    /// without it on others or on the keypad, so shift and `+` with no binding of its own is `+`.
    pub fn lookup(&self, mode: Mode, chord: &KeyChord) -> Option<Command> {
        self.bound(mode, chord).or_else(|| {
            let mut plain = *chord;
            plain.mods.shift = false;
            (chord.key == Key::Plus && chord.mods.shift)
                .then(|| self.bound(mode, &plain))
                .flatten()
        })
    }

    fn bound(&self, mode: Mode, chord: &KeyChord) -> Option<Command> {
        match mode {
            Mode::Viewer => self.viewer.get(chord).copied(),
            Mode::Grid => self.grid.get(chord).copied(),
            Mode::Tree => self.tree.get(chord).copied(),
            Mode::Compare => self
                .compare
                .get(chord)
                .or_else(|| self.viewer.get(chord))
                .copied(),
            Mode::Collage => self
                .collage
                .get(chord)
                .or_else(|| self.viewer.get(chord))
                .copied(),
            Mode::Video => self.video.get(chord).copied(),
            Mode::Tiles => self.tiles.get(chord).copied(),
        }
    }

    /// Every live binding of `mode` - defaults with the config applied - as (chord in config spelling,
    /// command), ordered by [`Command::GROUPS`], then command name, then chord: the help overlay's
    /// rows (T-028).
    pub fn bindings(&self, mode: Mode) -> Vec<(String, Command)> {
        let table = match mode {
            Mode::Viewer | Mode::Compare | Mode::Collage => &self.viewer,
            Mode::Grid => &self.grid,
            Mode::Tree => &self.tree,
            Mode::Video => &self.video,
            Mode::Tiles => &self.tiles,
        };
        // Compare and the collage: their own keys, then the viewer's they do not cover.
        let own = match mode {
            Mode::Compare => Some(&self.compare),
            Mode::Collage => Some(&self.collage),
            _ => None,
        };
        let mut out: Vec<(String, Command)> = table
            .iter()
            .filter(|(chord, _)| own.is_none_or(|o| !o.contains_key(chord)))
            .map(|(chord, cmd)| (chord.config_name(), *cmd))
            .collect();
        if let Some(o) = own {
            out.extend(o.iter().map(|(chord, cmd)| (chord.config_name(), *cmd)));
        }
        let rank = |c: Command| Command::GROUPS.iter().position(|g| *g == c.group());
        out.sort_by(|a, b| {
            (rank(a.1), a.1.name(), a.0.len(), &a.0).cmp(&(rank(b.1), b.1.name(), b.0.len(), &b.0))
        });
        out
    }

    /// Whether blik takes `chord` on a video itself (D-180): a `[keys.video]` binding does, a digit's
    /// cull target only while the cull is armed; every other key goes to mpv.
    pub fn video_takes(&self, chord: &KeyChord, cull_armed: bool) -> bool {
        match self.lookup(Mode::Video, chord) {
            Some(Command::MoveToTarget(_) | Command::CopyToTarget(_)) => cull_armed,
            Some(_) => true,
            None => false,
        }
    }

    /// A collage cell's video shown full size (T-209, D-262): the collage's way back to its page and
    /// its way out (`collage_open`, `collage` in `[keys.collage]`) come before `[keys.video]`, where
    /// Enter opens the grid and Esc quits; every other key goes to the video as
    /// [`Keymap::video_takes`] says.
    pub fn collage_video_takes(&self, chord: &KeyChord) -> Option<Command> {
        self.collage
            .get(chord)
            .copied()
            .filter(|c| matches!(c, Command::CollageOpen | Command::CollageToggle))
    }

    /// The help's video section (T-128, D-245): each row of [`MPV_VIDEO_KEYS`] with the keys of it
    /// that reach mpv (the ones blik does not take, [`Keymap::video_takes`]); a row left with no key
    /// is dropped.
    pub fn mpv_video_keys(&self, cull_armed: bool) -> Vec<(Vec<&'static str>, &'static str)> {
        MPV_VIDEO_KEYS
            .iter()
            .filter_map(|(keys, what)| {
                let free: Vec<&'static str> = keys
                    .iter()
                    .copied()
                    .filter(|k| {
                        let chord: KeyChord = k.parse().expect("MPV_VIDEO_KEYS spells chords");
                        !self.video_takes(&chord, cull_armed)
                    })
                    .collect();
                (!free.is_empty()).then_some((free, *what))
            })
            .collect()
    }

    /// Bind (or rebind) a chord.
    pub fn bind(&mut self, mode: Mode, chord: KeyChord, cmd: Command) {
        self.table_mut(mode).insert(chord, cmd);
    }

    /// Remove a binding (config command "none"/"unbind" disables a default).
    pub fn unbind(&mut self, mode: Mode, chord: &KeyChord) {
        self.table_mut(mode).remove(chord);
    }

    /// Apply `(chord_string, command_string)` config entries in order, overriding/extending the mode (a
    /// later entry for the same key wins). Returns a warning per entry that failed to parse (bad key or
    /// command - skipped, never fatal), per pair of spellings that name the SAME key (`esc` and `escape`,
    /// `L` and `l` - the later one silently won before), and per `super+` chord (no front-end delivers the
    /// Super modifier today, so such a bind never fires).
    pub fn apply_table(&mut self, mode: Mode, entries: &[(String, String)]) -> Vec<String> {
        let mode_name = mode.name();
        let mut warnings = Vec::new();
        let mut seen: HashMap<KeyChord, &str> = HashMap::new();
        for (k, c) in entries {
            let chord = match k.parse::<KeyChord>() {
                Ok(ch) => ch,
                Err(e) => {
                    warnings.push(format!("[keys.{mode_name}] {e}"));
                    continue;
                }
            };
            if let Some(earlier) = seen.insert(chord, k.as_str()) {
                warnings.push(format!(
                    "[keys.{mode_name}] '{k}' is the same key as '{earlier}' above - the later line wins"
                ));
            }
            if chord.mods.super_ {
                warnings.push(format!(
                    "[keys.{mode_name}] '{k}': the super modifier is not delivered by the egui front-end, so this bind never fires"
                ));
            }
            let cmd_str = c.trim();
            if cmd_str == "none" || cmd_str == "unbind" {
                self.unbind(mode, &chord);
                continue;
            }
            match cmd_str.parse::<Command>() {
                Ok(cmd) => self.bind(mode, chord, cmd),
                Err(e) => warnings.push(format!("[keys.{mode_name}] '{k}': {e}")),
            }
        }
        warnings
    }

    /// The key profile laid over this keymap, if any (`--keys=NAME`).
    pub fn profile(&self) -> Option<KeyProfile> {
        self.profile
    }

    /// Lay a key profile over the keymap (T-080, D-154): after the config's `[keys.*]` tables, which
    /// the first start writes in full and would otherwise undo it. Returns `apply_table`'s warnings
    /// (none for a built-in profile; a unit test holds that).
    pub fn apply_profile(&mut self, profile: KeyProfile) -> Vec<String> {
        self.profile = Some(profile);
        let mut warnings = Vec::new();
        for mode in [
            Mode::Viewer,
            Mode::Grid,
            Mode::Compare,
            Mode::Video,
            Mode::Tiles,
        ] {
            let entries: Vec<(String, String)> = profile
                .entries()
                .iter()
                .filter(|(m, _, _)| *m == mode)
                .map(|(_, k, c)| (k.to_string(), c.to_string()))
                .collect();
            warnings.extend(
                self.apply_table(mode, &entries)
                    .into_iter()
                    .map(|w| format!("key profile {}: {w}", profile.name())),
            );
        }
        warnings
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn mpv_names_follow_mpv_input_conf() {
        let ch = |k: Key, ctrl: bool, alt: bool, shift: bool| {
            KeyChord::new(
                k,
                Mods {
                    ctrl,
                    alt,
                    shift,
                    super_: false,
                },
            )
            .mpv_name()
        };
        let n = |k: Key| ch(k, false, false, false);
        assert_eq!(n(Key::Right).as_deref(), Some("RIGHT"));
        assert_eq!(n(Key::Space).as_deref(), Some("SPACE"));
        assert_eq!(n(Key::Char('m')).as_deref(), Some("m"));
        assert_eq!(n(Key::Char('9')).as_deref(), Some("9"));
        assert_eq!(n(Key::Char('.')).as_deref(), Some("."));
        assert_eq!(n(Key::Char('<')).as_deref(), Some("<"));
        assert_eq!(n(Key::PageDown).as_deref(), Some("PGDWN"));
        assert_eq!(n(Key::Delete).as_deref(), Some("DEL"));
        assert_eq!(n(Key::Backspace).as_deref(), Some("BS"));
        assert_eq!(n(Key::F(8)).as_deref(), Some("F8"));
        assert_eq!(
            ch(Key::Char('q'), false, false, true).as_deref(),
            Some("Q"),
            "a shifted letter is mpv's capital"
        );
        assert_eq!(
            ch(Key::Left, true, false, false).as_deref(),
            Some("Ctrl+LEFT")
        );
        assert_eq!(
            ch(Key::Right, false, true, true).as_deref(),
            Some("Alt+Shift+RIGHT")
        );
        assert_eq!(ch(Key::Char('?'), false, false, true).as_deref(), Some("?"));
        let sup = KeyChord::new(
            Key::Char('x'),
            Mods {
                super_: true,
                ..Mods::NONE
            },
        );
        assert_eq!(sup.mpv_name(), None);
    }

    #[test]
    fn angle_brackets_move_on_pictures_as_on_videos() {
        // D-185: holding > riffles a folder of pictures and videos alike
        let km = Keymap::defaults();
        for mode in [Mode::Viewer, Mode::Video] {
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::Char('<'))),
                Some(Command::Prev),
                "{mode:?}"
            );
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::Char('>'))),
                Some(Command::Next),
                "{mode:?}"
            );
        }
    }

    #[test]
    fn tiles_keep_only_focus_fill_and_close() {
        // D-226: Tab / shift+Tab, alt+arrows, alt+enter, q are blik's; the rest is the focused mpv's
        let km = Keymap::defaults();
        let look = |k: KeyChord| km.lookup(Mode::Tiles, &k);
        let p = KeyChord::plain;
        let shift = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    shift: true,
                    ..Mods::NONE
                },
            )
        };
        let alt = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    alt: true,
                    ..Mods::NONE
                },
            )
        };
        assert_eq!(look(p(Key::Tab)), Some(Command::TileNext));
        assert_eq!(look(shift(Key::Tab)), Some(Command::TilePrev));
        let ctrl = |shift: bool| {
            KeyChord::new(
                Key::Tab,
                Mods {
                    ctrl: true,
                    shift,
                    ..Mods::NONE
                },
            )
        };
        // D-277: Ctrl+Tab cycles too, in both key sets (a media library organizer binds Tab on a tile)
        assert_eq!(look(ctrl(false)), Some(Command::TileNext));
        assert_eq!(look(ctrl(true)), Some(Command::TilePrev));
        let mut mpv = Keymap::defaults();
        assert_eq!(mpv.apply_profile(KeyProfile::Mpv), Vec::<String>::new());
        assert_eq!(
            mpv.lookup(Mode::Tiles, &ctrl(false)),
            Some(Command::TileNext)
        );
        assert_eq!(
            mpv.lookup(Mode::Tiles, &ctrl(true)),
            Some(Command::TilePrev)
        );
        // D-278: i is blik's panel on a tile too, shift+i mpv's stats, in both key sets
        for k in [&km, &mpv] {
            assert_eq!(
                k.lookup(Mode::Tiles, &p(Key::Char('i'))),
                Some(Command::ToggleInfo)
            );
            assert_eq!(
                k.lookup(Mode::Tiles, &shift(Key::Char('i'))),
                Some(Command::VideoStats)
            );
        }
        assert_eq!(look(alt(Key::Left)), Some(Command::TileLeft));
        assert_eq!(look(alt(Key::Right)), Some(Command::TileRight));
        assert_eq!(look(alt(Key::Up)), Some(Command::TileUp));
        assert_eq!(look(alt(Key::Down)), Some(Command::TileDown));
        assert_eq!(look(alt(Key::Enter)), Some(Command::TileFill));
        assert_eq!(look(p(Key::Char('q'))), Some(Command::TileClose));
        assert_eq!(look(alt(Key::Char('l'))), Some(Command::TilesLayout));
        assert_eq!(look(shift(Key::Char('w'))), Some(Command::TilesToggle));
        // mpv's keys reach the tile: arrows, space, m, <, >, digits, Enter
        for k in [
            Key::Left,
            Key::Right,
            Key::Space,
            Key::Char('m'),
            Key::Char('<'),
            Key::Char('>'),
            Key::Char('1'),
            Key::Enter,
            Key::Char('w'),
        ] {
            assert_eq!(look(p(k)), None, "{k:?}");
        }
        // shift+w opens the tiles from the viewer and the grid
        for mode in [Mode::Viewer, Mode::Grid] {
            assert_eq!(
                km.lookup(mode, &shift(Key::Char('w'))),
                Some(Command::TilesToggle),
                "{mode:?}"
            );
        }
        for c in [
            Command::TilesToggle,
            Command::TileNext,
            Command::TilePrev,
            Command::TileLeft,
            Command::TileRight,
            Command::TileUp,
            Command::TileDown,
            Command::TileFill,
            Command::TileClose,
            Command::TilesLayout,
        ] {
            assert_eq!(c.name().parse::<Command>(), Ok(c), "{}", c.name());
            assert_eq!(c.group(), "tiles");
            assert!(!c.repeats(), "{}", c.name());
        }
    }

    #[test]
    fn a_video_keeps_only_blik_file_actions() {
        let km = Keymap::defaults();
        let look = |k: KeyChord| km.lookup(Mode::Video, &k);
        let p = KeyChord::plain;
        let ctrl = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    ctrl: true,
                    ..Mods::NONE
                },
            )
        };
        // mpv's: arrows, space, m, 0, f, s, comma / period, l - nothing of blik's; i is blik's info
        // and shift+i mpv's stats page through blik (D-274)
        for k in [
            Key::Right,
            Key::Left,
            Key::Up,
            Key::Down,
            Key::Space,
            Key::Char('m'),
            Key::Char('0'),
            Key::Char('f'),
            Key::Char('s'),
            Key::Char(','),
            Key::Char('.'),
            Key::Char('l'),
            Key::Char('p'),
        ] {
            assert_eq!(look(p(k)), None, "{k:?} is mpv's on a video");
        }
        assert_eq!(look(p(Key::Char('i'))), Some(Command::ToggleInfo));
        assert_eq!(
            look(KeyChord::new(
                Key::Char('i'),
                Mods {
                    shift: true,
                    ..Mods::NONE
                }
            )),
            Some(Command::VideoStats)
        );
        assert_eq!(look(p(Key::Char('>'))), Some(Command::Next));
        assert_eq!(look(p(Key::Char('<'))), Some(Command::Prev));
        assert_eq!(look(p(Key::Delete)), Some(Command::Trash));
        assert_eq!(look(ctrl(Key::Char('m'))), Some(Command::MarkToggle));
        assert_eq!(look(p(Key::Char('9'))), Some(Command::MoveToTarget(9)));
        assert_eq!(look(p(Key::Char('q'))), Some(Command::Quit));
        assert_eq!(look(p(Key::Enter)), Some(Command::ToggleGrid));
        // alt+x: the video tools (D-197), the picture's convert key; mpv binds no alt+x
        let alt_x = KeyChord::new(
            Key::Char('x'),
            Mods {
                alt: true,
                ..Mods::NONE
            },
        );
        assert_eq!(look(alt_x), Some(Command::VideoTools));
        assert_eq!(km.lookup(Mode::Viewer, &alt_x), Some(Command::Convert));
        // the viewer keeps m as the mark
        assert_eq!(
            km.lookup(Mode::Viewer, &p(Key::Char('m'))),
            Some(Command::MarkToggle)
        );
    }

    #[test]
    fn the_help_lists_the_mpv_keys_blik_does_not_take() {
        for (keys, _) in MPV_VIDEO_KEYS {
            for k in keys {
                assert!(k.parse::<KeyChord>().is_ok(), "{k}");
            }
        }
        let mut km = Keymap::defaults();
        let all: usize = MPV_VIDEO_KEYS.iter().map(|(k, _)| k.len()).sum();
        let count = |rows: &[(Vec<&str>, &str)]| rows.iter().map(|(k, _)| k.len()).sum::<usize>();
        // the defaults take none of mpv's keys; a cull target digit is blik's only while armed
        assert_eq!(count(&km.mpv_video_keys(false)), all);
        let armed = km.mpv_video_keys(true);
        let volume = armed.iter().find(|(_, w)| w.starts_with("volume"));
        assert_eq!(volume.map(|(k, _)| k.clone()), Some(vec!["0"]), "{armed:?}");
        assert!(km.video_takes(&KeyChord::plain(Key::Char('9')), true));
        assert!(!km.video_takes(&KeyChord::plain(Key::Char('9')), false));
        // a swapped m (D-180: config can swap it) drops the mute row; space alone leaves p in pause
        let w = km.apply_table(
            Mode::Video,
            &[
                ("m".into(), "mark_toggle".into()),
                ("space".into(), "next".into()),
            ],
        );
        assert!(w.is_empty(), "{w:?}");
        let rows = km.mpv_video_keys(false);
        assert!(!rows.iter().any(|(_, w)| *w == "mute"), "{rows:?}");
        let pause = rows.iter().find(|(_, w)| *w == "pause");
        assert_eq!(pause.map(|(k, _)| k.clone()), Some(vec!["p"]), "{rows:?}");
        assert_eq!(count(&rows), all - 2);
    }

    #[test]
    fn apply_table_warns_on_same_key_spellings_and_super() {
        let mut km = Keymap::defaults();
        let entries = vec![
            ("escape".to_string(), "next".to_string()),
            ("esc".to_string(), "none".to_string()),
            ("super+x".to_string(), "fit".to_string()),
            ("L".to_string(), "prev".to_string()),
            ("l".to_string(), "next".to_string()),
        ];
        let w = km.apply_table(Mode::Viewer, &entries);
        assert_eq!(w.len(), 3, "{w:?}");
        assert!(
            w[0].contains("'esc' is the same key as 'escape'"),
            "{}",
            w[0]
        );
        assert!(w[1].contains("super modifier"), "{}", w[1]);
        assert!(w[2].contains("'l' is the same key as 'L'"), "{}", w[2]);
        // Later line wins: esc = none unbound it; l = next won over L = prev.
        assert_eq!(km.lookup(Mode::Viewer, &KeyChord::plain(Key::Esc)), None);
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('l'))),
            Some(Command::Next)
        );
    }

    #[test]
    fn only_movement_commands_repeat() {
        for c in [
            Command::Trash,
            Command::DeletePermanent,
            Command::Undo,
            Command::Redo,
            Command::MarkToggle,
            Command::MarkClear,
            Command::SortNext,
            Command::MarkBelow,
            Command::MarkDupesKeepSharpest,
            Command::ToggleCullArm,
            Command::MoveToTarget(1),
            Command::CopyToTarget(9),
            Command::ToggleGrid,
            Command::ToggleSlideshow,
            Command::CompareToggle,
            Command::CompareSwap,
            Command::CompareBlink,
            Command::RotateCW,
            Command::WriteRotateCW,
            Command::WriteFlipHorizontal,
            Command::Crop,
            Command::Shrink,
            Command::ShrinkPrompt,
            Command::OptimizeMarked,
            Command::StripMarked,
            Command::OrientMarked,
            Command::RecompressMarked,
            Command::Convert,
            Command::Quit,
        ] {
            assert!(!c.repeats(), "{} must not auto-repeat", c.name());
        }
        for c in [
            Command::Next,
            Command::Prev,
            Command::GridDown,
            Command::GridPageUp,
            Command::ZoomIn,
            Command::PanLeft,
            Command::FrameNext,
        ] {
            assert!(c.repeats(), "{} should auto-repeat", c.name());
        }
    }

    #[test]
    fn help_lists_the_live_keymap_grouped() {
        let mut km = Keymap::defaults();
        for mode in [Mode::Viewer, Mode::Grid, Mode::Tree] {
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::Char('?'))),
                Some(Command::Help)
            );
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::F(1))),
                Some(Command::Help)
            );
            // every bound command sits in a known section, sections come in display order
            let rows = km.bindings(mode);
            let ranks: Vec<usize> = rows
                .iter()
                .map(|(_, c)| {
                    Command::GROUPS
                        .iter()
                        .position(|g| *g == c.group())
                        .unwrap()
                })
                .collect();
            assert!(
                ranks.windows(2).all(|w| w[0] <= w[1]),
                "{mode:?} ordered by section"
            );
        }
        let w = km.apply_table(
            Mode::Viewer,
            &[
                ("x".to_string(), "help".to_string()),
                ("q".to_string(), "none".to_string()),
            ],
        );
        assert!(w.is_empty(), "{w:?}");
        let rows = km.bindings(Mode::Viewer);
        assert!(
            rows.contains(&("x".to_string(), Command::Help)),
            "config binding listed"
        );
        assert!(!rows.iter().any(|(k, _)| k == "q"), "unbound key gone");
        let help: Vec<&str> = rows
            .iter()
            .filter(|(_, c)| *c == Command::Help)
            .map(|(k, _)| k.as_str())
            .collect();
        assert_eq!(help, ["?", "x", "f1", "shift+/"], "shortest chords first");
    }

    #[test]
    fn compare_keys_sit_over_the_viewer_keys() {
        let km = Keymap::defaults();
        let look = |m, c| km.lookup(m, &KeyChord::plain(Key::Char(c)));
        assert_eq!(look(Mode::Viewer, 'd'), Some(Command::CompareToggle));
        assert_eq!(look(Mode::Compare, 'x'), Some(Command::CompareSwap));
        assert_eq!(look(Mode::Viewer, 'x'), None);
        // the viewer's keys still work inside compare, Esc closes compare instead of quitting
        assert_eq!(look(Mode::Compare, 'l'), Some(Command::Next));
        assert_eq!(
            km.lookup(Mode::Compare, &KeyChord::plain(Key::Esc)),
            Some(Command::CompareToggle)
        );
        let rows = km.bindings(Mode::Compare);
        assert!(rows.contains(&("esc".to_string(), Command::CompareToggle)));
        assert!(!rows
            .iter()
            .any(|r| r == &("esc".to_string(), Command::Quit)));
    }

    #[test]
    fn collage_keys_sit_over_the_viewer_keys() {
        let km = Keymap::defaults();
        let look = |m, k| km.lookup(m, &KeyChord::plain(k));
        assert_eq!(
            look(Mode::Viewer, Key::Char('w')),
            Some(Command::CollageToggle)
        );
        assert_eq!(
            look(Mode::Viewer, Key::Char('[')),
            Some(Command::SlideshowSlower)
        );
        assert_eq!(
            look(Mode::Viewer, Key::Char(']')),
            Some(Command::SlideshowFaster)
        );
        assert_eq!(
            look(Mode::Collage, Key::Char('l')),
            Some(Command::CollageRight)
        );
        assert_eq!(
            look(Mode::Collage, Key::Char('j')),
            Some(Command::CollageDown)
        );
        assert_eq!(
            look(Mode::Collage, Key::Space),
            Some(Command::CollagePageNext)
        );
        assert_eq!(look(Mode::Collage, Key::Plus), Some(Command::CollageMore));
        assert_eq!(look(Mode::Collage, Key::Enter), Some(Command::CollageOpen));
        assert_eq!(look(Mode::Collage, Key::Esc), Some(Command::CollageToggle));
        // the viewer's keys still work inside the collage
        assert_eq!(
            look(Mode::Collage, Key::Char('s')),
            Some(Command::ToggleSlideshow)
        );
        assert_eq!(look(Mode::Collage, Key::Char('q')), Some(Command::Quit));
        let rows = km.bindings(Mode::Collage);
        assert!(rows.contains(&("esc".to_string(), Command::CollageToggle)));
        assert!(!rows.iter().any(|r| r == &("l".to_string(), Command::Next)));
        assert!(Command::CollageRight.repeats() && !Command::CollageToggle.repeats());
    }

    #[test]
    fn a_full_size_collage_video_keeps_the_collage_way_back_and_out_only() {
        let km = Keymap::defaults();
        let take = |k| km.collage_video_takes(&KeyChord::plain(k));
        // over [keys.video]'s Enter (the grid) and Esc (quit)
        assert_eq!(take(Key::Enter), Some(Command::CollageOpen));
        assert_eq!(take(Key::Esc), Some(Command::CollageToggle));
        assert_eq!(take(Key::Char('w')), Some(Command::CollageToggle));
        // the collage's other keys are the video's (Right seeks, space pauses, v cycles subtitles)
        assert_eq!(take(Key::Right), None);
        assert_eq!(take(Key::Space), None);
        assert_eq!(take(Key::Char('v')), None);
        assert_eq!(take(Key::Char('q')), None);
    }

    #[test]
    fn w_on_a_video_is_the_collage_and_never_mpv_s() {
        // D-264: the owner gave up mpv's w (panscan -0.1) for it; W stays mpv's
        let km = Keymap::defaults();
        let w = KeyChord::plain(Key::Char('w'));
        assert_eq!(km.lookup(Mode::Video, &w), Some(Command::CollageToggle));
        assert!(km.video_takes(&w, false));
        // the `?` help: among blik's video keys, never among mpv's
        assert!(km
            .bindings(Mode::Video)
            .contains(&("w".to_string(), Command::CollageToggle)));
        assert!(!km
            .mpv_video_keys(false)
            .iter()
            .any(|(keys, _)| keys.contains(&"w")));
        let mut mpv = Keymap::defaults();
        assert_eq!(mpv.apply_profile(KeyProfile::Mpv), Vec::<String>::new());
        assert_eq!(mpv.lookup(Mode::Video, &w), Some(Command::CollageToggle));
    }

    /// Every command the config can name (the parser's own arms, read from this file, and the slot names),
    /// so a test sees each one without a hand-kept list.
    pub(crate) fn every_command() -> Vec<Command> {
        let src = include_str!("input.rs");
        let (_, parser) = src
            .split_once("impl FromStr for Command")
            .expect("the parser");
        let (parser, _) = parser.split_once("\n}\n").expect("its end");
        let mut names: Vec<&str> = parser
            .split('"')
            .collect::<Vec<_>>()
            .windows(2)
            .filter(|w| w[1].trim_start().starts_with("=> Command::"))
            .map(|w| w[0])
            .collect();
        for set in [&MOVE_NAMES, &COPY_NAMES, &SET_NAMES, &OPEN_WITH_NAMES] {
            names.extend(set.iter().copied());
        }
        names
            .iter()
            .map(|n| n.parse().unwrap_or_else(|e| panic!("{n}: {e}")))
            .collect()
    }

    #[test]
    fn all_holds_every_command_once_and_each_parses_back() {
        let all = Command::all();
        let parsed = every_command();
        for c in &parsed {
            assert!(all.contains(c), "{} missing from Command::all", c.name());
        }
        let mut names: Vec<&str> = all.iter().map(|c| c.name()).collect();
        for c in &all {
            assert_eq!(c.name().parse::<Command>(), Ok(*c), "{}", c.name());
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all.len(), "a command twice");
        // the parser's quoted names and numbered sets, the chrome modes, the layouts by name
        assert_eq!(all.len(), parsed.len() + 4 + 4 + 3);
    }

    #[test]
    fn the_palette_opens_on_colon_everywhere_and_ctrl_p_but_on_a_video_and_the_tiles() {
        let km = Keymap::defaults();
        let ch = |s: &str| s.parse::<KeyChord>().unwrap();
        for mode in [
            Mode::Viewer,
            Mode::Grid,
            Mode::Tree,
            Mode::Compare,
            Mode::Collage,
            Mode::Video,
            Mode::Tiles,
        ] {
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::Char(':'))),
                Some(Command::Palette),
                "{mode:?}"
            );
        }
        for mode in [
            Mode::Viewer,
            Mode::Grid,
            Mode::Tree,
            Mode::Compare,
            Mode::Collage,
        ] {
            assert_eq!(
                km.lookup(mode, &ch("ctrl+p")),
                Some(Command::Palette),
                "{mode:?}"
            );
        }
        // D-330: mpv's menu (ctrl+p) on a video and on a tile
        assert_eq!(km.lookup(Mode::Video, &ch("ctrl+p")), None);
        assert_eq!(km.lookup(Mode::Tiles, &ch("ctrl+p")), None);
        let mut mpv = Keymap::defaults();
        assert_eq!(mpv.apply_profile(KeyProfile::Mpv), Vec::<String>::new());
        assert_eq!(
            mpv.lookup(Mode::Viewer, &KeyChord::plain(Key::Char(':'))),
            Some(Command::Palette)
        );
    }

    #[test]
    fn every_command_has_its_own_phrase_in_its_group() {
        let all = every_command();
        assert!(
            all.len() >= 139,
            "{} commands read from the parser",
            all.len()
        );
        let mut seen: std::collections::HashMap<(&str, String), Command> =
            std::collections::HashMap::new();
        for c in all {
            let p = c.phrase();
            assert!(!p.trim().is_empty(), "{} has no phrase", c.name());
            assert!(
                p.is_ascii() && p.len() <= 48,
                "{}: {p:?} (ASCII, at most 48 bytes)",
                c.name()
            );
            if let Some(other) = seen.insert((c.group(), p.clone()), c) {
                assert_eq!(
                    other,
                    c,
                    "{} and {} share {p:?} in {}",
                    other.name(),
                    c.name(),
                    c.group()
                );
            }
        }
    }

    #[test]
    fn command_name_roundtrips() {
        for c in [
            Command::CollageToggle,
            Command::CollageLayout,
            Command::CollageMore,
            Command::CollageFewer,
            Command::CollageLeft,
            Command::CollageRight,
            Command::CollageUp,
            Command::CollageDown,
            Command::CollagePageNext,
            Command::CollagePagePrev,
            Command::CollageSlideshowMode,
            Command::CollageOpen,
            Command::SlideshowSlower,
            Command::SlideshowFaster,
            Command::SlideshowShuffle,
            Command::LutNext,
            Command::PeakingToggle,
            Command::SortNext,
            Command::GroupNext,
            Command::GroupPrev,
            Command::MarkBelow,
            Command::MarkDupesKeepSharpest,
            Command::FilterBar,
            Command::FilterStars,
            Command::MarkRange,
            Command::MarkInvert,
            Command::BurstSwapMarks,
            Command::RenameMarked,
            Command::DateFoldersMarked,
            Command::CompareToggle,
            Command::CompareSwap,
            Command::ComparePromote,
            Command::CompareBlink,
            Command::CompareFlip,
            Command::CompareLink,
            Command::CompareLinkMode,
            Command::ComparePin,
            Command::CompareUnpin,
            Command::CompareNextPane,
            Command::Next,
            Command::Quit,
            Command::PanLeft,
            Command::ZoomIn,
            Command::RotateCW,
            Command::RotateCCW,
            Command::WriteRotateCW,
            Command::WriteRotateCCW,
            Command::WriteFlipHorizontal,
            Command::WriteFlipVertical,
            Command::Crop,
            Command::Shrink,
            Command::ShrinkPrompt,
            Command::Convert,
            Command::Help,
            Command::ToggleFilter,
            Command::ToggleFullscreen,
            Command::FullscreenOff,
            Command::CopyImage,
            Command::CopyPath,
            Command::Reload,
            Command::ScaleFill,
            Command::ScaleActual,
            Command::ScaleWidth,
            Command::ScaleCycleNext,
            Command::ScaleCyclePrev,
            Command::FramePrev,
            Command::FrameNext,
            Command::ToggleSlideshow,
            Command::ToggleGrid,
            Command::GridUp,
            Command::GridDown,
            Command::GridPageUp,
            Command::GridPageDown,
            Command::GridLarger,
            Command::GridSmaller,
            Command::GridNames,
            Command::BurstFold,
            Command::Trash,
            Command::DeletePermanent,
            Command::Undo,
            Command::Redo,
            Command::MarkToggle,
            Command::MarkClear,
            Command::ToggleCullArm,
            Command::MoveToTarget(1),
            Command::MoveToTarget(9),
            Command::CopyToTarget(3),
            Command::ToggleTree,
            Command::TreeHop,
            Command::TreeUp,
            Command::TreeDown,
            Command::TreePageUp,
            Command::TreePageDown,
            Command::TreeHome,
            Command::TreeEnd,
            Command::TreeExpand,
            Command::TreeCollapse,
            Command::TreeToggleExpand,
            Command::TreeOpen,
            Command::TreeOpenRecursive,
            Command::SetTarget(1),
            Command::SetTarget(9),
            Command::TreeNewFolder,
            Command::TreeToggleHidden,
            Command::TreeToggleCounts,
            Command::Recent,
            Command::LeaveBook,
            Command::SpreadToggle,
            Command::SpreadShift,
            Command::ReadingOrder,
        ] {
            assert_eq!(c.name().parse::<Command>().unwrap(), c);
        }
        assert!("bogus".parse::<Command>().is_err());
        // target slots are 1..=9 only
        assert!("move_to_0".parse::<Command>().is_err());
        assert!("copy_to_10".parse::<Command>().is_err());
        assert!("set_target_0".parse::<Command>().is_err());
    }

    #[test]
    fn write_back_default_binds_in_viewer_and_grid() {
        let km = Keymap::defaults();
        let alt = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    alt: true,
                    ..Mods::NONE
                },
            )
        };
        let alt_shift = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    alt: true,
                    shift: true,
                    ..Mods::NONE
                },
            )
        };
        for mode in [Mode::Viewer, Mode::Grid] {
            assert_eq!(
                km.lookup(mode, &alt(Key::Char('r'))),
                Some(Command::WriteRotateCW)
            );
            assert_eq!(
                km.lookup(mode, &alt_shift(Key::Char('r'))),
                Some(Command::WriteRotateCCW)
            );
            assert_eq!(
                km.lookup(mode, &alt(Key::Char('h'))),
                Some(Command::WriteFlipHorizontal)
            );
            assert_eq!(
                km.lookup(mode, &alt(Key::Char('v'))),
                Some(Command::WriteFlipVertical)
            );
        }
        // Exports work from both views (the marked-or-current set).
        for mode in [Mode::Viewer, Mode::Grid] {
            assert_eq!(km.lookup(mode, &alt(Key::Char('s'))), Some(Command::Shrink));
            assert_eq!(
                km.lookup(mode, &alt_shift(Key::Char('s'))),
                Some(Command::ShrinkPrompt)
            );
            assert_eq!(
                km.lookup(mode, &alt(Key::Char('x'))),
                Some(Command::Convert)
            );
        }
        // Crop is viewer-only (the grid has no full-size view to frame on).
        assert_eq!(
            km.lookup(Mode::Viewer, &alt(Key::Char('c'))),
            Some(Command::Crop)
        );
        assert_eq!(km.lookup(Mode::Grid, &alt(Key::Char('c'))), None);
        // The unmodified letters keep their navigation/view meanings.
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('h'))),
            Some(Command::Prev)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('r'))),
            Some(Command::RotateCW)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('c'))),
            Some(Command::ToggleCullArm)
        );
    }

    #[test]
    fn tree_table_digits_set_targets_and_never_cull() {
        let km = Keymap::defaults();
        for n in 1..=9u8 {
            let chord = KeyChord::plain(Key::Char(char::from_digit(n as u32, 10).unwrap()));
            assert_eq!(km.lookup(Mode::Tree, &chord), Some(Command::SetTarget(n)));
            assert_eq!(
                km.lookup(Mode::Viewer, &chord),
                Some(Command::MoveToTarget(n))
            );
        }
        for mode in [Mode::Viewer, Mode::Grid, Mode::Tree] {
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::Char('t'))),
                Some(Command::ToggleTree),
                "{} table toggles the panel",
                mode.name()
            );
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::Tab)),
                Some(Command::TreeHop)
            );
        }
        assert_eq!(
            km.lookup(Mode::Tree, &KeyChord::plain(Key::Enter)),
            Some(Command::TreeOpen)
        );
        assert_eq!(
            km.lookup(Mode::Tree, &KeyChord::plain(Key::Delete)),
            None,
            "no cull keys in the tree table"
        );
        assert!(Command::TreeDown.repeats() && !Command::SetTarget(1).repeats());
    }

    #[test]
    fn chord_parse() {
        assert_eq!(
            "l".parse::<KeyChord>().unwrap(),
            KeyChord::plain(Key::Char('l'))
        );
        assert_eq!(
            "ctrl+p".parse::<KeyChord>().unwrap(),
            KeyChord::new(
                Key::Char('p'),
                Mods {
                    ctrl: true,
                    ..Mods::NONE
                }
            )
        );
        assert_eq!(
            "shift+right".parse::<KeyChord>().unwrap(),
            KeyChord::new(
                Key::Right,
                Mods {
                    shift: true,
                    ..Mods::NONE
                }
            )
        );
        assert_eq!(
            "plus".parse::<KeyChord>().unwrap(),
            KeyChord::plain(Key::Plus)
        );
        assert_eq!(
            "f5".parse::<KeyChord>().unwrap(),
            KeyChord::plain(Key::F(5))
        );
        assert!("ctrl+".parse::<KeyChord>().is_err());
        assert!("weird+l".parse::<KeyChord>().is_err());
    }

    #[test]
    fn a_plus_typed_with_shift_is_plus_until_it_has_a_binding_of_its_own() {
        // a US keyboard types + as shift and =; the keypad and other layouts send it alone
        let chord = |s: &str| s.parse::<KeyChord>().unwrap();
        let mut km = Keymap::defaults();
        for (mode, does) in [
            (Mode::Viewer, Command::ZoomIn),
            (Mode::Compare, Command::ZoomIn),
            (Mode::Grid, Command::GridLarger),
            (Mode::Collage, Command::CollageMore),
        ] {
            assert_eq!(km.lookup(mode, &chord("plus")), Some(does), "{mode:?}");
            assert_eq!(
                km.lookup(mode, &chord("shift+plus")),
                Some(does),
                "{mode:?}"
            );
        }
        assert_eq!(km.lookup(Mode::Viewer, &chord("ctrl+shift+plus")), None);
        // a shifted key that is no typed + keeps its own meaning
        assert_eq!(km.lookup(Mode::Viewer, &chord("shift+minus")), None);
        km.table_mut(Mode::Viewer)
            .insert(chord("shift+plus"), Command::Fit);
        assert_eq!(
            km.lookup(Mode::Viewer, &chord("shift+plus")),
            Some(Command::Fit)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &chord("plus")),
            Some(Command::ZoomIn)
        );
    }

    #[test]
    fn chord_config_name_roundtrips() {
        let m = |ctrl: bool, alt: bool, shift: bool| Mods {
            ctrl,
            alt,
            shift,
            super_: false,
        };
        for chord in [
            KeyChord::plain(Key::Char('l')),
            KeyChord::plain(Key::Char('/')),
            KeyChord::new(Key::Char('r'), m(false, true, true)),
            KeyChord::new(Key::Char('k'), m(false, true, false)),
            KeyChord::new(Key::Char('p'), m(true, false, false)),
            KeyChord::new(Key::Right, m(false, false, true)),
            KeyChord::plain(Key::Plus),
            KeyChord::plain(Key::Space),
            KeyChord::plain(Key::PageDown),
            KeyChord::plain(Key::F(5)),
            KeyChord::new(Key::Enter, m(false, false, true)),
        ] {
            let spelled = chord.config_name();
            assert_eq!(
                spelled.parse::<KeyChord>().unwrap(),
                chord,
                "'{spelled}' must parse back to the chord it names"
            );
        }
        // The two chars that cannot be spelled literally fold onto their named keys.
        assert_eq!(
            KeyChord::plain(Key::Char('+'))
                .config_name()
                .parse::<KeyChord>()
                .unwrap(),
            KeyChord::plain(Key::Plus)
        );
        assert_eq!(
            KeyChord::plain(Key::Char(' '))
                .config_name()
                .parse::<KeyChord>()
                .unwrap(),
            KeyChord::plain(Key::Space)
        );
        assert_eq!(
            KeyChord::new(Key::Char('k'), m(false, true, false)).config_name(),
            "alt+k"
        );
    }

    #[test]
    fn default_lookup() {
        let km = Keymap::defaults();
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Right)),
            Some(Command::Next)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('h'))),
            Some(Command::Prev)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('r'))),
            Some(Command::RotateCW)
        );
        assert_eq!(
            km.lookup(
                Mode::Viewer,
                &KeyChord::new(
                    Key::Char('r'),
                    Mods {
                        shift: true,
                        ..Mods::NONE
                    }
                )
            ),
            Some(Command::RotateCCW)
        );
        // digit row is now cull target slots (bare = move, shift = copy); 0 cycles scale mode.
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('2'))),
            Some(Command::MoveToTarget(2))
        );
        assert_eq!(
            km.lookup(
                Mode::Viewer,
                &KeyChord::new(
                    Key::Char('3'),
                    Mods {
                        shift: true,
                        ..Mods::NONE
                    }
                )
            ),
            Some(Command::CopyToTarget(3))
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('0'))),
            Some(Command::ScaleCycleNext)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Delete)),
            Some(Command::Trash)
        );
    }

    #[test]
    fn grid_mode_and_enter_toggle() {
        let km = Keymap::defaults();
        // Enter toggles the grid from either mode.
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Enter)),
            Some(Command::ToggleGrid)
        );
        assert_eq!(
            km.lookup(Mode::Grid, &KeyChord::plain(Key::Enter)),
            Some(Command::ToggleGrid)
        );
        // grid cell nav reuses next/prev.
        assert_eq!(
            km.lookup(Mode::Grid, &KeyChord::plain(Key::Right)),
            Some(Command::Next)
        );
        assert_eq!(
            km.lookup(Mode::Grid, &KeyChord::plain(Key::Char('h'))),
            Some(Command::Prev)
        );
        // grid has no viewer-only binds (e.g. fit).
        assert_eq!(
            km.lookup(Mode::Grid, &KeyChord::plain(Key::Char('f'))),
            None
        );
    }

    #[test]
    fn grid_nav_and_cull_binds() {
        let km = Keymap::defaults();
        let g = |chord: KeyChord| km.lookup(Mode::Grid, &chord);
        // row + page nav (grid-specific; the viewer binds j/k to next/prev instead)
        assert_eq!(g(KeyChord::plain(Key::Down)), Some(Command::GridDown));
        assert_eq!(g(KeyChord::plain(Key::Char('j'))), Some(Command::GridDown));
        assert_eq!(g(KeyChord::plain(Key::Up)), Some(Command::GridUp));
        assert_eq!(g(KeyChord::plain(Key::Char('k'))), Some(Command::GridUp));
        assert_eq!(
            g(KeyChord::plain(Key::PageDown)),
            Some(Command::GridPageDown)
        );
        assert_eq!(g(KeyChord::plain(Key::PageUp)), Some(Command::GridPageUp));
        // the cells' size (T-307): the viewer's zoom keys
        for (k, c) in [
            (Key::Plus, Command::GridLarger),
            (Key::Equals, Command::GridLarger),
            (Key::Minus, Command::GridSmaller),
        ] {
            assert_eq!(g(KeyChord::plain(k)), Some(c));
        }
        // cull from the grid: same commands as the viewer
        assert_eq!(g(KeyChord::plain(Key::Delete)), Some(Command::Trash));
        assert_eq!(g(KeyChord::plain(Key::Char('u'))), Some(Command::Undo));
        assert_eq!(
            g(KeyChord::plain(Key::Char('m'))),
            Some(Command::MarkToggle)
        );
        assert_eq!(
            g(KeyChord::plain(Key::Char('1'))),
            Some(Command::MoveToTarget(1))
        );
        assert_eq!(
            g(KeyChord::new(
                Key::Char('2'),
                Mods {
                    shift: true,
                    ..Mods::NONE
                }
            )),
            Some(Command::CopyToTarget(2))
        );
    }

    #[test]
    fn apply_table_overrides_and_warns_and_unbinds() {
        let mut km = Keymap::defaults();
        let w = km.apply_table(
            Mode::Viewer,
            &[
                ("space".into(), "prev".into()),
                ("q".into(), "none".into()),
                ("x".into(), "bogus_cmd".into()),
            ],
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Space)),
            Some(Command::Prev)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('q'))),
            None
        );
        assert_eq!(w.len(), 1);
    }

    /// The `mpv` profile (T-080, D-154): mpv's keys where their action shows on a picture, blik's
    /// own everywhere else, laid over a keymap that already holds the config's full tables.
    #[test]
    fn the_range_and_invert_marks_in_both_modes_and_both_key_sets() {
        // T-329 (D-341 R1): alt+shift+m and ctrl+shift+m in the viewer and the grid, kept by mpv's
        let ch = |s: &str| s.parse::<KeyChord>().unwrap();
        let mut km = Keymap::defaults();
        for round in 0..2 {
            for mode in [Mode::Viewer, Mode::Grid] {
                assert_eq!(
                    km.lookup(mode, &ch("alt+shift+m")),
                    Some(Command::MarkRange),
                    "{mode:?} round {round}"
                );
                assert_eq!(
                    km.lookup(mode, &ch("ctrl+shift+m")),
                    Some(Command::MarkInvert),
                    "{mode:?} round {round}"
                );
            }
            assert_eq!(km.apply_profile(KeyProfile::Mpv), Vec::<String>::new());
        }
        assert_eq!("mark_range".parse::<Command>(), Ok(Command::MarkRange));
        assert_eq!(Command::MarkInvert.name(), "mark_invert");
    }

    #[test]
    fn group_keys_on_pictures_and_in_the_grid_never_on_a_video() {
        let ch = |s: &str| s.parse::<KeyChord>().unwrap();
        for profile in [None, Some(KeyProfile::Mpv)] {
            let mut km = Keymap::defaults();
            if let Some(p) = profile {
                assert_eq!(km.apply_profile(p), Vec::<String>::new());
            }
            for mode in [Mode::Viewer, Mode::Grid] {
                assert_eq!(km.lookup(mode, &ch("ctrl+right")), Some(Command::GroupNext));
                assert_eq!(km.lookup(mode, &ch("ctrl+left")), Some(Command::GroupPrev));
            }
            // on a video they stay mpv's subtitle seek (D-341 R5)
            assert!(!km.video_takes(&ch("ctrl+right"), false));
            assert!(!km.video_takes(&ch("ctrl+left"), false));
        }
    }

    #[test]
    fn mpv_profile_binds_mpv_keys_and_keeps_the_rest() {
        let ch = |s: &str| s.parse::<KeyChord>().unwrap();
        let mut km = Keymap::defaults();
        assert_eq!(km.apply_profile(KeyProfile::Mpv), Vec::<String>::new());
        let v = |s: &str| km.lookup(Mode::Viewer, &ch(s));
        assert_eq!(v(">"), Some(Command::Next));
        assert_eq!(v("enter"), Some(Command::Next));
        assert_eq!(v("<"), Some(Command::Prev));
        assert_eq!(v("shift+home"), Some(Command::First));
        assert_eq!(v("shift+end"), Some(Command::Last));
        assert_eq!(v("f"), Some(Command::ToggleFullscreen));
        assert_eq!(v("esc"), Some(Command::FullscreenOff));
        assert_eq!(v("space"), Some(Command::TogglePlay));
        assert_eq!(v("p"), Some(Command::TogglePlay));
        assert_eq!(v("q"), Some(Command::Quit));
        assert_eq!(v("shift+q"), Some(Command::Quit));
        assert_eq!(v("ctrl+w"), Some(Command::Quit));
        // D-274: i is blik's info in both key sets; shift+i is mpv's stats page, on a video only
        assert_eq!(v("i"), Some(Command::ToggleInfo));
        assert_eq!(v("shift+i"), None);
        assert_eq!(v("alt+left"), Some(Command::PanRight));
        assert_eq!(v("alt+right"), Some(Command::PanLeft));
        assert_eq!(v("alt+up"), Some(Command::PanDown));
        assert_eq!(v("alt+down"), Some(Command::PanUp));
        assert_eq!(v("alt+shift+plus"), Some(Command::ZoomIn));
        assert_eq!(v("alt+minus"), Some(Command::ZoomOut));
        assert_eq!(v("alt+backspace"), Some(Command::Fit));
        assert_eq!(v("f8"), Some(Command::ToggleGrid));
        assert_eq!(v("shift+enter"), Some(Command::ToggleGrid));
        assert_eq!(v("delete"), None);
        // Keys mpv spends on video, audio or subtitles keep blik's action ("where it shows", H-67).
        assert_eq!(v("right"), Some(Command::Next));
        assert_eq!(v("left"), Some(Command::Prev));
        assert_eq!(v("backspace"), Some(Command::Prev));
        assert_eq!(v("home"), Some(Command::ScrollTop));
        assert_eq!(v("r"), Some(Command::RotateCW));
        assert_eq!(v("d"), Some(Command::CompareToggle));
        assert_eq!(v("w"), Some(Command::CollageToggle));
        assert_eq!(v("s"), Some(Command::ToggleSlideshow));
        assert_eq!(v("0"), Some(Command::ScaleCycleNext));
        assert_eq!(v("m"), Some(Command::MarkToggle));
        assert_eq!(v("o"), Some(Command::OpenWithMenu));
        // T-164 (D-253): untouched by the mpv profile
        assert_eq!(v("shift+o"), Some(Command::SortNext));
        // T-328 (D-341 R5): free on pictures in both key sets
        assert_eq!(v("ctrl+right"), Some(Command::GroupNext));
        assert_eq!(v("ctrl+left"), Some(Command::GroupPrev));
        assert_eq!(v("alt+m"), Some(Command::MarkBelow));
        assert_eq!(v("alt+d"), Some(Command::MarkDupesKeepSharpest));
        assert_eq!(v("u"), Some(Command::Undo));
        assert_eq!(v("ctrl+c"), Some(Command::CopyImage));
        let g = |s: &str| km.lookup(Mode::Grid, &ch(s));
        assert_eq!(g("esc"), Some(Command::FullscreenOff));
        assert_eq!(g("f8"), Some(Command::ToggleGrid));
        assert_eq!(g("shift+enter"), Some(Command::ToggleGrid));
        assert_eq!(g("enter"), Some(Command::ToggleGrid));
        assert_eq!(g("delete"), None);
        let c = |s: &str| km.lookup(Mode::Compare, &ch(s));
        assert_eq!(c("ctrl+d"), Some(Command::CompareLink));
        assert_eq!(c("esc"), Some(Command::CompareToggle));
        assert_eq!(c("delete"), None);
        // On a video (T-195, D-247): Esc leaves fullscreen, Enter the next file, Delete goes to mpv.
        let vid = |s: &str| km.lookup(Mode::Video, &ch(s));
        assert_eq!(vid("esc"), Some(Command::FullscreenOff));
        assert_eq!(vid("enter"), Some(Command::Next));
        assert_eq!(vid("delete"), None);
        assert!(!km.video_takes(&ch("delete"), false));
        assert_eq!(vid("q"), Some(Command::Quit));
        assert_eq!(vid("ctrl+m"), Some(Command::MarkToggle));
        // T-207 (D-259): the grid on a video too, and blik keeps both keys from mpv
        assert_eq!(vid("f8"), Some(Command::ToggleGrid));
        assert_eq!(vid("shift+enter"), Some(Command::ToggleGrid));
        assert!(km.video_takes(&ch("f8"), false));
        let t = |s: &str| km.lookup(Mode::Tiles, &ch(s));
        assert_eq!(t("esc"), Some(Command::FullscreenOff));
        assert_eq!(t("q"), Some(Command::TileClose));
        // Without the profile, the defaults are untouched.
        let d = Keymap::defaults();
        assert_eq!(
            d.lookup(Mode::Viewer, &ch("enter")),
            Some(Command::ToggleGrid)
        );
        assert_eq!(d.lookup(Mode::Viewer, &ch("esc")), Some(Command::Quit));
        assert_eq!(d.lookup(Mode::Viewer, &ch("delete")), Some(Command::Trash));
        assert_eq!(d.lookup(Mode::Video, &ch("esc")), Some(Command::Quit));
        assert_eq!(
            d.lookup(Mode::Video, &ch("enter")),
            Some(Command::ToggleGrid)
        );
        assert_eq!(d.lookup(Mode::Video, &ch("delete")), Some(Command::Trash));
        // T-207 (D-259): Esc never quits the tiles window, Shift+Enter is the grid with blik's keys too
        assert_eq!(
            d.lookup(Mode::Tiles, &ch("esc")),
            Some(Command::FullscreenOff)
        );
        for mode in [Mode::Viewer, Mode::Grid, Mode::Video] {
            assert_eq!(
                d.lookup(mode, &ch("shift+enter")),
                Some(Command::ToggleGrid),
                "{mode:?}"
            );
        }
    }

    /// A config written before 0.6.74 says `escape = "quit"` in `[keys.tiles]`; the mpv profile, laid
    /// over it, still keeps Esc off quit (T-207, D-259: a media library organizer's helpers read the owner's config).
    #[test]
    fn the_mpv_profile_keeps_esc_off_quit_over_an_old_tiles_table() {
        let ch = |s: &str| s.parse::<KeyChord>().unwrap();
        let mut km = Keymap::defaults();
        let old = vec![("escape".to_string(), "quit".to_string())];
        assert_eq!(km.apply_table(Mode::Tiles, &old), Vec::<String>::new());
        assert_eq!(km.lookup(Mode::Tiles, &ch("esc")), Some(Command::Quit));
        assert_eq!(km.apply_profile(KeyProfile::Mpv), Vec::<String>::new());
        assert_eq!(
            km.lookup(Mode::Tiles, &ch("esc")),
            Some(Command::FullscreenOff)
        );
    }

    #[test]
    fn mouse_clicks_by_key_profile() {
        use MouseButton::*;
        let mpv = Some(KeyProfile::Mpv);
        // normal mode: left next, right prev (click_navigates), middle fit; mpv's own on a video
        assert_eq!(picture_click(None, true, Left), Some(Command::Next));
        assert_eq!(picture_click(None, true, Right), Some(Command::Prev));
        assert_eq!(picture_click(None, true, Middle), Some(Command::Fit));
        assert_eq!(picture_click(None, false, Left), None);
        assert_eq!(picture_click(None, false, Right), None);
        assert_eq!(picture_click(None, false, Middle), Some(Command::Fit));
        assert_eq!(picture_click(None, true, Back), None);
        assert!(!video_click_pauses(None, Right));
        // a media library organizer mode (D-337): right always pauses, middle is the previous picture
        assert_eq!(picture_click(mpv, true, Left), Some(Command::Next));
        assert_eq!(picture_click(mpv, true, Right), Some(Command::TogglePlay));
        assert_eq!(picture_click(mpv, false, Right), Some(Command::TogglePlay));
        assert_eq!(picture_click(mpv, true, Middle), Some(Command::Prev));
        assert_eq!(picture_click(mpv, false, Middle), Some(Command::Fit));
        assert!(video_click_pauses(mpv, Right));
        for b in [Left, Middle, Back, Forward] {
            assert!(!video_click_pauses(mpv, b), "{b:?}");
        }
        // the profile is remembered by the keymap that carries it
        let mut km = Keymap::defaults();
        assert_eq!(km.profile(), None);
        assert!(km.apply_profile(KeyProfile::Mpv).is_empty());
        assert_eq!(km.profile(), mpv);
    }

    #[test]
    fn key_profile_names() {
        assert_eq!("mpv".parse::<KeyProfile>(), Ok(KeyProfile::Mpv));
        assert_eq!(KeyProfile::Mpv.name(), "mpv");
        let e = "vim".parse::<KeyProfile>().unwrap_err();
        assert!(
            e.contains("unknown key profile 'vim'") && e.contains("mpv"),
            "{e}"
        );
        assert_eq!(
            "fullscreen_off".parse::<Command>(),
            Ok(Command::FullscreenOff)
        );
    }
}
