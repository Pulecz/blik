//! The command palette's logic (T-332, DESIGN 36, D-330 .. D-333): its rows (every command with its
//! phrase, config id and keys), the word-prefix match (D-332), the order the rows are shown in, the
//! digits rule (go to picture N), and the one refusal function that both the palette and `execute`
//! read, so a dimmed row and a refused key can never disagree (D-333).

use crate::input::{Command, Mode, OrderPick};

/// At most this many commands run through the palette come first on an empty line (DESIGN 36.4).
pub const RECENT: usize = 5;

/// One row: a command, its phrase, its config id, and its keys in the mode the palette opened in
/// (empty when none is bound there).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub cmd: Command,
    pub phrase: &'static str,
    pub id: &'static str,
    pub keys: String,
    /// The lower-cased words of the phrase, of what it was before and of the id, for the match.
    words: Vec<String>,
}

impl Row {
    pub fn new(cmd: Command, keys: String) -> Row {
        let phrase = cmd.phrase();
        let id = cmd.name();
        let mut words = words_of(phrase);
        words.extend(words_of(id));
        words.extend(words_of(crate::names::before_command(id)));
        Row {
            cmd,
            phrase,
            id,
            keys,
            words,
        }
    }
}

/// Every command's row, in `?`'s group order (`Command::GROUPS`), each group in `Command::all`'s
/// order; `keys` gives a command's keys for the mode the palette opened in.
pub fn rows(keys: impl Fn(Command) -> String) -> Vec<Row> {
    let all = Command::all();
    let mut rows = Vec::with_capacity(all.len());
    for group in Command::GROUPS {
        for &cmd in all.iter().filter(|c| c.group() == group) {
            rows.push(Row::new(cmd, keys(cmd)));
        }
    }
    rows
}

/// The words of a text: its runs of ASCII letters and digits, lower-cased (`order: sharpest first`
/// -> order, sharpest, first; `rotate_cw` -> rotate, cw).
fn words_of(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// D-332: every word of the query starts a word of the row's phrase or config id, in any order,
/// case ignored. An empty query matches every row.
pub fn matches(query: &str, row: &Row) -> bool {
    words_of(query)
        .iter()
        .all(|q| row.words.iter().any(|w| w.starts_with(q.as_str())))
}

/// The owner's own themes (T-494) a query matches, as indices into `names`: every word of the query
/// starts `theme` or a word of the name. An empty query matches all.
pub fn theme_hits(query: &str, names: &[String]) -> Vec<usize> {
    let asked = words_of(query);
    let hit = |name: &String| {
        let words = words_of(name);
        asked.iter().all(|q| {
            "theme".starts_with(q.as_str()) || words.iter().any(|w| w.starts_with(q.as_str()))
        })
    };
    (0..names.len()).filter(|&i| hit(&names[i])).collect()
}

/// A query of digits only (spaces around them allowed): go to picture N, or page N in a book.
/// `None` for anything else, and for 0.
pub fn number(query: &str) -> Option<usize> {
    let q = query.trim();
    if q.is_empty() || !q.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    q.parse().ok().filter(|n| *n >= 1)
}

/// The file rows shown at most (T-336, R7); past them one "+ N more" line.
pub const FILES_SHOWN: usize = 50;

/// The file names a query matches (T-336): the shown ones as indices into the names, and how many
/// match in all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileHits {
    pub shown: Vec<usize>,
    pub total: usize,
}

/// Each name lowercased once, for [`file_hits`]; done where the match runs, off the window thread.
pub fn lower_names(names: &[String]) -> Vec<String> {
    names.iter().map(|n| n.to_lowercase()).collect()
}

/// T-336 (R7, D-347): the names holding `query`, case-insensitive (Unicode lowercase), the names
/// that start with it first, each group in list order; at most `cap` shown, `total` counts all.
/// `lower` is [`lower_names`]'s output. An empty query matches nothing (the list has its own keys).
pub fn file_hits(query: &str, lower: &[String], cap: usize) -> FileHits {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return FileHits::default();
    }
    let mut prefix = Vec::new();
    let mut inside = Vec::new();
    let mut total = 0;
    for (i, name) in lower.iter().enumerate() {
        if name.starts_with(&q) {
            total += 1;
            if prefix.len() < cap {
                prefix.push(i);
            }
        } else if name.contains(&q) {
            total += 1;
            if inside.len() < cap {
                inside.push(i);
            }
        }
    }
    prefix.extend(inside);
    prefix.truncate(cap);
    FileHits {
        shown: prefix,
        total,
    }
}

/// The rows to show for `query`, as indices into `rows`:
/// - an empty query: the `recent` commands first (newest first, at most [`RECENT`]), then every
///   other row in the list's order;
/// - else the matching rows, a row whose config id is the whole query first, then the list's order;
/// - in both, the rows that cannot act now (`blocked`) after all the others, in the same order
///   (D-333).
pub fn order(
    query: &str,
    rows: &[Row],
    recent: &[Command],
    blocked: &dyn Fn(Command) -> bool,
) -> Vec<usize> {
    let mut picked: Vec<usize> = Vec::new();
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        for cmd in recent.iter().take(RECENT) {
            if let Some(i) = rows.iter().position(|r| r.cmd == *cmd) {
                if !picked.contains(&i) {
                    picked.push(i);
                }
            }
        }
        picked.extend(
            (0..rows.len()).filter(|i| !recent.iter().take(RECENT).any(|c| *c == rows[*i].cmd)),
        );
    } else {
        picked.extend((0..rows.len()).filter(|&i| rows[i].id == q));
        picked.extend((0..rows.len()).filter(|&i| rows[i].id != q && matches(&q, &rows[i])));
    }
    let (open, shut): (Vec<usize>, Vec<usize>) =
        picked.into_iter().partition(|&i| !blocked(rows[i].cmd));
    open.into_iter().chain(shut).collect()
}

/// What the window shows, for [`refusal`]: one field per guard `execute` keeps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State {
    /// The window is a view tile (T-208): no tree there.
    pub view_tile: bool,
    pub compare: bool,
    pub collage: bool,
    /// The video tiles are open in this window.
    pub tiles: bool,
    /// The clip compare's screens are up (D-265).
    pub clip_screens: bool,
    pub grid: bool,
    /// The folder is the details list (T-613).
    pub details: bool,
    /// The current item is a page inside a comic archive (view-only, T-086).
    pub page: bool,
    /// A comic book opened from a folder's list, so alt+up has a list to go back to (T-189).
    pub book_return: bool,
    /// The current item is a comic book in a folder's list (T-182).
    pub book: bool,
    /// Two pages show as a spread (T-180).
    pub spread: bool,
    /// The current file is a video.
    pub video: bool,
    /// shift+o's time order is on (T-328's groups).
    pub time_order: bool,
    /// The build plays videos (cargo feature `video`).
    pub videos: bool,
    /// shift+o's sharpest first can run: a `wasm` build with the assess plugin on.
    pub sharp: bool,
    /// shift+o's by colour can run: the colours plugin on as well.
    pub colours: bool,
}

/// Why `cmd` cannot act in `s`, as the line `execute` shows ("crop: close compare first (d)"), or
/// `None` when it can. `book` names the comic book for its line. One place for both the palette's
/// dimmed rows and `execute`'s refusals (D-333).
pub fn refusal(cmd: Command, s: &State, book: &str) -> Option<String> {
    use Command::*;
    let id = cmd.name();
    let edit = matches!(
        cmd,
        WriteRotateCW | WriteRotateCCW | WriteFlipHorizontal | WriteFlipVertical | Crop
    );
    let export = matches!(
        cmd,
        Shrink
            | ShrinkPrompt
            | Convert
            | VideoTools
            | OptimizeMarked
            | StripMarked
            | OrientMarked
            | RecompressMarked
    );
    let cull = matches!(
        cmd,
        Trash | DeletePermanent | MoveToTarget(_) | CopyToTarget(_)
    );
    // the guards `execute` had, in its order
    if s.view_tile && matches!(cmd, ToggleTree | TreeHop | Recent) {
        return Some(format!("{id}: no tree in a view tile"));
    }
    if s.view_tile && cmd == Settings {
        return Some(format!("{id}: the whole window has them, not one tile"));
    }
    if cmd == Loupe && (s.compare || s.collage || s.spread || s.grid || s.video) {
        return Some(format!("{id}: only on one picture"));
    }
    let tone = matches!(
        cmd,
        ContrastDown | ContrastUp | BrightnessDown | BrightnessUp | ToneReset
    );
    if tone && (s.grid || s.collage) {
        return Some(format!("{id}: only on a picture, a video or in compare"));
    }
    if s.grid && turns_the_view(cmd) {
        return Some(format!("{id}: only in the picture view"));
    }
    // the collage's own toggle said the same before the guard moved here
    if s.compare
        && matches!(
            cmd,
            Crop | ToggleSlideshow
                | ToggleGrid
                | ViewPicture
                | ViewTo(_)
                | OpenFile
                | OpenFolder
                | CollageToggle
        )
    {
        return Some(format!("{id}: close compare first (d)"));
    }
    if s.collage
        && (cull
            || edit
            || matches!(
                cmd,
                CompareToggle | ToggleGrid | ViewPicture | ViewTo(_) | OpenFile | OpenFolder
            ))
    {
        return Some(format!("{id}: not in the collage - close it first (w)"));
    }
    if s.page && (cull || edit || export) {
        return Some(format!("{id}: {}", crate::archive::VIEW_ONLY));
    }
    if s.spread
        && (cull
            || edit
            || export
            || matches!(cmd, OpenWithMenu | OpenWith(_) | CopyImage | SaveCopy))
    {
        return Some(format!("{id}: not on double pages - b turns them off"));
    }
    if s.book && (edit || export || matches!(cmd, CopyImage | SaveCopy)) {
        return Some(format!("{id}: {book} is a comic book, not a picture"));
    }
    if cmd == TilesToggle && !s.tiles && (s.compare || s.collage) {
        return Some(format!(
            "{id}: close the compare view (d) or the collage (w) first"
        ));
    }
    let video_need = matches!(need(cmd), Need::Tiles | Need::ClipScreens | Need::Video);
    if (video_need || matches!(cmd, TileSoundTo(_) | TilesBarTo(_))) && !s.videos {
        return Some(format!("{id}: this build plays no videos"));
    }
    match cmd {
        GridNames if s.grid && s.details => {
            return Some(format!("{id}: the details show every name already"));
        }
        BurstFold | BurstSwapMarks if s.grid && s.details => {
            return Some(format!(
                "{id}: the details have a line for every file, the grid and the rows group bursts"
            ));
        }
        OrderTo(OrderPick::Sharpest) if !s.sharp => {
            return Some(format!(
                "{id}: needs the assess plugin ([plugins] wasm, assess)"
            ));
        }
        OrderTo(OrderPick::Colour) if !s.colours => {
            return Some(format!(
                "{id}: needs the colours plugin ([plugins] wasm, colours)"
            ));
        }
        _ => {}
    }
    // a command of a mode that is not open, in the words its own handler used
    match need(cmd) {
        Need::Any => None,
        Need::Compare if !s.compare => Some(format!("{id}: compare is closed (d opens it)")),
        Need::Collage if !s.collage => Some(format!("{id}: the collage is closed (w opens it)")),
        Need::Tiles if !s.tiles => Some(format!(
            "{id}: the video tiles are closed (shift+w opens them)"
        )),
        Need::ClipScreens if !s.clip_screens => Some(format!(
            "{id}: clip screens: none open (blik --clip-screens FILE)"
        )),
        Need::Grid if !s.grid => Some(format!("{id}: only in the grid")),
        Need::Book if !s.book_return => Some(format!("{id}: not inside a comic book")),
        Need::Video if !s.video => Some(format!("{id}: only on a video")),
        Need::TimeOrder if !s.time_order => Some(format!(
            "{id}: only when sorted by date taken (shift+o until \"sorted by date taken\")"
        )),
        _ => None,
    }
}

/// Whether `cmd` can do something in `mode`, at one time or another: what the settings window has a line for there. The tree
/// and the tiles have their own commands and blik's; what else is given a key there stands there all the same.
pub fn acts_in(cmd: Command, mode: Mode, videos: bool) -> bool {
    let any = State {
        videos,
        sharp: true,
        colours: true,
        time_order: true,
        book_return: true,
        ..State::default()
    };
    let group = cmd.group();
    let tree = group == "Folders" && cmd.name().starts_with("tree_") && cmd != Command::TreeHop;
    let state = match mode {
        Mode::Tree if group != "Folders" && group != "General" => return false,
        Mode::Tiles if group != "Video tiles" && group != "General" => return false,
        Mode::Tree | Mode::Viewer => any,
        Mode::Grid => State { grid: true, ..any },
        Mode::Compare => State {
            compare: true,
            clip_screens: videos,
            ..any
        },
        Mode::Collage => State {
            collage: true,
            ..any
        },
        Mode::Video => State { video: true, ..any },
        Mode::Tiles => State { tiles: true, ..any },
    };
    let grid = matches!(
        cmd,
        Command::GridUp | Command::GridDown | Command::GridPageUp | Command::GridPageDown
    );
    let tiles = matches!(cmd, Command::TileSoundTo(_) | Command::TilesBarTo(_));
    (!tree || mode == Mode::Tree)
        && (!grid || mode == Mode::Grid)
        && (!tiles || mode == Mode::Tiles)
        && (videos || group != "Video tiles")
        && refusal(cmd, &state, "").is_none()
}

/// Whether `cmd` changes only how the shown picture is seen, its zoom or its turn: in the grid nobody sees it, and
/// the change would wait there for the next look (T-514).
pub fn turns_the_view(cmd: Command) -> bool {
    use Command::*;
    matches!(
        cmd,
        ZoomIn
            | ZoomOut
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
    )
}

/// What a command needs open to act at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Need {
    Any,
    Compare,
    Collage,
    Tiles,
    ClipScreens,
    Grid,
    Book,
    Video,
    TimeOrder,
}

/// Every command's need, written out (no wildcard): a new command is placed here before it builds.
fn need(cmd: Command) -> Need {
    use Command::*;
    match cmd {
        CompareSwap | ComparePromote | CompareBlink | CompareFlip | CompareLink
        | CompareLinkMode | ComparePin | CompareUnpin | CompareNextPane => Need::Compare,
        CollageLayout | CollageMore | CollageFewer | CollageLeft | CollageRight | CollageUp
        | CollageDown | CollagePageNext | CollagePagePrev | CollageSlideshowMode | CollageOpen
        | CollageLayoutTo(_) => Need::Collage,
        TileNext | TilePrev | TileLeft | TileRight | TileUp | TileDown | TileFill | TileClose
        | TilesLayout | TileBig | TileMoveLeft | TileMoveRight | TileMoveUp | TileMoveDown
        | TileGrow | TileShrink | TilesPauseAll | TilesSound | TilesReorder | TilesFewer
        | TilesMore | TilesCloseAll | TilesLayoutTo(_) => Need::Tiles,
        ClipScreenNext | ClipScreenPrev | ClipPick | ClipPickSame => Need::ClipScreens,
        // the grid's other moves step the cursor by the grid's rows in any view
        GridLarger | GridSmaller | GridNames | BurstFold => Need::Grid,
        LeaveBook => Need::Book,
        VideoStats => Need::Video,
        GroupNext | GroupPrev => Need::TimeOrder,
        Next
        | Prev
        | First
        | Last
        | ScrollPageDown
        | ScrollPageUp
        | ScrollTop
        | ScrollBottom
        | GridUp
        | GridDown
        | GridPageUp
        | GridPageDown
        | TreeUp
        | TreeDown
        | TreePageUp
        | TreePageDown
        | TreeHome
        | TreeEnd
        | TreeExpand
        | TreeCollapse
        | TreeToggleExpand
        | TreeOpen
        | TreeOpenRecursive
        | TreeNewFolder
        | TreeToggleHidden
        | TreeToggleCounts
        | SetTarget(_)
        | ZoomIn
        | ZoomOut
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
        | ContrastDown
        | ContrastUp
        | BrightnessDown
        | BrightnessUp
        | ToneReset
        | WriteRotateCW
        | WriteRotateCCW
        | WriteFlipHorizontal
        | WriteFlipVertical
        | Shrink
        | ShrinkPrompt
        | OptimizeMarked
        | StripMarked
        | OrientMarked
        | RecompressMarked
        | Convert
        | VideoTools
        | Crop
        | TogglePlay
        | FramePrev
        | FrameNext
        | ToggleInfo
        | LutNext
        | PeakingToggle
        | Loupe
        | ToggleSlideshow
        | SlideshowSlower
        | SlideshowFaster
        | SlideshowShuffle
        | CompareToggle
        | CollageToggle
        | TilesToggle
        | ToggleGrid
        | ViewPicture
        | ViewTo(_)
        | PanLeft
        | PanRight
        | PanUp
        | PanDown
        | Trash
        | DeletePermanent
        | Undo
        | Redo
        | MarkToggle
        | MarkClear
        | MarkRange
        | MarkInvert
        | BurstSwapMarks
        | SortNext
        | MarkBelow
        | MarkDupesKeepSharpest
        | FilterBar
        | FilterStars
        | RenameMarked
        | DateFoldersMarked
        | ToggleCullArm
        | MoveToTarget(_)
        | CopyToTarget(_)
        | ToggleTree
        | TreeHop
        | Recent
        | SpreadToggle
        | SpreadShift
        | ReadingOrder
        | ToggleFilter
        | ToggleFullscreen
        | FullscreenOff
        | CopyImage
        | CopyPath
        | Reload
        | OpenWithMenu
        | OpenWith(_)
        | Help
        | MenuBar
        | OpenFile
        | OpenFolder
        | SaveCopy
        | Palette
        | Settings
        | OrderTo(_)
        | OrderReverse
        | FilterTo(_)
        | Theme(_)
        | IconTo(_)
        | ColourManagementToggle
        | StatsReport
        | TileSoundTo(_)
        | TilesBarTo(_)
        | SetChrome(_)
        | Quit => Need::Any,
    }
}

/// The picks' order words, for a front-end's plate ("order: by time").
pub fn order_pick_name(o: OrderPick) -> &'static str {
    match o {
        OrderPick::List => "list",
        OrderPick::Name => "name",
        OrderPick::Type => "type",
        OrderPick::Pixels => "pixels",
        OrderPick::Size => "size",
        OrderPick::Time => "time",
        OrderPick::Rating => "rating",
        OrderPick::Sharpest => "sharpest",
        OrderPick::Colour => "colour",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_match_by_substring_prefix_hits_first_capped() {
        let names: Vec<String> = [
            "x-Zeb.png",
            "IMG_0001.JPG",
            "zebra.jpg",
            "Pruhovana ZEBRA.webp",
            "cat.png",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let lower = lower_names(&names);
        // case-insensitive; zebra.jpg starts with it, so it comes before the two earlier names
        let hits = file_hits("ZEB", &lower, FILES_SHOWN);
        assert_eq!(hits.shown, vec![2, 0, 3]);
        assert_eq!(hits.total, 3);
        assert_eq!(file_hits("img_", &lower, FILES_SHOWN).shown, vec![1]);
        assert_eq!(
            file_hits("  cat ", &lower, FILES_SHOWN).shown,
            vec![4],
            "trimmed"
        );
        assert_eq!(file_hits("", &lower, FILES_SHOWN), FileHits::default());
        assert_eq!(file_hits("dog", &lower, FILES_SHOWN), FileHits::default());
        // a non-ASCII name lowercases as Unicode does
        let czech = lower_names(&["ZELVA-Cerna.png".to_string(), "Zluta-ZLUTA.png".to_string()]);
        assert_eq!(file_hits("zluta", &czech, 5).shown, vec![1]);
        let accent = lower_names(&["\u{17d}ELVA.png".to_string()]);
        assert_eq!(file_hits("\u{17e}elva", &accent, 5).shown, vec![0]);
    }

    #[test]
    fn file_hits_cap_the_shown_and_count_them_all() {
        // 60 prefix hits and 10 inside: 50 shown, all prefix hits, 70 counted
        let mut names: Vec<String> = (0..10).map(|i| format!("old-beach-{i}.png")).collect();
        names.extend((0..60).map(|i| format!("beach-{i:02}.png")));
        let lower = lower_names(&names);
        let hits = file_hits("beach", &lower, FILES_SHOWN);
        assert_eq!(hits.total, 70);
        assert_eq!(hits.shown.len(), FILES_SHOWN);
        assert_eq!(hits.shown[0], 10, "the first prefix hit leads");
        assert!(
            hits.shown.iter().all(|&i| i >= 10),
            "no inside hit while prefix hits fill the cap"
        );
        // under the cap the inside hit follows: beach-00 .. 09 start with it, old-beach-0 holds it
        let few = file_hits("beach-0", &lower, FILES_SHOWN);
        assert_eq!(few.total, 11);
        let mut want: Vec<usize> = (10..20).collect();
        want.push(0);
        assert_eq!(few.shown, want);
        // none a prefix: list order, old-beach-5 before beach-50 .. 59
        let inside = file_hits("each-5", &lower, FILES_SHOWN);
        assert_eq!(inside.total, 11);
        let mut want = vec![5];
        want.extend(60..70);
        assert_eq!(inside.shown, want);
        let mixed = file_hits("b", &lower, 12);
        assert_eq!(mixed.shown.len(), 12);
        assert_eq!(mixed.total, 70);
    }
    use crate::input::ThemePick;

    fn plain_rows() -> Vec<Row> {
        rows(|_| String::new())
    }

    fn ids(rows: &[Row], picked: &[usize]) -> Vec<&'static str> {
        picked.iter().map(|&i| rows[i].id).collect()
    }

    #[test]
    fn every_command_has_one_row_in_the_group_order() {
        let rows = plain_rows();
        let all = Command::all();
        assert_eq!(rows.len(), all.len());
        for c in &all {
            assert_eq!(
                rows.iter().filter(|r| r.cmd == *c).count(),
                1,
                "{}",
                c.name()
            );
        }
        // the groups come in `?`'s order, each once
        let mut seen: Vec<&str> = Vec::new();
        for r in &rows {
            let g = r.cmd.group();
            if seen.last() != Some(&g) {
                assert!(!seen.contains(&g), "{g} split");
                seen.push(g);
            }
        }
        let want: Vec<&str> = Command::GROUPS.to_vec();
        assert_eq!(seen, want);
        assert!(rows.len() >= 190, "{} rows", rows.len());
    }

    #[test]
    fn own_themes_match_by_theme_and_by_name() {
        let names = ["night-blue".to_string(), "warm".to_string()];
        assert_eq!(theme_hits("", &names), [0, 1]);
        assert_eq!(theme_hits("the", &names), [0, 1]);
        assert_eq!(theme_hits("theme blue", &names), [0]);
        assert_eq!(theme_hits("WA", &names), [1]);
        assert_eq!(theme_hits("dark", &names), Vec::<usize>::new());
    }

    #[test]
    fn word_prefixes_match_in_any_order_case_ignored() {
        let rows = plain_rows();
        let row = |id: &str| rows.iter().find(|r| r.id == id).unwrap();
        // DESIGN 36.5's example: `so sh` finds "Sort by sharpness"; shift+o's command by what it was called before,
        // "order: list, sharpest, ..."
        assert!(matches("so sh", row("order_sharpest")));
        assert!(matches("so sh", row("sort_next")));
        assert!(!matches("so sh", row("order_time")));
        assert!(matches("SHARP ord", row("order_sharpest")));
        assert!(matches("rot", row("rotate_cw")));
        assert!(matches("rot", row("write_rotate_ccw")));
        assert!(
            !matches("fscr", row("toggle_fullscreen")),
            "no subsequence match (D-332)"
        );
        assert!(matches("full", row("toggle_fullscreen")));
        assert!(matches("", row("quit")));
        // the id's words count: `cw` is a word of rotate_cw
        assert!(matches("cw", row("rotate_cw")));
        assert!(!matches("otate", row("rotate_cw")), "a word's start only");
    }

    #[test]
    fn a_whole_id_comes_first_then_the_list_order() {
        let rows = plain_rows();
        let none = |_: Command| false;
        let got = ids(&rows, &order("fit", &rows, &[], &none));
        assert_eq!(got[0], "fit");
        assert!(got.contains(&"scale_fit"));
        // `rot` lists every rotate, in the list's order
        let got = ids(&rows, &order("rot", &rows, &[], &none));
        let pos = |id: &str| got.iter().position(|g| *g == id).unwrap();
        assert!(pos("rotate_cw") < pos("rotate_ccw"));
        assert!(got.iter().all(|id| rows
            .iter()
            .find(|r| r.id == *id)
            .unwrap()
            .words
            .iter()
            .any(|w| w.starts_with("rot"))));
    }

    #[test]
    fn an_empty_line_shows_the_recent_first_then_everything() {
        let rows = plain_rows();
        let none = |_: Command| false;
        let recent = [Command::Quit, Command::ZoomIn, Command::Quit];
        let got = order("", &rows, &recent, &none);
        assert_eq!(got.len(), rows.len(), "every row once");
        assert_eq!(ids(&rows, &got[..2]), vec!["quit", "zoom_in"]);
        // at most RECENT of them
        let many: Vec<Command> = Command::all().into_iter().rev().take(9).collect();
        let got = order("", &rows, &many, &none);
        assert_eq!(rows[got[RECENT]].cmd, rows[0].cmd);
    }

    #[test]
    fn blocked_rows_go_last_in_their_order() {
        let rows = plain_rows();
        let blocked = |c: Command| c.group() == "Compare";
        let got = order("", &rows, &[], &blocked);
        let first_blocked = got.iter().position(|&i| blocked(rows[i].cmd)).unwrap();
        assert!(got[first_blocked..].iter().all(|&i| blocked(rows[i].cmd)));
        let tail: Vec<&str> = ids(&rows, &got[first_blocked..]);
        assert_eq!(tail[0], "compare");
    }

    #[test]
    fn digits_alone_go_to_a_picture() {
        assert_eq!(number("12"), Some(12));
        assert_eq!(number(" 3 "), Some(3));
        assert_eq!(number("0"), None);
        assert_eq!(number("1a"), None);
        assert_eq!(number(""), None);
        assert_eq!(number("99999999999999999999999"), None);
    }

    #[test]
    fn every_command_in_every_state_acts_or_gives_its_reason() {
        let states = [
            State::default(),
            State {
                grid: true,
                ..State::default()
            },
            State {
                compare: true,
                ..State::default()
            },
            State {
                collage: true,
                ..State::default()
            },
            State {
                tiles: true,
                ..State::default()
            },
            State {
                tiles: true,
                clip_screens: true,
                ..State::default()
            },
            State {
                video: true,
                ..State::default()
            },
            State {
                page: true,
                ..State::default()
            },
            State {
                book: true,
                ..State::default()
            },
            State {
                spread: true,
                page: true,
                ..State::default()
            },
            State {
                view_tile: true,
                ..State::default()
            },
            State {
                time_order: true,
                book_return: true,
                ..State::default()
            },
        ];
        for s in states {
            // each state as a build with and without videos and plugins
            let full = State {
                videos: true,
                sharp: true,
                colours: true,
                ..s
            };
            let mut acts = 0;
            for cmd in Command::all() {
                match refusal(cmd, &full, "book.cbz") {
                    Some(why) => assert!(why.starts_with(&format!("{}: ", cmd.name())), "{why}"),
                    None => acts += 1,
                }
            }
            assert!(acts > 100, "{acts} commands act in {full:?}");
            for cmd in Command::all() {
                if let Some(why) = refusal(cmd, &s, "book.cbz") {
                    assert!(why.starts_with(&format!("{}: ", cmd.name())), "{why}");
                    assert!(why.len() > cmd.name().len() + 4, "{why}");
                }
            }
        }
    }

    /// T-632: the settings window has a line for each command somewhere, and for each only where it does something.
    #[test]
    fn every_command_has_a_place_for_its_key() {
        for cmd in Command::all() {
            let there = |m: &&Mode| acts_in(cmd, **m, true);
            let n = Mode::ALL.iter().filter(there).count();
            assert!(n > 0, "{}", cmd.name());
        }
        let only = |cmd, mode| {
            let all = Mode::ALL.iter().filter(|m| acts_in(cmd, **m, true));
            assert_eq!(all.collect::<Vec<_>>(), [&mode], "{}", cmd.name());
        };
        only(Command::TreeUp, Mode::Tree);
        only(Command::TileNext, Mode::Tiles);
        only(Command::GridLarger, Mode::Grid);
        only(Command::CompareSwap, Mode::Compare);
        only(Command::CollageMore, Mode::Collage);
        only(Command::VideoStats, Mode::Video);
        for mode in Mode::ALL {
            assert!(acts_in(Command::Quit, mode, true), "{}", mode.name());
        }
        assert!(!acts_in(Command::ZoomIn, Mode::Grid, true));
        assert!(!acts_in(Command::TilesToggle, Mode::Viewer, false));
    }

    #[test]
    fn the_guards_execute_had_say_what_they_said() {
        let compare = State {
            compare: true,
            ..State::default()
        };
        assert_eq!(
            refusal(Command::Crop, &compare, "").as_deref(),
            Some("crop: close compare first (d)")
        );
        let collage = State {
            collage: true,
            ..State::default()
        };
        assert_eq!(
            refusal(Command::Trash, &collage, "").as_deref(),
            Some("trash: not in the collage - close it first (w)")
        );
        let book = State {
            book: true,
            ..State::default()
        };
        assert_eq!(
            refusal(Command::Crop, &book, "b.cbz").as_deref(),
            Some("crop: b.cbz is a comic book, not a picture")
        );
        // a book in a list is culled like a file
        assert_eq!(refusal(Command::Trash, &book, "b.cbz"), None);
        let tile = State {
            view_tile: true,
            ..State::default()
        };
        assert_eq!(
            refusal(Command::ToggleTree, &tile, "").as_deref(),
            Some("toggle_tree: no tree in a view tile")
        );
        // the modes' own words
        let none = State {
            videos: true,
            ..State::default()
        };
        assert_eq!(
            refusal(Command::CompareSwap, &none, "").as_deref(),
            Some("compare_swap: compare is closed (d opens it)")
        );
        assert_eq!(
            refusal(Command::CollageMore, &none, "").as_deref(),
            Some("collage_more: the collage is closed (w opens it)")
        );
        assert_eq!(
            refusal(Command::TileNext, &none, "").as_deref(),
            Some("tile_next: the video tiles are closed (shift+w opens them)")
        );
        // the grid's moves step the cursor anywhere; its cell size is the grid's own
        assert_eq!(refusal(Command::GridDown, &none, ""), None);
        assert_eq!(
            refusal(Command::GridLarger, &none, "").as_deref(),
            Some("grid_larger: only in the grid")
        );
        let grid = State { grid: true, ..none };
        assert_eq!(refusal(Command::GridLarger, &grid, ""), None);
        // the hidden picture's zoom and turn stay as they are; a turn written into the file is no view
        for c in [Command::ZoomIn, Command::Fit, Command::RotateCW] {
            assert_eq!(refusal(c, &none, ""), None);
            let line = refusal(c, &grid, "").unwrap();
            assert_eq!(line, format!("{}: only in the picture view", c.name()));
        }
        assert_eq!(refusal(Command::WriteRotateCW, &grid, ""), None);
        // ipc-test's book: case waits for this line (T-189)
        assert_eq!(
            refusal(Command::LeaveBook, &none, "").as_deref(),
            Some("leave_book: not inside a comic book")
        );
        assert_eq!(
            refusal(Command::VideoStats, &none, "").as_deref(),
            Some("video_stats: only on a video")
        );
        assert_eq!(
            refusal(
                Command::CollageToggle,
                &State {
                    compare: true,
                    ..none
                },
                ""
            )
            .as_deref(),
            Some("collage: close compare first (d)")
        );
        assert_eq!(
            refusal(
                Command::TilesToggle,
                &State {
                    collage: true,
                    ..none
                },
                ""
            )
            .as_deref(),
            Some("tiles: close the compare view (d) or the collage (w) first")
        );
        assert_eq!(
            refusal(Command::TileNext, &State::default(), "").as_deref(),
            Some("tile_next: this build plays no videos")
        );
        // T-340: the tiles' sound by name needs no tiles open, only a build that plays videos
        let sound = Command::TileSoundTo(crate::config::TileSound::All);
        assert_eq!(
            refusal(sound, &State::default(), "").as_deref(),
            Some("tile_sound_all: this build plays no videos")
        );
        let videos = State {
            videos: true,
            ..State::default()
        };
        assert_eq!(refusal(sound, &videos, ""), None);
        assert_eq!(
            refusal(Command::ColourManagementToggle, &State::default(), ""),
            None
        );
        assert_eq!(
            refusal(Command::OrderTo(OrderPick::Sharpest), &none, "").as_deref(),
            Some("order_sharpest: needs the assess plugin ([plugins] wasm, assess)")
        );
        assert_eq!(
            refusal(
                Command::OrderTo(OrderPick::Colour),
                &State {
                    sharp: true,
                    ..none
                },
                ""
            )
            .as_deref(),
            Some("order_colour: needs the colours plugin ([plugins] wasm, colours)")
        );
        assert!(refusal(Command::GroupNext, &none, "").is_some());
        assert_eq!(
            refusal(
                Command::GroupNext,
                &State {
                    time_order: true,
                    ..none
                },
                ""
            ),
            None
        );
        // the picks act anywhere
        for c in [
            Command::Theme(ThemePick::Black),
            Command::OrderTo(OrderPick::Time),
            Command::Palette,
        ] {
            assert_eq!(refusal(c, &none, ""), None, "{}", c.name());
        }
    }
}
