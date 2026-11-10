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

    /// The status plate's word, `filter: rated, 37 of 120`.
    pub fn name(self) -> &'static str {
        match self {
            ListFilter::All => "all",
            ListFilter::Rated => "rated",
            ListFilter::Labelled => "labelled",
            ListFilter::NoScreenshots => "no screenshots",
        }
    }

    /// Whether this state reads the XMP sidecars.
    pub fn reads_sidecars(self) -> bool {
        matches!(self, ListFilter::Rated | ListFilter::Labelled)
    }
}

/// What the filter knows about one picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The sidecar's rating, `None` without a sidecar or a rating.
    pub rating: Option<i32>,
    pub labelled: bool,
    /// The folder pass's verdict; `None` before the pass reached it, and for a file without one
    /// (a video, a book): never a screenshot.
    pub screenshot: Option<bool>,
}

impl Facts {
    /// The sidecar's part of the facts.
    pub fn of_sidecar(sidecar: Option<&Sidecar>) -> Facts {
        Facts {
            rating: sidecar.and_then(|s| s.rating),
            labelled: sidecar
                .and_then(|s| s.label.as_deref())
                .is_some_and(|l| !l.trim().is_empty()),
            screenshot: None,
        }
    }
}

/// Whether `filter` shows a picture with `facts`. A picture the pass has not reached is shown under
/// no screenshots (it leaves when its verdict comes).
pub fn shows(filter: ListFilter, facts: &Facts) -> bool {
    match filter {
        ListFilter::All => true,
        ListFilter::Rated => facts.rating.is_some_and(|r| r >= 1),
        ListFilter::Labelled => facts.labelled,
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
pub fn plate(filter: ListFilter, shown: usize, total: usize) -> String {
    match filter {
        ListFilter::All => format!("filter: all, {total}"),
        f => format!("filter: {}, {shown} of {total}", f.name()),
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
        assert!(shows(ListFilter::Rated, &side(Some(1), None)));
        assert!(shows(ListFilter::Rated, &side(Some(5), None)));
        assert!(!shows(ListFilter::Rated, &side(Some(0), None)), "unrated");
        assert!(!shows(ListFilter::Rated, &side(Some(-1), None)), "rejected");
        assert!(!shows(ListFilter::Rated, &none));
        assert!(shows(ListFilter::Labelled, &side(None, Some("Blue"))));
        assert!(!shows(ListFilter::Labelled, &side(Some(3), Some("  "))));
        assert!(!shows(ListFilter::Labelled, &none));
        let shot = |s| Facts {
            screenshot: s,
            ..Facts::default()
        };
        assert!(!shows(ListFilter::NoScreenshots, &shot(Some(true))));
        assert!(shows(ListFilter::NoScreenshots, &shot(Some(false))));
        assert!(
            shows(ListFilter::NoScreenshots, &shot(None)),
            "not measured yet"
        );
        assert!(shows(ListFilter::All, &none));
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
            plate(ListFilter::Rated, 37, 120),
            "filter: rated, 37 of 120"
        );
        assert_eq!(plate(ListFilter::All, 120, 120), "filter: all, 120");
    }
}
