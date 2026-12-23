//! Chrome modes (T-062, D-124..D-126, D-144): what surrounds the picture, and the menu bar and
//! toolbar generated from the one command registry. Toolkit-free: an icon is a NAME here; the
//! front-end maps it to a glyph (Phosphor, D-144) or a short word.
//!
//! - `minimal`: no bars (keys, `?`, the right-click menu, [`context_items`]);
//! - `menus`: a menu bar; `toolbar`: an icon toolbar, the menu bar on F10; `full`: both.
//! - The first GUI start with no config.toml asks once and writes the config with the answer
//!   ([`first_run_config`], ds's way, D-126).

use crate::input::Command;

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
    Help,
}

impl Menu {
    pub const ALL: [Menu; 5] = [Menu::File, Menu::Edit, Menu::View, Menu::Go, Menu::Help];

    pub fn label(self) -> &'static str {
        match self {
            Menu::File => "File",
            Menu::Edit => "Edit",
            Menu::View => "View",
            Menu::Go => "Go",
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
    top(C::Shrink),
    top(C::ShrinkPrompt),
    top(C::Convert),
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
    top(C::Trash),
    top(C::DeletePermanent),
    Separator,
    top(C::MarkToggle),
    top(C::MarkClear),
    top(C::MarkRange),
    top(C::MarkInvert),
    top(C::BurstSwapMarks),
    top(C::MarkBelow),
    top(C::MarkDupesKeepSharpest),
    top(C::ToggleCullArm),
    Separator,
    top(C::WriteRotateCW),
    top(C::WriteRotateCCW),
    top(C::WriteFlipHorizontal),
    top(C::WriteFlipVertical),
    top(C::Crop),
];

const VIEW: &[Item] = &[
    top(C::ZoomIn),
    top(C::ZoomOut),
    top(C::Fit),
    sub("Scale", C::ScaleFit),
    sub("Scale", C::ScaleActual),
    sub("Scale", C::ScaleFill),
    sub("Scale", C::ScaleWidth),
    sub("Scale", C::ScaleHeight),
    top(C::RotateCW),
    top(C::RotateCCW),
    sub("Brightness and contrast", C::BrightnessUp),
    sub("Brightness and contrast", C::BrightnessDown),
    sub("Brightness and contrast", C::ContrastUp),
    sub("Brightness and contrast", C::ContrastDown),
    sub("Brightness and contrast", C::ToneReset),
    Separator,
    top(C::ToggleFullscreen),
    top(C::ToggleInfo),
    top(C::ToggleFilter),
    top(C::LutNext),
    top(C::PeakingToggle),
    top(C::Loupe),
    top(C::SortNext),
    top(C::FilterBar),
    top(C::FilterStars),
    top(C::BurstFold),
    Separator,
    top(C::ToggleGrid),
    top(C::ToggleTree),
    top(C::CompareToggle),
    top(C::CollageToggle),
    sub("Slideshow", C::ToggleSlideshow),
    sub("Slideshow", C::SlideshowSlower),
    sub("Slideshow", C::SlideshowFaster),
    sub("Slideshow", C::SlideshowShuffle),
    sub("Animation", C::TogglePlay),
    sub("Animation", C::FramePrev),
    sub("Animation", C::FrameNext),
    // T-180, T-181 (D-241, D-242): two-page spreads and the reading order, their keys beside them
    sub("Pages", C::SpreadToggle),
    sub("Pages", C::SpreadShift),
    sub("Pages", C::ReadingOrder),
    Separator,
    sub("Chrome", C::SetChrome(Chrome::Minimal)),
    sub("Chrome", C::SetChrome(Chrome::Menus)),
    sub("Chrome", C::SetChrome(Chrome::Toolbar)),
    sub("Chrome", C::SetChrome(Chrome::Full)),
];

const GO: &[Item] = &[
    top(C::Next),
    top(C::Prev),
    top(C::First),
    top(C::Last),
    // T-189 (D-239): alt+Up shown beside its row; the front-end greys it outside a book.
    top(C::LeaveBook),
];

const HELP: &[Item] = &[top(C::Help), top(C::Palette)];

/// A top menu's rows, in order. Rows sharing a submenu name are one submenu, at its first row.
pub fn items(menu: Menu) -> &'static [Item] {
    match menu {
        Menu::File => FILE,
        Menu::Edit => EDIT,
        Menu::View => VIEW,
        Menu::Go => GO,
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

/// The toolbar, left to right, in groups (a gap between groups).
pub const TOOLBAR: &[&[Command]] = &[
    &[C::Prev, C::Next],
    &[C::ZoomOut, C::ZoomIn, C::Fit, C::ToggleFullscreen],
    &[C::RotateCCW, C::RotateCW],
    &[
        C::ToggleGrid,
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
    &[C::ToggleGrid, C::ToggleTree],
    &[C::GridSmaller, C::GridLarger, C::GridNames],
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
            C::Next => "Next",
            C::Prev => "Previous",
            C::First => "First",
            C::Last => "Last",
            C::LeaveBook => "Leave the comic book",
            C::SpreadToggle => "Two-page spreads on / off",
            C::SpreadShift => "Shift the pairing by a page",
            C::ReadingOrder => "Right to left / left to right",
            C::ZoomIn => "Zoom in",
            C::ZoomOut => "Zoom out",
            C::Fit => "Fit",
            C::ScaleFit => "Fit the window",
            C::ScaleActual => "Actual size (100 %)",
            C::ScaleFill => "Fill the window",
            C::ScaleWidth => "Fit the width",
            C::ScaleHeight => "Fit the height",
            C::RotateCW => "Rotate view right",
            C::RotateCCW => "Rotate view left",
            C::BrightnessUp => "Brighter",
            C::BrightnessDown => "Darker",
            C::ContrastUp => "More contrast",
            C::ContrastDown => "Less contrast",
            C::ToneReset => "As the file is",
            C::WriteRotateCW => "Rotate the file right",
            C::WriteRotateCCW => "Rotate the file left",
            C::WriteFlipHorizontal => "Flip the file left-right",
            C::WriteFlipVertical => "Flip the file upside down",
            C::Crop => "Crop the file...",
            C::Shrink => "Export a smaller copy",
            C::ShrinkPrompt => "Export a smaller copy, size...",
            C::Convert => "Export in another format...",
            C::TogglePlay => "Play / pause",
            C::FramePrev => "Frame back",
            C::FrameNext => "Frame forward",
            C::ToggleInfo => "Information",
            C::ToggleSlideshow => "Start / stop",
            C::SlideshowSlower => "Slower",
            C::SlideshowFaster => "Faster",
            C::SlideshowShuffle => "Shuffle on / off",
            C::ToggleGrid => "Grid",
            C::ToggleTree => "Folder tree",
            C::CompareToggle => "Compare",
            C::CollageToggle => "Collage",
            C::ToggleFilter => "Pixel filter",
            C::LutNext => "Next LUT (preview)",
            C::PeakingToggle => "Focus peaking (preview)",
            C::Loupe => "Loupe",
            C::ToggleFullscreen => "Full screen",
            C::FullscreenOff => "Leave full screen",
            C::Trash => "Move to the trash",
            C::DeletePermanent => "Delete permanently",
            C::Undo => "Undo",
            C::Redo => "Redo",
            C::MarkToggle => "Mark / unmark",
            C::MarkClear => "Clear the marks",
            C::MarkRange => "Mark from the last marked to here",
            C::MarkInvert => "Invert the marks",
            C::BurstSwapMarks => "Swap the marks in this burst",
            C::MarkBelow => "Mark the less sharp ones",
            C::MarkDupesKeepSharpest => "Mark the near duplicates, keep the sharpest",
            C::SortNext => "Sort: sharpest, colour, time",
            C::FilterStars => "Filter: one more star",
            C::FilterBar => "Filter",
            C::GridLarger => "Larger cells",
            C::GridSmaller => "Smaller cells",
            C::GridNames => "Names",
            C::BurstFold => "Fold the bursts",
            C::ToggleCullArm => "Arm / disarm the cull keys",
            C::Recent => "Recent folders...",
            C::OpenWithMenu => "Open with...",
            C::VideoTools => "Video tools...",
            C::CopyImage => "Copy the picture",
            C::CopyPath => "Copy the path",
            C::Reload => "Reload",
            C::OpenFile => "Open...",
            C::OpenFolder => "Open folder...",
            C::SaveCopy => "Save a copy as...",
            C::Help => "Keys",
            C::Palette => "Command palette...",
            C::Quit => "Quit",
            C::MoveToTarget(n) | C::CopyToTarget(n) | C::OpenWith(n) | C::SetTarget(n) => {
                return format!("Target {n}");
            }
            C::SetChrome(c) => c.name(),
            C::MenuBar => "Menu bar",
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
            C::ToggleGrid => "grid-four",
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
    fn the_toolbar_has_seventeen_commands_each_with_an_icon_a_label_and_a_menu_row() {
        let all: Vec<Command> = TOOLBAR.iter().flat_map(|g| g.iter().copied()).collect();
        assert_eq!(all.len(), 17);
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
            assert!(c.icon().is_some(), "{} has no icon", c.name());
            assert_ne!(c.label(), c.name());
            assert!(keys.iter().any(|(_, k)| k == c), "{} has no key", c.name());
            assert_eq!(crate::palette::refusal(*c, &grid, ""), None);
            assert!(!crate::palette::turns_the_view(*c));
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
        for g in TOOLBAR {
            for c in *g {
                assert!(bound.contains(c.name()), "{} has no key", c.name());
            }
        }
        assert!(bound.contains("menu_bar"));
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
