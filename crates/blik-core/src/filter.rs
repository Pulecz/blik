//! Filter the list (T-200, D-279, DESIGN 28): ctrl+f steps all -> rated -> labelled -> no
//! screenshots -> all.
//!
//! The pictures a filter hides leave the playlist and wait aside (with their marks), so every key,
//! the grid and the counts act on the shown pictures without knowing about a filter. When the
//! filter steps on or ends they come back: [`put_back`] gives the order, from the order the list
//! had when they left. The rule works on plain ids here, so it is tested without a window.

use std::collections::{HashMap, HashSet};

use crate::playlist::ItemId;
use crate::xmp::Sidecar;

/// Which pictures the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListFilter {
    #[default]
    All,
    /// An XMP sidecar rating of 1 or more (a rejected -1 and an unrated 0 are not).
    Rated,
    /// Any XMP label.
    Labelled,
    /// Every picture but the screenshots (T-102's rule, from shift+o's folder pass).
    NoScreenshots,
}

impl ListFilter {
    /// ctrl+f's next state.
    pub fn next(self) -> ListFilter {
        match self {
            ListFilter::All => ListFilter::Rated,
            ListFilter::Rated => ListFilter::Labelled,
            ListFilter::Labelled => ListFilter::NoScreenshots,
            ListFilter::NoScreenshots => ListFilter::All,
        }
    }

    /// The state's word (`rated` with no threshold; the plate uses [`label`](Self::label)).
    pub fn name(self) -> &'static str {
        match self {
            ListFilter::All => "all",
            ListFilter::Rated => "rated",
            ListFilter::Labelled => "labelled",
            ListFilter::NoScreenshots => "no screenshots",
        }
    }

    /// The plate's words for the state, `rated 3+` with its threshold (T-330, D-341 R2).
    pub fn label(self, min_rating: i32) -> String {
        match self {
            ListFilter::Rated => format!("rated {}+", min_rating.clamp(1, 5)),
            f => f.name().to_string(),
        }
    }

    /// Whether this state reads the XMP sidecars.
    pub fn reads_sidecars(self) -> bool {
        matches!(self, ListFilter::Rated | ListFilter::Labelled)
    }
}

/// alt+f's next threshold for `rated` (T-330, D-341 R2): 1+ -> 2+ -> ... -> 5+ -> 1+; anything
/// out of 1 .. 5 starts again at 1+.
pub fn next_min_rating(min_rating: i32) -> i32 {
    if (1..5).contains(&min_rating) {
        min_rating + 1
    } else {
        1
    }
}

/// What the filter knows about one picture.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The sidecar's rating, `None` without a sidecar or a rating.
    pub rating: Option<i32>,
    /// The sidecar's label, `None` for an empty one.
    pub label: Option<String>,
    /// The folder pass's verdict; `None` before the pass reached it, and for a file without one
    /// (a video, a book): never a screenshot.
    pub screenshot: Option<bool>,
}

impl Facts {
    /// The sidecar's part of the facts.
    pub fn of_sidecar(sidecar: Option<&Sidecar>) -> Facts {
        Facts {
            rating: sidecar.and_then(|s| s.rating),
            label: sidecar
                .and_then(|s| s.label.as_deref())
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string),
            screenshot: None,
        }
    }
}

/// Whether `filter` shows a picture with `facts`; `rated` shows a rating of `min_rating` (1 .. 5)
/// or more. A picture the pass has not reached is shown under no screenshots (it leaves when its
/// verdict comes).
pub fn shows(filter: ListFilter, facts: &Facts, min_rating: i32) -> bool {
    match filter {
        ListFilter::All => true,
        ListFilter::Rated => facts.rating.is_some_and(|r| r >= min_rating.clamp(1, 5)),
        ListFilter::Labelled => facts.label.is_some(),
        ListFilter::NoScreenshots => facts.screenshot != Some(true),
    }
}

/// The order after the hidden pictures `back` come back into a list that is `current` now. `own`
/// is the list's order when the filter began (every id then, shown or not). Ids of `own` that are
/// in `current` or `back` keep `own`'s order; an id in `current` that `own` never held (a picture
/// that came back by an undo of a cull from before the filter) follows the id before it in
/// `current`, or leads when it led there. Ids of `own` in neither are gone (culled meanwhile).
pub fn put_back(own: &[ItemId], current: &[ItemId], back: &[ItemId]) -> Vec<ItemId> {
    let keep: HashSet<ItemId> = current.iter().chain(back).copied().collect();
    let mut out: Vec<ItemId> = own.iter().copied().filter(|id| keep.contains(id)).collect();
    let known: HashSet<ItemId> = own.iter().copied().collect();
    for (i, id) in current.iter().enumerate() {
        if known.contains(id) {
            continue;
        }
        let at = match i.checked_sub(1).map(|p| current[p]) {
            Some(before) => out
                .iter()
                .position(|x| *x == before)
                .map_or(out.len(), |p| p + 1),
            None => 0,
        };
        out.insert(at, *id);
    }
    out
}

/// The counts on the plate: how many the filter shows of how many there are.
pub fn plate(filter: ListFilter, min_rating: i32, shown: usize, total: usize) -> String {
    match filter {
        ListFilter::All => format!("filter: all, {total}"),
        f => format!("filter: {}, {shown} of {total}", f.label(min_rating)),
    }
}

/// Facts by path for a list, the sidecar part; the pass's verdicts are added by the caller.
pub type SidecarFacts = HashMap<std::path::PathBuf, Facts>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_f_steps_through_the_four_states() {
        let mut f = ListFilter::All;
        let mut seen = Vec::new();
        for _ in 0..4 {
            f = f.next();
            seen.push(f.name());
        }
        assert_eq!(seen, ["rated", "labelled", "no screenshots", "all"]);
        assert!(ListFilter::Rated.reads_sidecars() && ListFilter::Labelled.reads_sidecars());
        assert!(!ListFilter::NoScreenshots.reads_sidecars() && !ListFilter::All.reads_sidecars());
    }

    #[test]
    fn shows_follows_the_rating_the_label_and_the_screenshot_verdict() {
        let side = |rating, label: Option<&str>| {
            Facts::of_sidecar(Some(&Sidecar {
                rating,
                label: label.map(str::to_string),
            }))
        };
        let none = Facts::of_sidecar(None);
        assert!(shows(ListFilter::Rated, &side(Some(1), None), 1));
        assert!(shows(ListFilter::Rated, &side(Some(5), None), 1));
        assert!(
            !shows(ListFilter::Rated, &side(Some(0), None), 1),
            "unrated"
        );
        assert!(
            !shows(ListFilter::Rated, &side(Some(-1), None), 1),
            "rejected"
        );
        assert!(!shows(ListFilter::Rated, &none, 1));
        assert!(shows(ListFilter::Labelled, &side(None, Some("Blue")), 1));
        assert!(!shows(ListFilter::Labelled, &side(Some(3), Some("  ")), 1));
        assert!(!shows(ListFilter::Labelled, &none, 1));
        let shot = |s| Facts {
            screenshot: s,
            ..Facts::default()
        };
        assert!(!shows(ListFilter::NoScreenshots, &shot(Some(true)), 1));
        assert!(shows(ListFilter::NoScreenshots, &shot(Some(false)), 1));
        assert!(
            shows(ListFilter::NoScreenshots, &shot(None), 1),
            "not measured yet"
        );
        assert!(shows(ListFilter::All, &none, 1));
    }

    #[test]
    fn put_back_restores_the_own_order() {
        // 0..6, the odd ones hidden; nothing else happened
        let own = [0, 1, 2, 3, 4, 5];
        assert_eq!(put_back(&own, &[0, 2, 4], &[1, 3, 5]), own);
        // 2 was moved away while filtered: gone
        assert_eq!(put_back(&own, &[0, 4], &[1, 3, 5]), [0, 1, 3, 4, 5]);
        // nothing hidden
        assert_eq!(put_back(&own, &own, &[]), own);
    }

    #[test]
    fn put_back_in_the_sort_order_when_own_is_the_sorted_base() {
        // the caller passes shift+o's base when a sort is on and orders again after; here the
        // shown ones were sorted (4, 0, 2) while filtered: own's order wins for the put back
        let own = [0, 1, 2, 3, 4];
        assert_eq!(put_back(&own, &[4, 0, 2], &[1, 3]), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn put_back_keeps_a_newcomer_after_its_neighbour() {
        // 9 came back by an undo between 2 and 4 while filtered; 7 at the front
        let own = [0, 1, 2, 3, 4];
        assert_eq!(
            put_back(&own, &[7, 0, 2, 9, 4], &[1, 3]),
            [7, 0, 1, 2, 9, 3, 4]
        );
    }

    #[test]
    fn the_plate_counts_the_shown_of_all() {
        assert_eq!(
            plate(ListFilter::Rated, 1, 37, 120),
            "filter: rated 1+, 37 of 120"
        );
        assert_eq!(
            plate(ListFilter::Rated, 3, 9, 120),
            "filter: rated 3+, 9 of 120"
        );
        assert_eq!(plate(ListFilter::All, 3, 120, 120), "filter: all, 120");
        assert_eq!(
            plate(ListFilter::Labelled, 3, 4, 120),
            "filter: labelled, 4 of 120"
        );
    }

    #[test]
    fn alt_f_steps_the_threshold_and_rated_follows_it() {
        // T-330 (D-341 R2): 1+ -> 2+ -> ... -> 5+ -> 1+
        let mut n = 1;
        let mut seen = Vec::new();
        for _ in 0..5 {
            n = next_min_rating(n);
            seen.push(n);
        }
        assert_eq!(seen, [2, 3, 4, 5, 1]);
        assert_eq!(next_min_rating(0), 1);
        assert_eq!(next_min_rating(9), 1);
        let rated = |r| Facts {
            rating: Some(r),
            ..Facts::default()
        };
        // ratings -1 .. 5 shown at each threshold
        for (min, want) in [(1, 5), (2, 4), (3, 3), (4, 2), (5, 1)] {
            let shown = (-1..=5)
                .filter(|&r| shows(ListFilter::Rated, &rated(r), min))
                .count();
            assert_eq!(shown, want, "rated {min}+");
        }
        // a threshold out of range is held to 1 .. 5
        assert!(shows(ListFilter::Rated, &rated(1), 0));
        assert!(shows(ListFilter::Rated, &rated(5), 7));
        assert!(!shows(ListFilter::Rated, &rated(4), 7));
        // the other states do not look at the threshold
        assert!(shows(ListFilter::All, &rated(1), 5));
        assert_eq!(ListFilter::Rated.label(4), "rated 4+");
        assert_eq!(ListFilter::Labelled.label(4), "labelled");
    }
}
