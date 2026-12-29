//! How each command answers its key (T-601, D-499): no key is silent. A new command needs its line here, or nothing compiles.

use super::Command;
use crate::details::FolderView;

/// What the user sees of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// What is on screen changes; the words when it did not.
    Shown(&'static str),
    /// Something opens, closes or lights up.
    Panel,
    /// Words of its own, always.
    Words,
    /// Words about files or a question: they show whatever `[view] key_answers` says.
    File,
}

impl Command {
    pub fn answer(self) -> Answer {
        use Answer::{File, Panel, Shown, Words};
        use Command as C;
        match self {
            C::Next | C::ScrollPageDown | C::CollageRight => Shown("the last one"),
            C::Prev | C::ScrollPageUp | C::CollageLeft => Shown("the first one"),
            C::First => Shown("the first one already"),
            C::Last => Shown("the last one already"),
            C::ScrollTop => Shown("the top already"),
            C::ScrollBottom => Shown("the bottom already"),
            C::ZoomIn | C::CollageMore => Shown("the largest zoom"),
            C::ZoomOut | C::CollageFewer => Shown("the smallest zoom"),
            C::Fit => Shown("it fits already"),
            C::ScaleFit => Shown("scale: fit"),
            C::ScaleFill => Shown("scale: fill"),
            C::ScaleActual => Shown("scale: 100 %"),
            C::ScaleWidth => Shown("scale: the width"),
            C::ScaleHeight => Shown("scale: the height"),
            C::ScaleCycleNext | C::ScaleCyclePrev => Shown("scale: the same size"),
            C::RotateCW | C::RotateCCW => Shown("nothing to turn"),
            C::PanLeft | C::PanRight | C::PanUp | C::PanDown => Shown("nothing to move"),

            C::GridUp | C::GridPageUp => Shown("the top row"),
            C::GridDown | C::GridPageDown => Shown("the bottom row"),
            C::CollageUp => Shown("nothing above"),
            C::CollageDown => Shown("nothing below"),
            C::CollagePageNext => Shown("the last page"),
            C::CollagePagePrev => Shown("the first page"),

            C::CompareSwap => Shown("both panes show the same"),
            C::ComparePromote => Shown("it is the reference already"),
            C::CompareFlip => Shown("the panes have one layout here"),
            C::CompareNextPane => Shown("one pane"),

            C::TileNext | C::TilePrev => Shown("one tile"),
            C::TileLeft | C::TileMoveLeft => Shown("no tile on the left"),
            C::TileRight | C::TileMoveRight => Shown("no tile on the right"),
            C::TileUp | C::TileMoveUp => Shown("no tile above"),
            C::TileDown | C::TileMoveDown => Shown("no tile below"),
            C::TileFill => Shown("one tile, it fills the window already"),
            C::TileBig => Shown("it has the big place already"),
            C::ClipScreenNext => Shown("the last clip screen"),
            C::ClipScreenPrev => Shown("the first clip screen"),

            C::TreeUp | C::TreePageUp | C::TreeHome => Shown("the first folder"),
            C::TreeDown | C::TreePageDown | C::TreeEnd => Shown("the last folder"),
            C::TreeExpand | C::TreeToggleExpand => Shown("no folders in it"),
            C::TreeCollapse => Shown("the top folder"),
            C::TreeHop => Shown("the folder tree is off"),
            C::TreeOpen | C::TreeOpenRecursive | C::SetTarget(_) => Shown("no folder chosen"),
            C::ViewPicture => Shown("the picture already"),
            C::ViewTo(FolderView::Grid) => Shown("the grid already"),
            C::ViewTo(FolderView::Rows) => Shown("the rows already"),
            C::ViewTo(FolderView::Details) => Shown("the details already"),
            C::SetChrome(_) => Shown("these bars are on screen already"),

            C::ToggleInfo
            | C::VideoStats
            | C::CompareToggle
            | C::CompareBlink
            | C::CollageToggle
            | C::CollageOpen
            | C::TilesToggle
            | C::TileClose
            | C::ToggleGrid
            | C::ToggleTree
            | C::ToggleFullscreen
            | C::FullscreenOff
            | C::Crop
            | C::Recent
            | C::TreeNewFolder
            | C::OpenWithMenu
            | C::LeaveBook
            | C::Help
            | C::MenuBar
            | C::Palette
            | C::Settings
            | C::FilterBar
            | C::OpenFile
            | C::OpenFolder
            | C::StatsReport
            | C::VideoTools
            | C::Quit => Panel,

            C::ContrastDown
            | C::ContrastUp
            | C::BrightnessDown
            | C::BrightnessUp
            | C::ToneReset
            | C::TogglePlay
            | C::FramePrev
            | C::FrameNext
            | C::LutNext
            | C::PeakingToggle
            | C::Loupe
            | C::ToggleSlideshow
            | C::SlideshowSlower
            | C::SlideshowFaster
            | C::SlideshowShuffle
            | C::CompareLink
            | C::CompareLinkMode
            | C::ComparePin
            | C::CompareUnpin
            | C::CollageLayout
            | C::CollageLayoutTo(_)
            | C::CollageSlideshowMode
            | C::TilesLayout
            | C::TilesLayoutTo(_)
            | C::TileGrow
            | C::TileShrink
            | C::TilesPauseAll
            | C::TilesSound
            | C::TileSoundTo(_)
            | C::TilesBarTo(_)
            | C::TilesReorder
            | C::TilesFewer
            | C::TilesMore
            | C::ClipPick
            | C::ClipPickSame
            | C::GridLarger
            | C::GridSmaller
            | C::GridNames
            | C::BurstFold
            | C::MarkToggle
            | C::MarkClear
            | C::MarkRange
            | C::MarkInvert
            | C::MarkBelow
            | C::MarkDupesKeepSharpest
            | C::BurstSwapMarks
            | C::SortNext
            | C::OrderTo(_)
            | C::OrderReverse
            | C::GroupNext
            | C::GroupPrev
            | C::FilterStars
            | C::FilterTo(_)
            | C::ToggleCullArm
            | C::TreeToggleHidden
            | C::TreeToggleCounts
            | C::SpreadToggle
            | C::SpreadShift
            | C::ReadingOrder
            | C::ToggleFilter
            | C::Theme(_)
            | C::IconTo(_)
            | C::ColourManagementToggle => Words,

            C::TilesCloseAll
            | C::WriteRotateCW
            | C::WriteRotateCCW
            | C::WriteFlipHorizontal
            | C::WriteFlipVertical
            | C::Shrink
            | C::ShrinkPrompt
            | C::OptimizeMarked
            | C::StripMarked
            | C::OrientMarked
            | C::RecompressMarked
            | C::Convert
            | C::SaveCopy
            | C::CopyImage
            | C::CopyPath
            | C::Reload
            | C::OpenWith(_)
            | C::Trash
            | C::DeletePermanent
            | C::Undo
            | C::Redo
            | C::MoveToTarget(_)
            | C::CopyToTarget(_)
            | C::RenameMarked
            | C::DateFoldersMarked => File,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_for_what_did_not_change_are_short_and_plain() {
        for c in Command::all() {
            if let Answer::Shown(w) = c.answer() {
                assert!(
                    w.is_ascii() && (5..=40).contains(&w.len()),
                    "{}: {w:?}",
                    c.name()
                );
                assert!(!w.ends_with('.') && !w.contains(" ..."), "{w:?}");
            }
        }
    }

    #[test]
    fn what_was_done_to_a_file_is_always_said() {
        // whatever takes or writes a file is `File`, so `key_answers = false` never hides it
        for c in Command::all() {
            if ["edit the file", "export copies"].contains(&c.group()) || c.destroys() {
                assert!(
                    matches!(c.answer(), Answer::File | Answer::Panel),
                    "{}",
                    c.name()
                );
            }
        }
    }
}
