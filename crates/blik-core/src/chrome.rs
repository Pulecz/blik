//! Chrome modes (T-062, D-124..D-126, D-144): what surrounds the picture, and the menu bar and
//! toolbar generated from the one command registry. Toolkit-free: an icon is a NAME here; the
//! front-end maps it to a glyph (Phosphor, D-144) or a short word.
//!
//! - `minimal`: no bars (keys, `?`, the right-click menu, [`context_items`]);
//! - `menus`: a menu bar; `toolbar`: an icon toolbar, the menu bar on F10; `full`: both.
//! - The first GUI start with no config.toml asks once and writes the config with the answer
//!   ([`first_run_config`], ds's way, D-126).

use crate::collage::Layout;
use crate::config::{TileSound, TilesBar};
use crate::details::FolderView;
use crate::filter::ListFilter;
use crate::icon::Icon;
use crate::input::{Command, OrderPick, ThemePick};

/// `[ui] chrome` (D-124).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Chrome {
    #[default]
    Minimal,
    Menus,
    Toolbar,
    Full,
}

impl Chrome {
    /// In the first-run overlay's order (keys 1-4).
    pub const ALL: [Chrome; 4] = [
        Chrome::Minimal,
        Chrome::Menus,
        Chrome::Toolbar,
        Chrome::Full,
    ];

    /// The config spelling.
    pub fn name(self) -> &'static str {
        match self {
            Chrome::Minimal => "minimal",
            Chrome::Menus => "menus",
            Chrome::Toolbar => "toolbar",
            Chrome::Full => "full",
        }
    }

    pub fn from_name(s: &str) -> Option<Chrome> {
        Chrome::ALL.into_iter().find(|c| c.name() == s)
    }

    /// The menu bar is always shown (in `toolbar` it comes and goes with F10).
    pub fn menu_bar(self) -> bool {
        matches!(self, Chrome::Menus | Chrome::Full)
    }

    pub fn toolbar(self) -> bool {
        matches!(self, Chrome::Toolbar | Chrome::Full)
    }

    /// One line for the first-run overlay.
    pub fn describe(self) -> &'static str {
        match self {
            Chrome::Minimal => "only the picture; keys, and ? lists them",
            Chrome::Menus => "a menu bar on top",
            Chrome::Toolbar => "a row of icons; F10 shows the menus",
            Chrome::Full => "menus and icons",
        }
    }
}

/// The menu bar's top menus, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Menu {
    File,
    Edit,
    View,
    Go,
    Tools,
    Help,
}

impl Menu {
    pub const ALL: [Menu; 6] = [
        Menu::File,
        Menu::Edit,
        Menu::View,
        Menu::Go,
        Menu::Tools,
        Menu::Help,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Menu::File => "File",
            Menu::Edit => "Edit",
            Menu::View => "View",
            Menu::Go => "Go",
            Menu::Tools => "Tools",
            Menu::Help => "Help",
        }
    }
}

/// One row of a menu: a command (in a submenu when named), or a separator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Cmd(Option<&'static str>, Command),
    Separator,
}

use Command as C;
use Item::{Cmd, Separator};

const fn top(c: Command) -> Item {
    Cmd(None, c)
}

const fn sub(name: &'static str, c: Command) -> Item {
    Cmd(Some(name), c)
}

/// The two submenus that send files to a target's folder.
pub const MOVE_TO: &str = "Move to";
pub const COPY_TO: &str = "Copy to";

const FILE: &[Item] = &[
    top(C::OpenFile),
    top(C::OpenFolder),
    top(C::Recent),
    Separator,
    top(C::SaveCopy),
    top(C::OpenWithMenu),
    top(C::Reload),
    Separator,
    top(C::CopyImage),
    top(C::CopyPath),
    Separator,
    top(C::Quit),
];

const EDIT: &[Item] = &[
    top(C::Undo),
    top(C::Redo),
    Separator,
    sub(MOVE_TO, C::MoveToTarget(1)),
    sub(MOVE_TO, C::MoveToTarget(2)),
    sub(MOVE_TO, C::MoveToTarget(3)),
    sub(MOVE_TO, C::MoveToTarget(4)),
    sub(MOVE_TO, C::MoveToTarget(5)),
    sub(MOVE_TO, C::MoveToTarget(6)),
    sub(MOVE_TO, C::MoveToTarget(7)),
    sub(MOVE_TO, C::MoveToTarget(8)),
    sub(MOVE_TO, C::MoveToTarget(9)),
    sub(COPY_TO, C::CopyToTarget(1)),
    sub(COPY_TO, C::CopyToTarget(2)),
    sub(COPY_TO, C::CopyToTarget(3)),
    sub(COPY_TO, C::CopyToTarget(4)),
    sub(COPY_TO, C::CopyToTarget(5)),
    sub(COPY_TO, C::CopyToTarget(6)),
    sub(COPY_TO, C::CopyToTarget(7)),
    sub(COPY_TO, C::CopyToTarget(8)),
    sub(COPY_TO, C::CopyToTarget(9)),
    top(C::RenameMarked),
    top(C::DateFoldersMarked),
    top(C::Trash),
    top(C::DeletePermanent),
    Separator,
    top(C::MarkToggle),
    sub("More marks", C::MarkClear),
    sub("More marks", C::MarkRange),
    sub("More marks", C::MarkInvert),
    sub("More marks", C::BurstSwapMarks),
    sub("More marks", C::MarkBelow),
    sub("More marks", C::MarkDupesKeepSharpest),
    top(C::ToggleCullArm),
    Separator,
    top(C::WriteRotateCW),
    top(C::WriteRotateCCW),
    top(C::WriteFlipHorizontal),
    top(C::WriteFlipVertical),
    top(C::Crop),
    Separator,
    top(C::Settings),
];

const VIEW: &[Item] = &[
    top(C::ViewPicture),
    top(C::ViewTo(FolderView::Grid)),
    top(C::ViewTo(FolderView::Rows)),
    top(C::ViewTo(FolderView::Details)),
    Separator,
    top(C::GridNames),
    top(C::GridLarger),
    top(C::GridSmaller),
    top(C::BurstFold),
    sub("Order", C::SortNext),
    sub("Order", C::OrderTo(OrderPick::List)),
    sub("Order", C::OrderTo(OrderPick::Name)),
    sub("Order", C::OrderTo(OrderPick::Type)),
    sub("Order", C::OrderTo(OrderPick::Pixels)),
    sub("Order", C::OrderTo(OrderPick::Size)),
    sub("Order", C::OrderTo(OrderPick::Time)),
    sub("Order", C::OrderTo(OrderPick::Rating)),
    sub("Order", C::OrderTo(OrderPick::Sharpest)),
    sub("Order", C::OrderTo(OrderPick::Colour)),
    sub("Order", C::OrderReverse),
    sub("Filter", C::FilterBar),
    sub("Filter", C::FilterTo(ListFilter::All)),
    sub("Filter", C::FilterTo(ListFilter::Pictures)),
    sub("Filter", C::FilterTo(ListFilter::Videos)),
    sub("Filter", C::FilterTo(ListFilter::AnyKind)),
    sub("Filter", C::FilterTo(ListFilter::Rated)),
    sub("Filter", C::FilterTo(ListFilter::Labelled)),
    sub("Filter", C::FilterTo(ListFilter::NoScreenshots)),
    sub("Filter", C::FilterStars),
    Separator,
    sub("Zoom", C::ZoomIn),
    sub("Zoom", C::ZoomOut),
    sub("Zoom", C::Fit),
    sub("Zoom", C::ScaleFit),
    sub("Zoom", C::ScaleActual),
    sub("Zoom", C::ScaleFill),
    sub("Zoom", C::ScaleWidth),
    sub("Zoom", C::ScaleHeight),
    sub("Zoom", C::ScaleCycleNext),
    sub("Zoom", C::ScaleCyclePrev),
    top(C::RotateCW),
    top(C::RotateCCW),
    sub("Brightness and contrast", C::BrightnessUp),
    sub("Brightness and contrast", C::BrightnessDown),
    sub("Brightness and contrast", C::ContrastUp),
    sub("Brightness and contrast", C::ContrastDown),
    sub("Brightness and contrast", C::ToneReset),
    sub("Pages", C::SpreadToggle),
    sub("Pages", C::SpreadShift),
    sub("Pages", C::ReadingOrder),
    Separator,
    top(C::ToggleInfo),
    top(C::VideoStats),
    top(C::Loupe),
    top(C::PeakingToggle),
    top(C::LutNext),
    top(C::ToggleFilter),
    top(C::ColourManagementToggle),
    Separator,
    sub("Folder tree", C::ToggleTree),
    sub("Folder tree", C::TreeToggleHidden),
    sub("Folder tree", C::TreeToggleCounts),
    top(C::ToggleFullscreen),
    sub("Theme", C::Theme(ThemePick::Dark)),
    sub("Theme", C::Theme(ThemePick::Black)),
    sub("Theme", C::Theme(ThemePick::Grey)),
    sub("Theme", C::Theme(ThemePick::HighContrast)),
    sub("Bars", C::SetChrome(Chrome::Minimal)),
    sub("Bars", C::SetChrome(Chrome::Menus)),
    sub("Bars", C::SetChrome(Chrome::Toolbar)),
    sub("Bars", C::SetChrome(Chrome::Full)),
    sub("Bars", C::MenuBar),
    sub("Icon", C::IconTo(Icon::BothEyes)),
    sub("Icon", C::IconTo(Icon::Wink)),
    sub("Icon", C::IconTo(Icon::OneEye)),
];

const GO: &[Item] = &[
    top(C::Next),
    top(C::Prev),
    top(C::First),
    top(C::Last),
    Separator,
    top(C::GroupNext),
    top(C::GroupPrev),
    Separator,
    top(C::LeaveBook),
];

const TOOLS: &[Item] = &[
    sub("Slideshow", C::ToggleSlideshow),
    sub("Slideshow", C::SlideshowSlower),
    sub("Slideshow", C::SlideshowFaster),
    sub("Slideshow", C::SlideshowShuffle),
    sub("Animation and video", C::TogglePlay),
    sub("Animation and video", C::FramePrev),
    sub("Animation and video", C::FrameNext),
    sub("Animation and video", C::VideoTools),
    Separator,
    sub("Compare", C::CompareToggle),
    sub("Compare", C::CompareSwap),
    sub("Compare", C::ComparePromote),
    sub("Compare", C::CompareFlip),
    sub("Compare", C::CompareLink),
    sub("Compare", C::CompareLinkMode),
    sub("Compare", C::ComparePin),
    sub("Compare", C::CompareUnpin),
    sub("Compare", C::CompareNextPane),
    sub("Collage", C::CollageToggle),
    sub("Collage", C::CollageLayout),
    sub("Collage", C::CollageLayoutTo(Layout::Justified)),
    sub("Collage", C::CollageLayoutTo(Layout::Grid)),
    sub("Collage", C::CollageLayoutTo(Layout::Masonry)),
    sub("Collage", C::CollageLayoutTo(Layout::Featured)),
    sub("Collage", C::CollageMore),
    sub("Collage", C::CollageFewer),
    sub("Collage", C::CollagePageNext),
    sub("Collage", C::CollagePagePrev),
    sub("Collage", C::CollageSlideshowMode),
    sub("Collage", C::CollageOpen),
    sub("Video tiles", C::TilesToggle),
    sub("Video tiles", C::TilesLayout),
    sub("Video tiles", C::TilesLayoutTo(Layout::Grid)),
    sub("Video tiles", C::TilesLayoutTo(Layout::Centre)),
    sub("Video tiles", C::TilesLayoutTo(Layout::Best)),
    sub("Video tiles", C::TilesLayoutTo(Layout::Mosaic)),
    sub("Video tiles", C::TilesFewer),
    sub("Video tiles", C::TilesMore),
    sub("Video tiles", C::TilesReorder),
    sub("Video tiles", C::TilesPauseAll),
    sub("Video tiles", C::TilesSound),
    sub("Video tiles", C::TileSoundTo(TileSound::Focused)),
    sub("Video tiles", C::TileSoundTo(TileSound::All)),
    sub("Video tiles", C::TileBig),
    sub("Video tiles", C::TileFill),
    sub("Video tiles", C::TileGrow),
    sub("Video tiles", C::TileShrink),
    sub("Video tiles", C::TileClose),
    sub("Video tiles", C::TilesCloseAll),
    sub("Tiles' bar", C::TilesBarTo(TilesBar::Bottom)),
    sub("Tiles' bar", C::TilesBarTo(TilesBar::Top)),
    sub("Tiles' bar", C::TilesBarTo(TilesBar::Left)),
    sub("Tiles' bar", C::TilesBarTo(TilesBar::Right)),
    sub("Tiles' bar", C::TilesBarTo(TilesBar::Off)),
    sub("Clip screens", C::ClipScreenNext),
    sub("Clip screens", C::ClipScreenPrev),
    sub("Clip screens", C::ClipPick),
    sub("Clip screens", C::ClipPickSame),
    Separator,
    sub("Make copies", C::Shrink),
    sub("Make copies", C::ShrinkPrompt),
    sub("Make copies", C::Convert),
    sub("Make copies", C::OptimizeMarked),
    sub("Make copies", C::StripMarked),
    sub("Make copies", C::OrientMarked),
    sub("Make copies", C::RecompressMarked),
    top(C::StatsReport),
];

const HELP: &[Item] = &[top(C::Help), top(C::Palette)];

/// A top menu's rows, in order. Rows sharing a submenu name are one submenu, at its first row.
pub fn items(menu: Menu) -> &'static [Item] {
    match menu {
        Menu::File => FILE,
        Menu::Edit => EDIT,
        Menu::View => VIEW,
        Menu::Go => GO,
        Menu::Tools => TOOLS,
        Menu::Help => HELP,
    }
}

/// The right-click menu (T-507, DESIGN 45.2) in the viewer or the `grid`, on a picture or a `video`: the
/// commands for the one under the pointer. What the file is decides its edits: a video has blik's video
/// tools, a picture the rest; the crop is the viewer's.
pub fn context_items(grid: bool, video: bool) -> Vec<Item> {
    let mut out = if grid {
        vec![top(C::ToggleGrid), Separator]
    } else {
        vec![top(C::Next), top(C::Prev), Separator]
    };
    out.push(top(C::MarkToggle));
    out.extend((1..=9).map(|n| sub(MOVE_TO, C::MoveToTarget(n))));
    out.extend((1..=9).map(|n| sub(COPY_TO, C::CopyToTarget(n))));
    out.push(Separator);
    if video {
        // the tools read the video that plays
        if !grid {
            out.push(top(C::VideoTools));
        }
    } else {
        let edits = [
            C::WriteRotateCW,
            C::WriteRotateCCW,
            C::WriteFlipHorizontal,
            C::WriteFlipVertical,
            C::Crop,
            C::Shrink,
            C::Convert,
        ];
        let here = |c: &C| !(grid && *c == C::Crop);
        out.extend(edits.into_iter().filter(here).map(|c| sub("Edit", c)));
        out.push(top(C::CopyImage));
    }
    out.extend([top(C::OpenWithMenu), Separator]);
    out.extend([top(C::ToggleInfo), top(C::Trash)]);
    out
}

/// The view selector (T-612, D-509), at the same place on every toolbar that has it. The front-end draws it as one: a
/// button each with its word, or one button with the list where the window is too narrow.
pub const VIEWS: &[Command] = &[
    C::ViewPicture,
    C::ViewTo(FolderView::Grid),
    C::ViewTo(FolderView::Rows),
    C::ViewTo(FolderView::Details),
];

/// The pictures and videos switch, on the grid's toolbar in a folder that has both.
pub const KINDS: &[Command] = &[
    C::FilterTo(ListFilter::AnyKind),
    C::FilterTo(ListFilter::Pictures),
    C::FilterTo(ListFilter::Videos),
];

/// The collage's layouts: one of them is on.
pub const LAYOUTS: &[Command] = &[
    C::CollageLayoutTo(Layout::Justified),
    C::CollageLayoutTo(Layout::Grid),
    C::CollageLayoutTo(Layout::Masonry),
    C::CollageLayoutTo(Layout::Featured),
];

/// The toolbar while pictures are compared (T-614). The blink is held down, not clicked.
pub const TOOLBAR_COMPARE: &[&[Command]] = &[
    &[C::CompareToggle],
    &[
        C::CompareSwap,
        C::CompareBlink,
        C::CompareFlip,
        C::CompareLink,
    ],
    &[C::ComparePin, C::CompareUnpin],
    &[C::Prev, C::Next],
    &[C::Undo, C::Trash],
    &[C::ToggleInfo, C::Help],
];

/// The toolbar over the collage. How many a page and which page stand between the buttons that change them.
pub const TOOLBAR_COLLAGE: &[&[Command]] = &[
    &[C::CollageToggle],
    LAYOUTS,
    &[C::CollageFewer, C::CollageMore],
    &[C::CollagePagePrev, C::CollagePageNext],
    &[C::ToggleSlideshow, C::CollageSlideshowMode],
    &[C::ToggleInfo, C::Help],
];

/// The toolbar, left to right, in groups (a gap between groups).
pub const TOOLBAR: &[&[Command]] = &[
    VIEWS,
    &[C::Prev, C::Next],
    &[C::ZoomOut, C::ZoomIn, C::Fit, C::ToggleFullscreen],
    &[C::RotateCCW, C::RotateCW],
    &[
        C::ToggleTree,
        C::CompareToggle,
        C::CollageToggle,
        C::ToggleSlideshow,
    ],
    &[C::Undo, C::Trash],
    &[C::ToggleInfo, C::Help],
];

/// The toolbar's groups while the grid is open (T-514, D-422): what acts on the cells and on the marked ones. Move
/// to, with its list of folders, is the front-end's and stands behind the marks.
pub const TOOLBAR_GRID: &[&[Command]] = &[
    VIEWS,
    &[C::ToggleTree],
    &[C::GridSmaller, C::GridLarger, C::GridNames],
    KINDS,
    &[C::SortNext, C::FilterBar, C::BurstFold],
    &[C::MarkInvert],
    &[C::Undo, C::Trash],
    &[C::ToggleSlideshow, C::ToggleInfo, C::Help],
];

impl Command {
    /// The menu row and toolbar tooltip text. Commands only reachable by keys (a mode's own keys,
    /// the tree's) keep their config name, which `?` shows too.
    pub fn label(self) -> String {
        let s = match self {
            C::OpenFile => "Open...",
            C::OpenFolder => "Open folder...",
            C::Recent => "Recent folders...",
            C::SaveCopy => "Save a copy as...",
            C::OpenWithMenu => "Open with...",
            C::Reload => "Reload",
            C::CopyImage => "Copy the picture",
            C::CopyPath => "Copy the path",
            C::Quit => "Quit",
            C::Undo => "Undo",
            C::Redo => "Redo",
            C::RenameMarked => "Rename...",
            C::DateFoldersMarked => "Move into date folders...",
            C::Trash => "Move to the trash",
            C::DeletePermanent => "Delete permanently",
            C::MarkToggle => "Mark / unmark",
            C::MarkClear => "Clear the marks",
            C::MarkRange => "Mark from the last marked to here",
            C::MarkInvert => "Invert the marks",
            C::BurstSwapMarks => "Swap the marks in this burst",
            C::MarkBelow => "Mark the less sharp ones",
            C::MarkDupesKeepSharpest => "Mark the near duplicates, keep the sharpest",
            C::ToggleCullArm => "Arm / disarm the digit keys",
            C::WriteRotateCW => "Rotate the file right",
            C::WriteRotateCCW => "Rotate the file left",
            C::WriteFlipHorizontal => "Flip the file left-right",
            C::WriteFlipVertical => "Flip the file upside down",
            C::Crop => "Crop the file...",
            C::ToggleGrid => "Grid",
            C::ViewPicture => "Picture",
            C::ViewTo(FolderView::Grid) => "Grid",
            C::ViewTo(FolderView::Rows) => "Rows",
            C::ViewTo(FolderView::Details) => "Details",
            C::GridNames => "Names under the pictures",
            C::GridLarger => "Larger cells",
            C::GridSmaller => "Smaller cells",
            C::BurstFold => "Fold the bursts",
            C::SortNext => "Next order",
            C::OrderTo(OrderPick::List) => "As the folder is",
            C::OrderTo(OrderPick::Name) => "Name",
            C::OrderTo(OrderPick::Type) => "Type",
            C::OrderTo(OrderPick::Pixels) => "Pixels",
            C::OrderTo(OrderPick::Size) => "Size",
            C::OrderTo(OrderPick::Time) => "Date taken",
            C::OrderTo(OrderPick::Rating) => "Rating",
            C::OrderReverse => "Turned round",
            C::OrderTo(OrderPick::Sharpest) => "Sharpest first",
            C::OrderTo(OrderPick::Colour) => "Colour",
            C::FilterBar => "Filter bar",
            C::FilterTo(ListFilter::All) => "Everything",
            C::FilterTo(ListFilter::AnyKind) => "Pictures and videos",
            C::FilterTo(ListFilter::Pictures) => "Only pictures",
            C::FilterTo(ListFilter::Videos) => "Only videos",
            C::FilterTo(ListFilter::Rated) => "Only the rated",
            C::FilterTo(ListFilter::Labelled) => "Only the labelled",
            C::FilterTo(ListFilter::NoScreenshots) => "No screenshots",
            C::FilterStars => "One more star",
            C::ZoomIn => "Zoom in",
            C::ZoomOut => "Zoom out",
            C::Fit => "Fit",
            C::ScaleFit => "Fit the window",
            C::ScaleActual => "Actual size (100 %)",
            C::ScaleFill => "Fill the window",
            C::ScaleWidth => "Fit the width",
            C::ScaleHeight => "Fit the height",
            C::ScaleCycleNext => "Next of these",
            C::ScaleCyclePrev => "The one before",
            C::RotateCW => "Rotate view right",
            C::RotateCCW => "Rotate view left",
            C::BrightnessUp => "Brighter",
            C::BrightnessDown => "Darker",
            C::ContrastUp => "More contrast",
            C::ContrastDown => "Less contrast",
            C::ToneReset => "As the file is",
            C::SpreadToggle => "Two-page spreads on / off",
            C::SpreadShift => "Shift the pairing by a page",
            C::ReadingOrder => "Right to left / left to right",
            C::ToggleInfo => "Information",
            C::VideoStats => "mpv's statistics",
            C::Loupe => "Loupe",
            C::PeakingToggle => "Focus peaking (preview)",
            C::LutNext => "Next LUT (preview)",
            C::ToggleFilter => "Pixel filter",
            C::ColourManagementToggle => "Colour management",
            C::ToggleTree => "Folder tree on / off",
            C::TreeToggleHidden => "Hidden folders",
            C::TreeToggleCounts => "Numbers of pictures",
            C::ToggleFullscreen => "Full screen",
            C::IconTo(Icon::BothEyes) => "Both eyes",
            C::IconTo(Icon::Wink) => "A wink",
            C::IconTo(Icon::OneEye) => "One eye",
            C::Theme(ThemePick::Dark) => "Dark",
            C::Theme(ThemePick::Black) => "Black",
            C::Theme(ThemePick::Grey) => "Grey",
            C::Theme(ThemePick::HighContrast) => "High contrast",
            C::SetChrome(Chrome::Minimal) => "None (minimal)",
            C::SetChrome(Chrome::Menus) => "Menus",
            C::SetChrome(Chrome::Toolbar) => "Toolbar",
            C::SetChrome(Chrome::Full) => "Both (full)",
            C::MenuBar => "Menu bar for a moment",
            C::Next => "Next",
            C::Prev => "Previous",
            C::First => "First",
            C::Last => "Last",
            C::GroupNext => "Next time group",
            C::GroupPrev => "Previous time group",
            C::LeaveBook => "Leave the comic book",
            C::ToggleSlideshow => "Start / stop",
            C::SlideshowSlower => "Slower",
            C::SlideshowFaster => "Faster",
            C::SlideshowShuffle => "Shuffle on / off",
            C::TogglePlay => "Play / pause",
            C::FramePrev => "Frame back",
            C::FrameNext => "Frame forward",
            C::VideoTools => "Video tools...",
            C::CompareToggle => "Compare on / off",
            C::CompareSwap => "Swap the pictures",
            C::ComparePromote => "This one is the reference",
            C::CompareFlip => "Side by side / stacked",
            C::CompareLink => "Zoom together on / off",
            C::CompareLinkMode => "Together: same part / same pixel size",
            C::ComparePin => "Keep as another pane",
            C::CompareUnpin => "Drop this pane",
            C::CompareBlink => "Hold the button: the other picture in the same place",
            C::CompareNextPane => "Next pane",
            C::CollageToggle => "Collage on / off",
            C::CollageLayout => "Next layout",
            C::CollageLayoutTo(Layout::Justified) => "Rows",
            C::CollageLayoutTo(Layout::Grid) => "Grid",
            C::CollageLayoutTo(Layout::Masonry) => "Columns",
            C::CollageLayoutTo(Layout::Featured) => "One large",
            C::CollageMore => "One picture more",
            C::CollageFewer => "One picture fewer",
            C::CollagePageNext => "Next page",
            C::CollagePagePrev => "Previous page",
            C::CollageSlideshowMode => "Slideshow by pages / by pictures",
            C::CollageOpen => "This one full size, and back",
            C::TilesToggle => "Video tiles on / off",
            C::TilesLayout => "Next layout",
            C::TilesLayoutTo(Layout::Grid) => "Grid",
            C::TilesLayoutTo(Layout::Centre) => "Centre",
            C::TilesLayoutTo(Layout::Best) => "Best",
            C::TilesLayoutTo(Layout::Mosaic) => "Mosaic",
            C::TilesFewer => "Fewer tiles, larger",
            C::TilesMore => "More tiles",
            C::TilesReorder => "Reorder by clicks",
            C::TilesPauseAll => "Pause / play all",
            C::TilesSound => "Sound: all / one",
            C::TileSoundTo(TileSound::Focused) => "Sound of one",
            C::TileSoundTo(TileSound::All) => "Sound of all",
            C::TileBig => "This tile in the big place",
            C::TileFill => "This tile fills the window",
            C::TileGrow => "This tile larger",
            C::TileShrink => "This tile smaller",
            C::TileClose => "Close this tile",
            C::TilesCloseAll => "Close every tile",
            C::TilesBarTo(TilesBar::Bottom) => "At the bottom",
            C::TilesBarTo(TilesBar::Top) => "At the top",
            C::TilesBarTo(TilesBar::Left) => "At the left",
            C::TilesBarTo(TilesBar::Right) => "At the right",
            C::TilesBarTo(TilesBar::Off) => "Off",
            C::ClipScreenNext => "Next screen",
            C::ClipScreenPrev => "Previous screen",
            C::ClipPick => "Pick this one",
            C::ClipPickSame => "No visible difference",
            C::Shrink => "Smaller",
            C::ShrinkPrompt => "Smaller, size...",
            C::Convert => "In another format...",
            C::OptimizeMarked => "Fewer bytes, same pixels",
            C::StripMarked => "Without metadata",
            C::OrientMarked => "Turned upright",
            C::RecompressMarked => "As JPEG XL",
            C::StatsReport => "Report on the folder",
            C::Help => "Keys",
            C::Palette => "Command palette...",
            C::Settings => "Settings...",
            C::FullscreenOff => "Leave full screen",
            C::MoveToTarget(n) | C::CopyToTarget(n) | C::OpenWith(n) | C::SetTarget(n) => {
                return format!("Target {n}");
            }
            other => return other.name().to_string(),
        };
        s.to_string()
    }

    /// The toolbar icon's name, for the commands the toolbar shows (D-144: Phosphor names, mapped by
    /// the front-end).
    pub fn icon(self) -> Option<&'static str> {
        Some(match self {
            C::Prev => "caret-left",
            C::Next => "caret-right",
            C::ZoomOut => "magnifying-glass-minus",
            C::ZoomIn => "magnifying-glass-plus",
            C::Fit => "arrows-in",
            C::ToggleFullscreen => "arrows-out",
            C::RotateCCW => "arrow-counter-clockwise",
            C::RotateCW => "arrow-clockwise",
            C::ViewPicture => "image",
            C::ViewTo(FolderView::Grid) => "grid-four",
            C::ViewTo(FolderView::Rows) => "rows",
            C::ViewTo(FolderView::Details) => "list-bullets",
            C::ToggleTree => "tree-structure",
            C::CompareToggle => "columns",
            C::CollageToggle => "squares-four",
            C::ToggleSlideshow => "play",
            C::Undo => "arrow-u-up-left",
            C::Trash => "trash",
            C::ToggleInfo => "info",
            C::Help => "question",
            C::GridSmaller => "minus",
            C::GridLarger => "plus",
            C::GridNames => "text-aa",
            C::SortNext => "sort-ascending",
            C::FilterBar => "funnel",
            C::BurstFold => "stack",
            C::MarkInvert => "selection-inverse",
            C::CompareSwap => "swap",
            C::CompareBlink => "eye",
            C::CompareFlip => "square-split-vertical",
            C::CompareLink => "link",
            C::ComparePin => "push-pin",
            C::CompareUnpin => "minus",
            C::CollageLayoutTo(Layout::Justified) => "wall",
            C::CollageLayoutTo(Layout::Grid) => "grid-four",
            C::CollageLayoutTo(Layout::Masonry) => "columns",
            C::CollageLayoutTo(Layout::Featured) => "layout",
            C::CollageFewer => "minus",
            C::CollageMore => "plus",
            C::CollagePagePrev => "caret-left",
            C::CollagePageNext => "caret-right",
            C::CollageSlideshowMode => "repeat",
            _ => return None,
        })
    }

    /// The word beside the icon on the bar of compare and of the collage, whose buttons few know by heart; it goes
    /// where the window is too narrow.
    pub fn bar_word(self) -> Option<&'static str> {
        Some(match self {
            C::CompareToggle | C::CollageToggle => "done",
            C::CompareSwap => "swap",
            C::CompareBlink => "hold: the other one",
            C::CompareFlip => "stacked",
            C::CompareLink => "zoom together",
            C::ComparePin => "keep as a pane",
            C::CompareUnpin => "drop",
            C::CollageLayoutTo(Layout::Justified) => "rows",
            C::CollageLayoutTo(Layout::Grid) => "grid",
            C::CollageLayoutTo(Layout::Masonry) => "columns",
            C::CollageLayoutTo(Layout::Featured) => "one large",
            C::ToggleSlideshow => "slideshow",
            C::CollageSlideshowMode => "whole pages",
            _ => return None,
        })
    }

    /// Whether the toolbar shows this command.
    pub fn toolbar(self) -> bool {
        TOOLBAR.iter().any(|g| g.contains(&self))
    }

    /// The top menu (and submenu) this command sits in, if any.
    pub fn menu(self) -> Option<(Menu, Option<&'static str>)> {
        Menu::ALL.into_iter().find_map(|m| {
            items(m).iter().find_map(|i| match i {
                Cmd(sub, c) if *c == self => Some((m, *sub)),
                _ => None,
            })
        })
    }
}

/// The marker line pair in the shipped template that the first-run answer replaces.
const TEMPLATE_UI: &str = "# [ui]\n# chrome = \"minimal\"\n";

/// The first-run config (D-126): the shipped template with `[ui] chrome` set to the answer.
pub fn first_run_config(template: &str, answer: Chrome) -> String {
    template.replacen(
        TEMPLATE_UI,
        &format!("[ui]\nchrome = \"{}\"\n", answer.name()),
        1,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_menu_command_appears_once_and_has_a_label() {
        let mut seen = HashSet::new();
        for m in Menu::ALL {
            for i in items(m) {
                if let Cmd(_, c) = i {
                    assert!(seen.insert(c.name()), "{} twice in the menus", c.name());
                    assert_ne!(c.label(), c.name(), "{} has no label", c.name());
                    assert_eq!(c.menu().map(|(mm, _)| mm), Some(m));
                }
            }
        }
        assert!(seen.len() > 60, "{}", seen.len());
    }

    /// What the mouse has for a command that is no row of the menu bar (T-611, D-511).
    fn by_mouse(cmd: Command) -> Option<&'static str> {
        use Command::*;
        Some(match cmd {
            ScrollPageDown | ScrollPageUp | ScrollTop | ScrollBottom | PanLeft | PanRight
            | PanUp | PanDown | GridUp | GridDown | GridPageUp | GridPageDown | CollageLeft
            | CollageRight | CollageUp | CollageDown | TreeUp | TreeDown | TreePageUp
            | TreePageDown | TreeHome | TreeEnd | TreeHop => "the wheel, a drag, a click",
            TileNext | TilePrev | TileLeft | TileRight | TileUp | TileDown => "a click on the tile",
            TileMoveLeft | TileMoveRight | TileMoveUp | TileMoveDown => {
                "Tools, Video tiles, Reorder by clicks"
            }
            TreeExpand | TreeCollapse | TreeToggleExpand | TreeOpen | TreeOpenRecursive
            | TreeNewFolder | SetTarget(_) => "the folder's right-click menu",
            OpenWith(_) => "File, Open with... lists them",
            ToggleGrid => "View, Picture or the folder's view; a double click",
            CompareBlink => "held down: a button on compare's bar",
            FullscreenOff => "View, Full screen again",
            _ => return None,
        })
    }

    #[test]
    fn the_mouse_reaches_every_command() {
        let lost: Vec<&str> = Command::all()
            .into_iter()
            .filter(|c| c.menu().is_none() && by_mouse(*c).is_none())
            .map(Command::name)
            .collect();
        assert!(lost.is_empty(), "no menu row and no reason: {lost:?}");
        let both: Vec<&str> = Command::all()
            .into_iter()
            .filter(|c| c.menu().is_some() && by_mouse(*c).is_some())
            .map(Command::name)
            .collect();
        assert!(
            both.is_empty(),
            "a menu row and a reason for none: {both:?}"
        );
    }

    #[test]
    fn the_right_click_menu_offers_what_the_file_can_do() {
        let of = |grid, video| -> Vec<Command> {
            let cmd = |i: Item| match i {
                Cmd(_, c) => Some(c),
                Separator => None,
            };
            context_items(grid, video)
                .into_iter()
                .filter_map(cmd)
                .collect()
        };
        for (grid, video) in [(false, false), (true, false), (false, true), (true, true)] {
            let all = of(grid, video);
            for c in &all {
                assert_ne!(c.label(), c.name(), "{} has no label", c.name());
            }
            assert_eq!(all.contains(&C::Next), !grid);
            assert_eq!(all.contains(&C::ToggleGrid), grid);
            assert_eq!(all.contains(&C::WriteRotateCW), !video);
            assert_eq!(all.contains(&C::Crop), !video && !grid);
            assert_eq!(all.contains(&C::VideoTools), video && !grid);
            // what deletes stands last, away from the rows used most
            assert_eq!(all.last(), Some(&C::Trash));
            assert!(all.contains(&C::MoveToTarget(9)) && all.contains(&C::CopyToTarget(9)));
        }
    }

    #[test]
    fn the_toolbar_has_twenty_commands_each_with_an_icon_a_label_and_a_menu_row() {
        let all: Vec<Command> = TOOLBAR.iter().flat_map(|g| g.iter().copied()).collect();
        assert_eq!(all.len(), 20);
        for c in &all {
            assert!(c.icon().is_some(), "{} has no icon", c.name());
            assert!(c.toolbar());
            assert_ne!(c.label(), c.name());
            assert!(
                c.menu().is_some(),
                "{} is on the toolbar but in no menu",
                c.name()
            );
        }
        // an icon only for toolbar commands
        assert!(Command::Quit.icon().is_none() && !Command::Quit.toolbar());
    }

    #[test]
    fn the_grids_toolbar_acts_on_cells_and_each_button_has_an_icon_and_a_key_there() {
        let km = crate::input::Keymap::defaults();
        let keys = km.bindings(crate::input::Mode::Grid);
        let grid = crate::palette::State {
            grid: true,
            ..Default::default()
        };
        for c in TOOLBAR_GRID.iter().flat_map(|g| g.iter()) {
            // the switch has words, and Enter goes between the picture and the folder's view
            assert_eq!(c.icon().is_some(), !KINDS.contains(c), "{}", c.name());
            assert_ne!(c.label(), c.name());
            let no_key = KINDS.contains(c) || VIEWS.contains(c);
            assert_eq!(keys.iter().any(|(_, k)| k == c), !no_key, "{}", c.name());
            assert_eq!(crate::palette::refusal(*c, &grid, ""), None);
            assert!(!crate::palette::turns_the_view(*c));
        }
    }

    #[test]
    fn the_bars_of_compare_and_the_collage_act_there_and_each_button_has_an_icon_and_a_key() {
        use crate::input::{Keymap, Mode};
        let km = Keymap::defaults();
        let compare = crate::palette::State {
            compare: true,
            ..Default::default()
        };
        let collage = crate::palette::State {
            collage: true,
            ..Default::default()
        };
        for (bar, mode, state) in [
            (TOOLBAR_COMPARE, Mode::Compare, compare),
            (TOOLBAR_COLLAGE, Mode::Collage, collage),
        ] {
            let mut keys = km.bindings(Mode::Viewer);
            keys.extend(km.bindings(mode));
            for c in bar.iter().flat_map(|g| g.iter()) {
                assert!(c.icon().is_some(), "{} has no icon", c.name());
                assert_ne!(c.label(), c.name());
                let key = keys.iter().any(|(_, k)| k == c);
                assert_eq!(key, !LAYOUTS.contains(c), "{}", c.name());
                assert_eq!(crate::palette::refusal(*c, &state, ""), None);
            }
            // the way out is the first button
            assert!(bar[0][0].bar_word() == Some("done"));
        }
    }

    #[test]
    fn every_toolbar_and_menu_command_has_a_default_key() {
        let km = crate::input::Keymap::defaults();
        let bound: HashSet<&str> = km
            .bindings(crate::input::Mode::Viewer)
            .iter()
            .map(|(_, c)| c.name())
            .collect();
        for c in TOOLBAR.iter().flat_map(|g| g.iter()) {
            let key = bound.contains(c.name());
            assert_eq!(key, !VIEWS.contains(c), "{}", c.name());
        }
        // the selector's: between the picture and the folder's view
        assert!(bound.contains("toggle_grid") && bound.contains("menu_bar"));
    }

    #[test]
    fn the_go_menu_shows_the_way_out_of_a_book_with_its_key() {
        // T-189 (D-239): H-103 found alt+Up shown nowhere.
        assert_eq!(Command::LeaveBook.menu(), Some((Menu::Go, None)));
        assert_eq!(Command::LeaveBook.label(), "Leave the comic book");
        let km = crate::input::Keymap::defaults();
        assert!(km
            .bindings(crate::input::Mode::Viewer)
            .iter()
            .any(|(k, c)| *c == Command::LeaveBook && k == "alt+up"));
    }

    #[test]
    fn the_view_menu_shows_spreads_and_the_reading_order_with_their_keys() {
        // T-180, T-181 (D-241, D-242): View > Pages, each row with its default key
        let km = crate::input::Keymap::defaults();
        let binds = km.bindings(crate::input::Mode::Viewer);
        for (cmd, key) in [
            (Command::SpreadToggle, "b"),
            (Command::SpreadShift, "shift+b"),
            (Command::ReadingOrder, "alt+b"),
        ] {
            assert_eq!(
                cmd.menu(),
                Some((Menu::View, Some("Pages"))),
                "{}",
                cmd.name()
            );
            assert_ne!(cmd.label(), cmd.name(), "{} has a label", cmd.name());
            assert!(
                binds.iter().any(|(k, c)| *c == cmd && k == key),
                "{} on {key}",
                cmd.name()
            );
        }
    }

    #[test]
    fn chrome_names_round_trip_and_bars() {
        for c in Chrome::ALL {
            assert_eq!(Chrome::from_name(c.name()), Some(c));
            let cmd: Command = format!("chrome_{}", c.name()).parse().unwrap();
            assert_eq!(cmd, Command::SetChrome(c));
            assert_eq!(cmd.name(), format!("chrome_{}", c.name()));
        }
        assert_eq!(Chrome::from_name("bars"), None);
        assert!(!Chrome::Minimal.menu_bar() && !Chrome::Minimal.toolbar());
        assert!(Chrome::Menus.menu_bar() && !Chrome::Menus.toolbar());
        assert!(!Chrome::Toolbar.menu_bar() && Chrome::Toolbar.toolbar());
        assert!(Chrome::Full.menu_bar() && Chrome::Full.toolbar());
    }

    #[test]
    fn the_first_run_config_sets_the_answer_and_parses_clean() {
        let template = crate::DEFAULT_CONFIG;
        assert_eq!(template.matches(TEMPLATE_UI).count(), 1);
        for c in Chrome::ALL {
            let text = first_run_config(template, c);
            assert!(text.contains(&format!("[ui]\nchrome = \"{}\"\n", c.name())));
            let cfg = crate::config::parse(&text, "first-run");
            assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
            assert_eq!(cfg.ui_chrome, c);
        }
    }
}
