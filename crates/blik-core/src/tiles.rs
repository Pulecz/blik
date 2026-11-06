//! Video tiles (T-161, D-226, DESIGN 25): how many tiles open and which files each one plays. Each
//! tile is its own mpv with its own list; the window lays them out with the collage's functions
//! (`collage::layout`). Toolkit-agnostic and pure, for the table tests.

/// The most tiles one window opens (a media library organizer's grid template's most, its `TemplateMost`).
pub const MOST: usize = 9;

/// `[video] tiles` when the config does not say.
pub const DEFAULT_TILES: usize = 6;

/// How many tiles open for `files` files with `[video] tiles` = `want`: the least of the three.
pub fn count(files: usize, want: usize) -> usize {
    files.min(want).min(MOST)
}

/// The files dealt over `tiles` tiles in turn, as a media library organizer deals a selection over its windows (its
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deal_matches_arus_deal() {
        // a media library organizer journal 0318: ten videos in seven windows, window 1 plays 1 and 8, window 2 plays 2 and
        // 9, window 3 plays 3 and 10, windows 4 to 7 one each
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
        assert_eq!(count(20, 50), MOST);
        assert_eq!(count(0, 6), 0);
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
}
