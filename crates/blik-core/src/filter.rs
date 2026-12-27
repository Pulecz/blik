//! What the list's filter does with the list (T-200, D-279, D-423); its words are `query.rs`.
//!
//! The pictures a filter hides leave the playlist and wait aside (with their marks), so every key,
//! the grid and the counts act on the shown pictures without knowing about a filter. When the
//! filter changes or ends they come back: [`put_back`] gives the order, from the order the list
//! had when they left. The rule works on plain ids here, so it is tested without a window.

use std::collections::HashSet;

use crate::playlist::ItemId;
use crate::xmp::Sidecar;

/// The filters that have a command of their own (`filter_rated`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListFilter {
    #[default]
    All,
    /// The three of the pictures and videos switch (T-612): one word of the line, the others stay.
    AnyKind,
    Pictures,
    Videos,
    Rated,
    Labelled,
    NoScreenshots,
}

impl ListFilter {
    pub const ALL: [ListFilter; 7] = [
        ListFilter::All,
        ListFilter::AnyKind,
        ListFilter::Pictures,
        ListFilter::Videos,
        ListFilter::Rated,
        ListFilter::Labelled,
        ListFilter::NoScreenshots,
    ];

    /// The line after it: the switch changes the kind in `line`, the others stand in its place.
    pub fn applied(self, line: &str) -> String {
        let kind = match self {
            ListFilter::AnyKind => None,
            ListFilter::Pictures => Some("picture"),
            ListFilter::Videos => Some("video"),
            _ => return self.words().to_string(),
        };
        crate::query::with_value(line, "kind", kind)
    }

    /// Which place the switch is at with this `line`; `None` for a kind that is none of its three.
    pub fn kind_of(line: &str) -> Option<ListFilter> {
        match crate::query::value(line, "kind").as_deref() {
            None => Some(ListFilter::AnyKind),
            Some("picture") => Some(ListFilter::Pictures),
            Some("video") => Some(ListFilter::Videos),
            Some(_) => None,
        }
    }

    /// The words it is alone on the line.
    fn words(self) -> &'static str {
        match self {
            ListFilter::All | ListFilter::AnyKind => "",
            ListFilter::Pictures => "kind:picture",
            ListFilter::Videos => "kind:video",
            ListFilter::Rated => "rating:>=1",
            ListFilter::Labelled => "has:label",
            ListFilter::NoScreenshots => "-kind:screenshot",
        }
    }
}

/// What a picture's XMP file tells.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The sidecar's rating, `None` without a sidecar or a rating.
    pub rating: Option<i32>,
    /// The sidecar's label, `None` for an empty one.
    pub label: Option<String>,
}

impl Facts {
    pub fn of_sidecar(sidecar: Option<&Sidecar>) -> Facts {
        Facts {
            rating: sidecar.and_then(|s| s.rating),
            label: sidecar
                .and_then(|s| s.label.as_deref())
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string),
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_fixed_filter_is_words_that_read() {
        for f in ListFilter::ALL {
            let q = crate::query::Query::parse(f.words(), 0);
            assert!(q.problems.is_empty(), "{f:?}");
            let none = matches!(f, ListFilter::All | ListFilter::AnyKind);
            assert_eq!(q.is_empty(), none);
            assert_eq!(f.applied(""), f.words());
        }
    }

    #[test]
    fn the_switch_changes_the_kind_and_leaves_the_other_words() {
        let line = "sunset rating:>=3";
        let pictures = ListFilter::Pictures.applied(line);
        assert_eq!(pictures, "sunset rating:>=3 kind:picture");
        assert_eq!(ListFilter::kind_of(&pictures), Some(ListFilter::Pictures));
        let videos = ListFilter::Videos.applied(&pictures);
        assert_eq!(videos, "sunset rating:>=3 kind:video");
        assert_eq!(ListFilter::kind_of(&videos), Some(ListFilter::Videos));
        assert_eq!(ListFilter::AnyKind.applied(&videos), line);
        assert_eq!(ListFilter::kind_of(line), Some(ListFilter::AnyKind));
        assert_eq!(ListFilter::kind_of("kind:raw"), None);
        // the ones with a line of their own put it in the place of all
        assert_eq!(ListFilter::Rated.applied(&videos), "rating:>=1");
        assert_eq!(ListFilter::All.applied(&videos), "");
    }

    #[test]
    fn a_label_of_blanks_is_none() {
        let side = |label: Option<&str>| {
            Facts::of_sidecar(Some(&Sidecar {
                rating: Some(3),
                label: label.map(str::to_string),
            }))
        };
        assert_eq!(side(Some(" Blue ")).label.as_deref(), Some("Blue"));
        assert_eq!(side(Some("  ")).label, None);
        assert_eq!(side(None).rating, Some(3));
        assert_eq!(Facts::of_sidecar(None), Facts::default());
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
}
