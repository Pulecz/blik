//! Every action a key, a menu or the palette can name: [`Command`], its config name, its group in the help and its
//! phrase in the palette. A new action starts here.

use std::str::FromStr;

use crate::chrome::Chrome;
use crate::collage::Layout;
use crate::config::{TileSound, TilesBar};
use crate::details::FolderView;
use crate::filter::ListFilter;
use crate::icon::Icon;

/// A direct pick of shift+o's order (T-332, DESIGN 36.3 item 1): the state by name, where shift+o
/// cycles through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrderPick {
    /// The list's own.
    List,
    Name,
    Type,
    Pixels,
    Size,
    /// When it was taken.
    Time,
    Rating,
    Sharpest,
    Colour,
}

impl OrderPick {
    pub const ALL: [OrderPick; 9] = [
        OrderPick::List,
        OrderPick::Name,
        OrderPick::Type,
        OrderPick::Pixels,
        OrderPick::Size,
        OrderPick::Time,
        OrderPick::Rating,
        OrderPick::Sharpest,
        OrderPick::Colour,
    ];

    /// Whether it begins with the largest: what a sort by it is mostly asked for (T-613).
    pub fn largest_first(self) -> bool {
        matches!(
            self,
            OrderPick::Pixels | OrderPick::Size | OrderPick::Rating | OrderPick::Sharpest
        )
    }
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
    /// Contrast and brightness of what is on screen (T-554), until the next picture; the file stays.
    ContrastDown,
    ContrastUp,
    BrightnessDown,
    BrightnessUp,
    ToneReset,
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
    /// The tiles' next layout: grid -> centre -> best -> mosaic (T-170, D-229, D-497).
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
    /// Fewer tiles in the window, larger ones (T-604, D-497): the next of 12, 8, 6, 4, 3, 2.
    TilesFewer,
    /// More tiles in the window again, up to all of them.
    TilesMore,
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
    SetChrome(Chrome),
    /// Show / hide the menu bar in the `toolbar` mode (F10, D-124).
    MenuBar,
    /// T-332 (D-330): the command palette, every command by name (`:` everywhere, ctrl+p but on a
    /// video and in the tiles).
    Palette,
    /// T-627 (DESIGN 63): the settings window, every setting of config.toml in plain words.
    Settings,
    /// T-332 (DESIGN 36.3 item 1): shift+o's order by name.
    OrderTo(OrderPick),
    /// The order there is, from its other end (T-613).
    OrderReverse,
    /// The one picture, from whatever view its folder has (T-612, D-509).
    ViewPicture,
    /// The folder in one of its three views; [`Command::ToggleGrid`] goes between it and the picture.
    ViewTo(FolderView),
    /// T-332: ctrl+f's filter by name.
    FilterTo(ListFilter),
    /// T-332: the collage's layout by name (one of `collage::Layout::ALL`).
    CollageLayoutTo(Layout),
    /// T-332: the tiles' layout by name (one of `collage::Layout::TILES`).
    TilesLayoutTo(Layout),
    /// T-332: a shipped theme for the session.
    Theme(ThemePick),
    /// Which cat is blik's icon, for good (T-589).
    IconTo(Icon),
    /// T-340 (DESIGN 36.3 item 5): `[view] colour_management` on / off for the running session.
    ColourManagementToggle,
    /// T-339 (DESIGN 36.3 item 4): `blik stats`'s report on a plate, for the marked files, else
    /// the list.
    StatsReport,
    /// T-340: `[video] tile_sound` by name for the running session (the tiles and the collage's videos).
    TileSoundTo(TileSound),
    /// `[video] tiles_bar` for this session (T-608, D-505).
    TilesBarTo(TilesBar),
    Quit,
}

/// What a command is called: its name in the config, its section in the help (one of [`Command::GROUPS`]) and its words there.
struct Words {
    name: &'static str,
    group: &'static str,
    phrase: &'static str,
}

/// Makes [`TABLE`] and [`Command::words`] from the rows below. `words` is a `match` with no `_`, so a command without a row
/// stops the build.
macro_rules! commands {
    ($($cmd:ident $(($($of:tt)+))? $name:literal $group:literal $phrase:literal;)+) => {
        /// Every command with its config name, in the palette's order.
        const TABLE: &[(&str, Command)] = &[$(($name, Command::$cmd $(($($of)+))?),)+];

        impl Command {
            fn words(self) -> Words {
                match self {
                    $(Command::$cmd $(($($of)+))? => Words { name: $name, group: $group, phrase: $phrase },)+
                    // never made: a slot past 9, a layout the command does not offer
                    Command::MoveToTarget(_)
                    | Command::CopyToTarget(_)
                    | Command::SetTarget(_)
                    | Command::OpenWith(_)
                    | Command::CollageLayoutTo(_)
                    | Command::TilesLayoutTo(_) => Words { name: "none", group: "General", phrase: "No command" },
                }
            }
        }
    };
}

// the command, its name in the config, its section in the help, its words there
commands! {
    Next                                "next"                     "Navigation"              "Next picture";
    Prev                                "prev"                     "Navigation"              "Previous picture";
    First                               "first"                    "Navigation"              "First picture";
    Last                                "last"                     "Navigation"              "Last picture";
    ScrollPageDown                      "scroll_page_down"         "Navigation"              "Scroll down or next picture";
    ScrollPageUp                        "scroll_page_up"           "Navigation"              "Scroll up or previous picture";
    ScrollTop                           "scroll_top"               "Navigation"              "Scroll to top or first picture";
    ScrollBottom                        "scroll_bottom"            "Navigation"              "Scroll to end or last picture";
    ZoomIn                              "zoom_in"                  "View"                    "Zoom in";
    ZoomOut                             "zoom_out"                 "View"                    "Zoom out";
    Fit                                 "fit"                      "View"                    "Reset zoom";
    ScaleFit                            "scale_fit"                "View"                    "Fit to window";
    ScaleFill                           "scale_fill"               "View"                    "Fill window";
    ScaleActual                         "scale_actual"             "View"                    "Actual size (100 %)";
    ScaleWidth                          "scale_width"              "View"                    "Fit width";
    ScaleHeight                         "scale_height"             "View"                    "Fit height";
    RotateCW                            "rotate_cw"                "View"                    "Rotate right";
    RotateCCW                           "rotate_ccw"               "View"                    "Rotate left";
    ContrastDown                        "contrast_down"            "View"                    "Decrease contrast";
    ContrastUp                          "contrast_up"              "View"                    "Increase contrast";
    BrightnessDown                      "brightness_down"          "View"                    "Decrease brightness";
    BrightnessUp                        "brightness_up"            "View"                    "Increase brightness";
    ToneReset                           "tone_reset"               "View"                    "Reset brightness and contrast";
    WriteRotateCW                       "write_rotate_cw"          "Edit"                    "Rotate right (lossless)";
    WriteRotateCCW                      "write_rotate_ccw"         "Edit"                    "Rotate left (lossless)";
    WriteFlipHorizontal                 "write_flip_horizontal"    "Edit"                    "Flip horizontally (lossless)";
    WriteFlipVertical                   "write_flip_vertical"      "Edit"                    "Flip vertically (lossless)";
    Shrink                              "shrink"                   "Export"                  "Export resized copies";
    ShrinkPrompt                        "shrink_prompt"            "Export"                  "Export resized copies, choose size...";
    OptimizeMarked                      "optimize_marked"          "Export"                  "Export optimized copies (lossless)";
    StripMarked                         "strip_marked"             "Export"                  "Export copies without metadata";
    OrientMarked                        "orient_marked"            "Export"                  "Export copies with EXIF rotation applied";
    RecompressMarked                    "recompress_marked"        "Export"                  "Export JPEG XL copies of JPEGs (lossless)";
    Convert                             "convert"                  "Export"                  "Convert to...";
    VideoTools                          "video_tools"              "Export"                  "Video tools...";
    Crop                                "crop"                     "Edit"                    "Crop...";
    TogglePlay                          "toggle_play"              "View"                    "Play / pause";
    FramePrev                           "frame_prev"               "View"                    "Previous frame";
    FrameNext                           "frame_next"               "View"                    "Next frame";
    ToggleInfo                          "toggle_info"              "View"                    "Show info";
    VideoStats                          "video_stats"              "View"                    "Video statistics";
    LutNext                             "lut_next"                 "View"                    "Next LUT (preview)";
    PeakingToggle                       "peaking_toggle"           "View"                    "Focus peaking";
    Loupe                               "loupe"                    "View"                    "Magnifying lens";
    ToggleSlideshow                     "toggle_slideshow"         "View"                    "Start / stop slideshow";
    CompareToggle                       "compare"                  "Compare"                 "Compare";
    CompareSwap                         "compare_swap"             "Compare"                 "Swap pictures";
    ComparePromote                      "compare_promote"          "Compare"                 "Use as reference";
    CompareBlink                        "compare_blink"            "Compare"                 "Show the other picture while held";
    CompareFlip                         "compare_flip"             "Compare"                 "Side by side / stacked";
    CompareLink                         "compare_link"             "Compare"                 "Synchronize zoom";
    CompareLinkMode                     "compare_link_mode"        "Compare"                 "Synchronize by: same area / same scale";
    ComparePin                          "compare_pin"              "Compare"                 "Pin picture in its own pane";
    CompareUnpin                        "compare_unpin"            "Compare"                 "Close pane";
    CompareNextPane                     "compare_next_pane"        "Compare"                 "Next pane";
    CollageToggle                       "collage"                  "Collage"                 "Collage";
    CollageLayout                       "collage_layout"           "Collage"                 "Next collage layout";
    CollageMore                         "collage_more"             "Collage"                 "More pictures in the collage";
    CollageFewer                        "collage_fewer"            "Collage"                 "Fewer pictures in the collage";
    CollageLeft                         "collage_left"             "Collage"                 "Collage: cursor left";
    CollageRight                        "collage_right"            "Collage"                 "Collage: cursor right";
    CollageUp                           "collage_up"               "Collage"                 "Collage: cursor up";
    CollageDown                         "collage_down"             "Collage"                 "Collage: cursor down";
    CollagePageNext                     "collage_page_next"        "Collage"                 "Next collage page";
    CollagePagePrev                     "collage_page_prev"        "Collage"                 "Previous collage page";
    CollageSlideshowMode                "collage_slideshow_mode"   "Collage"                 "Collage slideshow: by page / by picture";
    CollageOpen                         "collage_open"             "Collage"                 "Open the picture full size, and back";
    TilesToggle                         "tiles"                    "Video tiles"             "Video tiles";
    TileNext                            "tile_next"                "Video tiles"             "Next tile";
    TilePrev                            "tile_prev"                "Video tiles"             "Previous tile";
    TileLeft                            "tile_left"                "Video tiles"             "Go to the tile on the left";
    TileRight                           "tile_right"               "Video tiles"             "Go to the tile on the right";
    TileUp                              "tile_up"                  "Video tiles"             "Go to the tile above";
    TileDown                            "tile_down"                "Video tiles"             "Go to the tile below";
    TileFill                            "tile_fill"                "Video tiles"             "Maximize / restore tile";
    TileClose                           "tile_close"               "Video tiles"             "Close tile";
    TilesLayout                         "tiles_layout"             "Video tiles"             "Next tile layout";
    TileBig                             "tile_big"                 "Video tiles"             "Make this the large tile";
    TileMoveLeft                        "tile_move_left"           "Video tiles"             "Move tile left";
    TileMoveRight                       "tile_move_right"          "Video tiles"             "Move tile right";
    TileMoveUp                          "tile_move_up"             "Video tiles"             "Move tile up";
    TileMoveDown                        "tile_move_down"           "Video tiles"             "Move tile down";
    TileGrow                            "tile_grow"                "Video tiles"             "Enlarge tile";
    TileShrink                          "tile_shrink"              "Video tiles"             "Shrink tile";
    TilesPauseAll                       "tiles_pause_all"          "Video tiles"             "Play / pause all";
    TilesSound                          "tiles_sound"              "Video tiles"             "Tile sound: active / all";
    TilesFewer                          "tiles_fewer"              "Video tiles"             "Fewer tiles";
    TilesMore                           "tiles_more"               "Video tiles"             "More tiles";
    TilesReorder                        "tiles_reorder"            "Video tiles"             "Rearrange tiles";
    TilesCloseAll                       "tiles_close_all"          "Video tiles"             "Close all tiles";
    ClipScreenNext                      "clip_screen_next"         "Video tiles"             "Next clip screen";
    ClipScreenPrev                      "clip_screen_prev"         "Video tiles"             "Previous clip screen";
    ClipPick                            "clip_pick"                "Video tiles"             "Pick this clip";
    ClipPickSame                        "clip_pick_same"           "Video tiles"             "No visible difference";
    SlideshowSlower                     "slideshow_slower"         "View"                    "Slideshow slower";
    SlideshowFaster                     "slideshow_faster"         "View"                    "Slideshow faster";
    SlideshowShuffle                    "slideshow_shuffle"        "View"                    "Slideshow in random order";
    ToggleGrid                          "toggle_grid"              "View"                    "Switch between picture and grid";
    PanLeft                             "pan_left"                 "Navigation"              "Scroll left";
    PanRight                            "pan_right"                "Navigation"              "Scroll right";
    PanUp                               "pan_up"                   "Navigation"              "Scroll up";
    PanDown                             "pan_down"                 "Navigation"              "Scroll down";
    ScaleCycleNext                      "scale_cycle"              "View"                    "Next zoom mode";
    ScaleCyclePrev                      "scale_cycle_rev"          "View"                    "Previous zoom mode";
    GridUp                              "grid_up"                  "Navigation"              "Grid: row up";
    GridDown                            "grid_down"                "Navigation"              "Grid: row down";
    GridPageUp                          "grid_page_up"             "Navigation"              "Grid: page up";
    GridPageDown                        "grid_page_down"           "Navigation"              "Grid: page down";
    GridLarger                          "grid_larger"              "View"                    "Larger thumbnails";
    GridSmaller                         "grid_smaller"             "View"                    "Smaller thumbnails";
    GridNames                           "grid_names"               "View"                    "Show file names";
    BurstFold                           "burst_fold"               "View"                    "Group burst photos";
    Trash                               "trash"                    "Select, move and delete" "Move to trash";
    DeletePermanent                     "delete_permanent"         "Select, move and delete" "Delete permanently";
    Undo                                "undo"                     "Select, move and delete" "Undo";
    Redo                                "redo"                     "Select, move and delete" "Redo";
    MarkToggle                          "mark_toggle"              "Select, move and delete" "Select / unselect";
    MarkClear                           "mark_clear"               "Select, move and delete" "Select none";
    MarkRange                           "mark_range"               "Select, move and delete" "Select range from the last selected";
    MarkInvert                          "mark_invert"              "Select, move and delete" "Invert selection";
    BurstSwapMarks                      "burst_swap_marks"         "Select, move and delete" "Invert selection in this burst";
    SortNext                            "sort_next"                "View"                    "Next sort order";
    GroupNext                           "group_next"               "Navigation"              "Next time group";
    GroupPrev                           "group_prev"               "Navigation"              "Previous time group";
    MarkBelow                           "mark_below"               "Select, move and delete" "Select the less sharp pictures";
    MarkDupesKeepSharpest               "mark_dupes_keep_sharpest" "Select, move and delete" "Select duplicates, keep the sharpest";
    FilterBar                           "filter_bar"               "View"                    "Filter bar";
    FilterStars                         "filter_stars"             "View"                    "Filter by rating";
    RenameMarked                        "rename_marked"            "Select, move and delete" "Rename...";
    DateFoldersMarked                   "datefolders_marked"       "Select, move and delete" "Move into date folders...";
    ToggleCullArm                       "toggle_cull_arm"          "Select, move and delete" "Keys 1 to 9 on / off";
    ToggleTree                          "toggle_tree"              "Folders"                 "Folder tree";
    TreeHop                             "tree_hop"                 "Folders"                 "Switch between tree and pictures";
    TreeUp                              "tree_up"                  "Folders"                 "Folder tree: up";
    TreeDown                            "tree_down"                "Folders"                 "Folder tree: down";
    TreePageUp                          "tree_page_up"             "Folders"                 "Folder tree: page up";
    TreePageDown                        "tree_page_down"           "Folders"                 "Folder tree: page down";
    TreeHome                            "tree_home"                "Folders"                 "Folder tree: top";
    TreeEnd                             "tree_end"                 "Folders"                 "Folder tree: bottom";
    TreeExpand                          "tree_expand"              "Folders"                 "Expand folder";
    TreeCollapse                        "tree_collapse"            "Folders"                 "Collapse folder";
    TreeToggleExpand                    "tree_toggle_expand"       "Folders"                 "Expand / collapse folder";
    TreeOpen                            "tree_open"                "Folders"                 "Open selected folder";
    TreeOpenRecursive                   "tree_open_recursive"      "Folders"                 "Open selected folder with subfolders";
    TreeNewFolder                       "tree_new_folder"          "Folders"                 "New folder...";
    TreeToggleHidden                    "tree_toggle_hidden"       "Folders"                 "Show hidden folders";
    TreeToggleCounts                    "tree_toggle_counts"       "Folders"                 "Show file counts";
    Recent                              "recent"                   "Folders"                 "Recent folders...";
    LeaveBook                           "leave_book"               "Folders"                 "Close comic book";
    SpreadToggle                        "spread_toggle"            "View"                    "Double page mode";
    SpreadShift                         "spread_shift"             "View"                    "Shift double pages by one page";
    ReadingOrder                        "reading_order"            "View"                    "Manga mode (right to left)";
    ToggleFilter                        "toggle_filter"            "View"                    "Scaling filter";
    ToggleFullscreen                    "toggle_fullscreen"        "View"                    "Full screen";
    FullscreenOff                       "fullscreen_off"           "View"                    "Leave full screen";
    CopyImage                           "copy_image"               "Export"                  "Copy picture";
    CopyPath                            "copy_path"                "Export"                  "Copy path";
    Reload                              "reload"                   "View"                    "Reload";
    OpenWithMenu                        "open_with"                "Open with"               "Open with...";
    Help                                "help"                     "General"                 "Keyboard shortcuts";
    MenuBar                             "menu_bar"                 "View"                    "Show menu bar";
    ViewPicture                         "view_picture"             "View"                    "Picture view";
    ViewTo(FolderView::Grid)            "view_grid"                "View"                    "Grid view";
    ViewTo(FolderView::Rows)            "view_rows"                "View"                    "Rows view";
    ViewTo(FolderView::Details)         "view_details"             "View"                    "Details view";
    OpenFile                            "open_file"                "Folders"                 "Open file...";
    OpenFolder                          "open_folder"              "Folders"                 "Open folder...";
    SaveCopy                            "save_copy"                "Export"                  "Save a copy...";
    Palette                             "palette"                  "General"                 "Command palette...";
    Settings                            "settings"                 "General"                 "Settings...";
    OrderTo(OrderPick::List)            "order_list"               "View"                    "Default sort order";
    OrderTo(OrderPick::Name)            "order_name"               "View"                    "Sort by name";
    OrderTo(OrderPick::Type)            "order_type"               "View"                    "Sort by type";
    OrderTo(OrderPick::Pixels)          "order_pixels"             "View"                    "Sort by dimensions";
    OrderTo(OrderPick::Size)            "order_size"               "View"                    "Sort by file size";
    OrderTo(OrderPick::Rating)          "order_rating"             "View"                    "Sort by rating";
    OrderReverse                        "order_reverse"            "View"                    "Reverse order";
    OrderTo(OrderPick::Sharpest)        "order_sharpest"           "View"                    "Sort by sharpness";
    OrderTo(OrderPick::Colour)          "order_colour"             "View"                    "Sort by colour";
    OrderTo(OrderPick::Time)            "order_time"               "View"                    "Sort by date taken";
    FilterTo(ListFilter::All)           "filter_all"               "View"                    "Filter: show all";
    FilterTo(ListFilter::Pictures)      "filter_pictures"          "View"                    "Filter: pictures only";
    FilterTo(ListFilter::Videos)        "filter_videos"            "View"                    "Filter: videos only";
    FilterTo(ListFilter::AnyKind)       "filter_any_kind"          "View"                    "Filter: pictures and videos";
    FilterTo(ListFilter::Rated)         "filter_rated"             "View"                    "Filter: rated";
    FilterTo(ListFilter::Labelled)      "filter_labelled"          "View"                    "Filter: with colour label";
    FilterTo(ListFilter::NoScreenshots) "filter_no_screenshots"    "View"                    "Filter: hide screenshots";
    Theme(ThemePick::Dark)              "theme_dark"               "View"                    "Theme: dark";
    Theme(ThemePick::Black)             "theme_black"              "View"                    "Theme: black";
    Theme(ThemePick::Grey)              "theme_grey"               "View"                    "Theme: grey";
    Theme(ThemePick::HighContrast)      "theme_high_contrast"      "View"                    "Theme: high contrast";
    IconTo(Icon::BothEyes)              "icon_both"                "View"                    "Icon: both eyes open";
    IconTo(Icon::Wink)                  "icon_wink"                "View"                    "Icon: winking";
    IconTo(Icon::OneEye)                "icon_one"                 "View"                    "Icon: one eye";
    ColourManagementToggle              "colour_management_toggle" "View"                    "Colour management";
    StatsReport                         "stats_report"             "View"                    "Statistics";
    TileSoundTo(TileSound::Focused)     "tile_sound_focused"       "Video tiles"             "Tile sound: active tile only";
    TileSoundTo(TileSound::All)         "tile_sound_all"           "Video tiles"             "Tile sound: all tiles";
    TilesBarTo(TilesBar::Bottom)        "tiles_bar_bottom"         "Video tiles"             "Tile toolbar: bottom";
    TilesBarTo(TilesBar::Top)           "tiles_bar_top"            "Video tiles"             "Tile toolbar: top";
    TilesBarTo(TilesBar::Left)          "tiles_bar_left"           "Video tiles"             "Tile toolbar: left";
    TilesBarTo(TilesBar::Right)         "tiles_bar_right"          "Video tiles"             "Tile toolbar: right";
    TilesBarTo(TilesBar::Off)           "tiles_bar_off"            "Video tiles"             "Tile toolbar: off";
    Quit                                "quit"                     "General"                 "Quit";
    MoveToTarget(1)                     "move_to_1"                "Select, move and delete" "Move to folder 1";
    CopyToTarget(1)                     "copy_to_1"                "Select, move and delete" "Copy to folder 1";
    SetTarget(1)                        "set_target_1"             "Folders"                 "Use this folder as folder 1";
    OpenWith(1)                         "open_with_1"              "Open with"               "Open with program 1";
    MoveToTarget(2)                     "move_to_2"                "Select, move and delete" "Move to folder 2";
    CopyToTarget(2)                     "copy_to_2"                "Select, move and delete" "Copy to folder 2";
    SetTarget(2)                        "set_target_2"             "Folders"                 "Use this folder as folder 2";
    OpenWith(2)                         "open_with_2"              "Open with"               "Open with program 2";
    MoveToTarget(3)                     "move_to_3"                "Select, move and delete" "Move to folder 3";
    CopyToTarget(3)                     "copy_to_3"                "Select, move and delete" "Copy to folder 3";
    SetTarget(3)                        "set_target_3"             "Folders"                 "Use this folder as folder 3";
    OpenWith(3)                         "open_with_3"              "Open with"               "Open with program 3";
    MoveToTarget(4)                     "move_to_4"                "Select, move and delete" "Move to folder 4";
    CopyToTarget(4)                     "copy_to_4"                "Select, move and delete" "Copy to folder 4";
    SetTarget(4)                        "set_target_4"             "Folders"                 "Use this folder as folder 4";
    OpenWith(4)                         "open_with_4"              "Open with"               "Open with program 4";
    MoveToTarget(5)                     "move_to_5"                "Select, move and delete" "Move to folder 5";
    CopyToTarget(5)                     "copy_to_5"                "Select, move and delete" "Copy to folder 5";
    SetTarget(5)                        "set_target_5"             "Folders"                 "Use this folder as folder 5";
    OpenWith(5)                         "open_with_5"              "Open with"               "Open with program 5";
    MoveToTarget(6)                     "move_to_6"                "Select, move and delete" "Move to folder 6";
    CopyToTarget(6)                     "copy_to_6"                "Select, move and delete" "Copy to folder 6";
    SetTarget(6)                        "set_target_6"             "Folders"                 "Use this folder as folder 6";
    OpenWith(6)                         "open_with_6"              "Open with"               "Open with program 6";
    MoveToTarget(7)                     "move_to_7"                "Select, move and delete" "Move to folder 7";
    CopyToTarget(7)                     "copy_to_7"                "Select, move and delete" "Copy to folder 7";
    SetTarget(7)                        "set_target_7"             "Folders"                 "Use this folder as folder 7";
    OpenWith(7)                         "open_with_7"              "Open with"               "Open with program 7";
    MoveToTarget(8)                     "move_to_8"                "Select, move and delete" "Move to folder 8";
    CopyToTarget(8)                     "copy_to_8"                "Select, move and delete" "Copy to folder 8";
    SetTarget(8)                        "set_target_8"             "Folders"                 "Use this folder as folder 8";
    OpenWith(8)                         "open_with_8"              "Open with"               "Open with program 8";
    MoveToTarget(9)                     "move_to_9"                "Select, move and delete" "Move to folder 9";
    CopyToTarget(9)                     "copy_to_9"                "Select, move and delete" "Copy to folder 9";
    SetTarget(9)                        "set_target_9"             "Folders"                 "Use this folder as folder 9";
    OpenWith(9)                         "open_with_9"              "Open with"               "Open with program 9";
    SetChrome(Chrome::Minimal)          "chrome_minimal"           "View"                    "Toolbars: none";
    SetChrome(Chrome::Menus)            "chrome_menus"             "View"                    "Toolbars: menu bar";
    SetChrome(Chrome::Toolbar)          "chrome_toolbar"           "View"                    "Toolbars: toolbar";
    SetChrome(Chrome::Full)             "chrome_full"              "View"                    "Toolbars: menu bar and toolbar";
    CollageLayoutTo(Layout::Justified)  "collage_layout_justified" "Collage"                 "Collage layout: rows";
    CollageLayoutTo(Layout::Grid)       "collage_layout_grid"      "Collage"                 "Collage layout: grid";
    CollageLayoutTo(Layout::Masonry)    "collage_layout_masonry"   "Collage"                 "Collage layout: columns";
    CollageLayoutTo(Layout::Featured)   "collage_layout_featured"  "Collage"                 "Collage layout: one large";
    TilesLayoutTo(Layout::Grid)         "tiles_layout_grid"        "Video tiles"             "Tile layout: grid";
    TilesLayoutTo(Layout::Centre)       "tiles_layout_centre"      "Video tiles"             "Tile layout: large in the centre";
    TilesLayoutTo(Layout::Best)         "tiles_layout_best"        "Video tiles"             "Tile layout: best fit";
    TilesLayoutTo(Layout::Mosaic)       "tiles_layout_mosaic"      "Video tiles"             "Tile layout: mosaic";
}

impl Command {
    /// Whether it chooses how large the picture is for the window.
    pub fn scales(self) -> bool {
        matches!(
            self,
            Command::Fit
                | Command::ScaleFit
                | Command::ScaleFill
                | Command::ScaleActual
                | Command::ScaleWidth
                | Command::ScaleHeight
                | Command::ScaleCycleNext
                | Command::ScaleCyclePrev
        )
    }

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
        self.words().name
    }

    /// The help overlay's section for this command (T-028), one of [`Command::GROUPS`].
    pub fn group(self) -> &'static str {
        self.words().group
    }

    /// The help overlay's words for this command (T-305, D-324): a short phrase, its config id dimmed
    /// after it.
    pub fn phrase(self) -> &'static str {
        self.words().phrase
    }

    /// Every command (T-332, D-331), in the table's order: the plain ones, then the numbered ones, the chrome modes and the
    /// layouts by name.
    pub fn all() -> Vec<Command> {
        TABLE.iter().map(|(_, c)| *c).collect()
    }

    /// The help overlay's sections, in display order.
    pub const GROUPS: [&'static str; 11] = [
        "Navigation",
        "View",
        "Compare",
        "Collage",
        "Video tiles",
        "Select, move and delete",
        "Edit",
        "Export",
        "Open with",
        "Folders",
        "General",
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
                | Command::ContrastDown
                | Command::ContrastUp
                | Command::BrightnessDown
                | Command::BrightnessUp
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
        let name = match s.trim() {
            // its name until 0.6.148, when it stepped through four filters
            "filter_next" => "filter_bar",
            name => name,
        };
        TABLE
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, c)| *c)
            .ok_or_else(|| format!("unknown command '{name}'"))
    }
}

#[cfg(test)]
mod tests {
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

    #[test]
    fn every_name_is_there_once_and_parses_back() {
        let mut names = std::collections::HashSet::new();
        for c in Command::all() {
            assert!(names.insert(c.name()), "{} twice", c.name());
            assert_eq!(c.name().parse::<Command>(), Ok(c));
            assert!(
                Command::GROUPS.contains(&c.group()),
                "{}: {}",
                c.name(),
                c.group()
            );
        }
        assert_eq!("filter_next".parse(), Ok(Command::FilterBar));
    }

    #[test]
    fn every_command_has_its_own_phrase_in_its_group() {
        let mut seen: std::collections::HashMap<(&str, &str), Command> =
            std::collections::HashMap::new();
        for c in Command::all() {
            let p = c.phrase();
            assert!(!p.trim().is_empty(), "{} has no phrase", c.name());
            assert!(
                p.is_ascii() && p.len() <= 48,
                "{}: {p:?} (ASCII, at most 48 bytes)",
                c.name()
            );
            if let Some(other) = seen.insert((c.group(), p), c) {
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
    fn a_name_out_of_the_table_is_refused() {
        assert!("bogus".parse::<Command>().is_err());
        // target slots are 1..=9 only
        assert!("move_to_0".parse::<Command>().is_err());
        assert!("copy_to_10".parse::<Command>().is_err());
        assert!("set_target_0".parse::<Command>().is_err());
    }
}
