//! Every action a key, a menu or the palette can name: [`Command`], its config name, its group in the help and its
//! phrase in the palette. A new action starts here.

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
            CompareBlink => "hold: the other picture in the same place",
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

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

    /// Every command the config can name (the parser's own arms, read from this file, and the slot names),
    /// so a test sees each one without a hand-kept list.
    pub(crate) fn every_command() -> Vec<Command> {
        let src = include_str!("command.rs");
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
}
