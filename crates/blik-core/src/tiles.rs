//! Video tiles (T-161, D-226, DESIGN 25): how many tiles open and which files each one plays. Each
//! tile is its own mpv with its own list; the window lays them out with the collage's functions
//! (`collage::layout`). Toolkit-agnostic and pure, for the table tests.

/// The most tiles one window opens (T-416, D-389): the media library organizer's own count per layout
/// runs 1 to 99 (its handoff of 2026-12-09; 12 on the owner's 3440x1440), so its 10th and later
/// `--tile-into` helpers join the window, where a cap of 9 opened a second window. No resource sets
/// it: each tile is its own core, socket and texture, and how many stay smooth is a measure
/// (T-417), never a refusal. The clip screens keep 9 (`clip_screens::MOST`). One resource does
/// bound it: the process's open files (`files_room`, D-393).
pub const MOST: usize = 99;

/// The files one video tile's libmpv core holds open, about (T-417, D-393: testpc 2026-12-18, the
/// tiles window at 85, 165 and 277 open files with 4, 9 and 16 H.264 tiles on VA-API: 16 a tile, 21
/// for the window besides).
pub const FILES_PER_TILE: u64 = 16;

/// Whether a process with `in_use` open files of `limit` (its soft RLIMIT_NOFILE) takes one more
/// tile, two tiles' worth kept free for what a tile opens on its way in (T-417, D-393). The tile
/// past the limit took the whole tiles window down (`XIO: fatal IO error 24 (Too many open
/// files)`), every tile with it; refused here, the helper prints the line and the window plays on.
pub fn files_room(in_use: u64, limit: u64) -> Result<(), String> {
    if in_use.saturating_add(2 * FILES_PER_TILE) > limit {
        return Err(format!(
            "blik-tile-open: no room for another tile: {in_use} of {limit} open files in use, a tile takes about {FILES_PER_TILE}"
        ));
    }
    Ok(())
}

/// `[video] tiles` when the config does not say.
pub const DEFAULT_TILES: usize = 6;

/// Where a controller's button sits (DESIGN 40.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonPlace {
    /// The tiles window's bar, at its far end.
    Bar,
    /// Each tile's button row (the window's socket: every tile with a socket of its own; a tile's
    /// socket: that tile only).
    Tile,
    /// A tile's row, only while the tile shows a video (D-373: the controller's marker, watch
    /// later).
    TileVideo,
    /// A tile's row, only while the tile shows a picture (D-373).
    TilePicture,
}

impl ButtonPlace {
    /// Its word on the socket.
    pub fn name(self) -> &'static str {
        match self {
            ButtonPlace::Bar => "bar",
            ButtonPlace::Tile => "tile",
            ButtonPlace::TileVideo => "tile-video",
            ButtonPlace::TilePicture => "tile-picture",
        }
    }

    /// Whether a tile showing a video (else a picture) draws it: the bar's never, a tile's always,
    /// the two kinds by what the tile shows (D-373).
    pub fn in_tile(self, video: bool) -> bool {
        match self {
            ButtonPlace::Bar => false,
            ButtonPlace::Tile => true,
            ButtonPlace::TileVideo => video,
            ButtonPlace::TilePicture => !video,
        }
    }
}

/// How many tiles open for `files` files with `[video] tiles` = `want`: the least of the three.
pub fn count(files: usize, want: usize) -> usize {
    files.min(want).min(MOST)
}

/// Whether a window with `open` tiles takes one more (`blik-tile-open`): the refusal's line at
/// `MOST`, which a `--tile-into` helper prints before it exits 1 (T-161, T-416).
pub fn room(open: usize) -> Result<(), String> {
    if open >= MOST {
        return Err(format!("blik-tile-open: {MOST} tiles at most"));
    }
    Ok(())
}

/// The files dealt over `tiles` tiles in turn, as the controller deals a selection over its windows (its
/// `Deal`): tile k plays files k, k + tiles, k + 2 tiles, ... (indexes into the files, in order).
/// Never more tiles than files; empty when either is zero.
pub fn deal(files: usize, tiles: usize) -> Vec<Vec<usize>> {
    if files == 0 || tiles == 0 {
        return Vec::new();
    }
    let tiles = tiles.min(files);
    let mut out = vec![Vec::new(); tiles];
    for i in 0..files {
        out[i % tiles].push(i);
    }
    out
}

/// How many tiles the window shows when it is zoomed (D-497), below the number that is open.
const STOPS: [usize; 11] = [2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64];

/// The next stop from `now` (`None` = every tile) with `open` tiles, towards more or fewer; the same
/// again at either end.
pub fn zoomed(now: Option<usize>, open: usize, more: bool) -> Option<usize> {
    let now = now.filter(|k| *k < open);
    let mut stops = STOPS.into_iter().filter(|k| *k < open);
    match (now, more) {
        (None, true) => None,
        (Some(k), true) => stops.find(|s| *s > k),
        (now, false) => stops.rfind(|s| now.is_none_or(|k| *s < k)).or(now),
    }
}

/// The tile after (or before) `from` among `len`, wrapping round (Tab / shift+Tab).
pub fn step(from: usize, len: usize, forward: bool) -> usize {
    if len == 0 {
        return 0;
    }
    if forward {
        (from + 1) % len
    } else {
        (from + len - 1) % len
    }
}

/// What a tile's core asking for fullscreen does (T-341, D-334): a tile is windowed for its core, so
/// its lines (uosc's `progress=windowed` bar) show whatever the window is. `before` is the value the
/// core reported last (None: none yet), `now` the one it reports. A core that turns to fullscreen
/// after its first value (mpv's `f`, its own fullscreen command) toggles the tiles window once.
/// Whenever the core reports fullscreen, it is told back that it is windowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CoreFullscreen {
    /// Toggle the tiles window's fullscreen, as F11 does.
    pub toggle_window: bool,
    /// Set the core's `fullscreen` back to `no`.
    pub tell_windowed: bool,
}

pub fn core_fullscreen(before: Option<bool>, now: Option<bool>) -> CoreFullscreen {
    match now {
        Some(true) => CoreFullscreen {
            // the first value is the core's start (a user's mpv.conf `fs=yes`), not a key
            toggle_window: before.is_some() && before != now,
            tell_windowed: true,
        },
        _ => CoreFullscreen::default(),
    }
}

/// T-365 (D-359): the reorder mode's new order. `picks` are the old places (0-based) in the order the
/// user clicked them; the tiles not picked follow in their old order. Place 1 of the new order goes to
/// the layout's `big` place (best's first cell, centre's middle; D-275), the rest fill the other places
/// in order. The result names, for each new place, the old place whose tile goes there; None while
/// `picks` repeats a place or names one past `len`.
pub fn reordered(picks: &[usize], len: usize, big: usize) -> Option<Vec<usize>> {
    let mut seen = vec![false; len];
    for &p in picks {
        if p >= len || std::mem::replace(&mut seen[p], true) {
            return None;
        }
    }
    let order: Vec<usize> = picks
        .iter()
        .copied()
        .chain((0..len).filter(|p| !seen[*p]))
        .collect();
    let big = big.min(len.saturating_sub(1));
    let places: Vec<usize> = std::iter::once(big)
        .chain((0..len).filter(|&p| p != big))
        .collect();
    let mut out = vec![0; len];
    for (place, old) in places.into_iter().zip(order) {
        out[place] = old;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zoom_goes_down_to_two_tiles_and_back_to_all() {
        let down = |open| {
            let mut now = None;
            let mut seen = Vec::new();
            loop {
                let next = zoomed(now, open, false);
                if next == now {
                    break seen;
                }
                now = next;
                seen.push(now.unwrap());
            }
        };
        assert_eq!(down(12), [8, 6, 4, 3, 2]);
        assert_eq!(down(13), [12, 8, 6, 4, 3, 2]);
        assert_eq!(down(5), [4, 3, 2]);
        assert_eq!(down(99)[..3], [64, 48, 32]);
        // nothing to leave out
        assert!(down(2).is_empty() && down(1).is_empty() && down(0).is_empty());
        // and back
        assert_eq!(zoomed(Some(2), 12, true), Some(3));
        assert_eq!(zoomed(Some(8), 12, true), None);
        assert_eq!(zoomed(None, 12, true), None);
        // tiles closed since: the stop shows them all, and the next one is below what is open
        assert_eq!(zoomed(Some(8), 5, false), Some(4));
        assert_eq!(zoomed(Some(8), 5, true), None);
    }

    #[test]
    fn a_tile_core_asking_for_fullscreen_toggles_the_window_and_stays_windowed() {
        let quiet = CoreFullscreen::default();
        let told = CoreFullscreen {
            toggle_window: false,
            tell_windowed: true,
        };
        let toggle = CoreFullscreen {
            toggle_window: true,
            tell_windowed: true,
        };
        // no value yet, or windowed: nothing to do
        assert_eq!(core_fullscreen(None, None), quiet);
        assert_eq!(core_fullscreen(None, Some(false)), quiet);
        assert_eq!(core_fullscreen(Some(true), Some(false)), quiet);
        assert_eq!(core_fullscreen(Some(false), Some(false)), quiet);
        // a core that starts fullscreen (mpv.conf fs=yes) is told back, the window stays
        assert_eq!(core_fullscreen(None, Some(true)), told);
        // mpv's f: windowed -> fullscreen toggles the window once and is told back
        assert_eq!(core_fullscreen(Some(false), Some(true)), toggle);
        // the same value again (before the reply arrived) toggles nothing more
        assert_eq!(core_fullscreen(Some(true), Some(true)), told);
    }

    #[test]
    fn deal_matches_the_controllers_deal() {
        // The media library organizer's journal 0318: ten videos in seven windows, window 1 plays 1
        // and 8, window 2 plays 2 and 9, window 3 plays 3 and 10, windows 4 to 7 one each
        assert_eq!(
            deal(10, 7),
            vec![
                vec![0, 7],
                vec![1, 8],
                vec![2, 9],
                vec![3],
                vec![4],
                vec![5],
                vec![6]
            ]
        );
        assert_eq!(deal(8, 6)[0], vec![0, 6]);
        assert_eq!(deal(8, 6)[1], vec![1, 7]);
        assert_eq!(deal(8, 6)[2], vec![2]);
        // fewer files than tiles: one tile each
        assert_eq!(deal(3, 6), vec![vec![0], vec![1], vec![2]]);
        assert!(deal(0, 6).is_empty());
        assert!(deal(4, 0).is_empty());
    }

    #[test]
    fn count_is_the_least_of_files_config_and_most() {
        assert_eq!(count(6, DEFAULT_TILES), 6);
        assert_eq!(count(3, 6), 3);
        assert_eq!(count(20, 9), 9);
        assert_eq!(count(20, 50), 20);
        assert_eq!(count(200, 150), MOST);
        assert_eq!(count(0, 6), 0);
    }

    #[test]
    fn a_window_takes_up_to_99_tiles_and_refuses_the_100th() {
        // T-416 (D-389): the media library organizer's 12 join one window; the 100th is refused
        assert_eq!(MOST, 99);
        assert_eq!(room(9), Ok(()));
        assert_eq!(room(11), Ok(()));
        assert_eq!(room(98), Ok(()));
        assert_eq!(
            room(99),
            Err("blik-tile-open: 99 tiles at most".to_string())
        );
    }

    #[test]
    fn a_tile_is_refused_two_tiles_short_of_the_open_files_limit() {
        // T-417 (D-393): at 1024 the 59th tile took the window down on testpc; now it is refused
        assert_eq!(files_room(85, 1024), Ok(()));
        assert_eq!(files_room(992, 1024), Ok(()));
        assert_eq!(
            files_room(993, 1024),
            Err("blik-tile-open: no room for another tile: 993 of 1024 open files in use, a tile takes about 16".to_string())
        );
        assert!(files_room(u64::MAX, 1024).is_err());
    }

    #[test]
    fn step_wraps_both_ways() {
        assert_eq!(step(0, 6, true), 1);
        assert_eq!(step(5, 6, true), 0);
        assert_eq!(step(0, 6, false), 5);
        assert_eq!(step(3, 6, false), 2);
        assert_eq!(step(0, 1, true), 0);
        assert_eq!(step(0, 0, true), 0);
    }

    #[test]
    fn a_reorder_puts_the_picks_first_the_rest_after_and_place_one_at_the_big_place() {
        // grid / best: the big place is the first
        assert_eq!(reordered(&[2, 0, 3], 4, 0), Some(vec![2, 0, 3, 1]));
        assert_eq!(reordered(&[], 3, 0), Some(vec![0, 1, 2]));
        // centre: place 1 goes to the middle, the others around it in order
        assert_eq!(reordered(&[2, 0], 3, 1), Some(vec![0, 2, 1]));
        // a repeated or a missing place is refused
        assert_eq!(reordered(&[1, 1], 3, 0), None);
        assert_eq!(reordered(&[3], 3, 0), None);
        assert_eq!(reordered(&[], 0, 0), Some(vec![]));
    }
}
