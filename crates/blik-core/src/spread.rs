//! Two-page spreads (T-180, D-233, D-241, DESIGN 26.2): which pages show side by side. Pure: the
//! viewer gives each page's facts (its decoded size, whether it is a still picture, whether
//! `shift+b` made it show alone), this module says whether a page shows with the next one, and where
//! the spread before a page starts.

/// What the viewer knows of one page of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    pub w: u32,
    pub h: u32,
    /// A still picture that fits one texture: not a video, a comic book in a folder's list, an
    /// animated picture or a tiled strip (D-241).
    pub still: bool,
}

impl Page {
    pub fn portrait(&self) -> bool {
        self.h > self.w
    }
}

/// Why a page shows alone (the `shift+b` line names it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alone {
    /// The first page of the list (a book's cover).
    First,
    /// The last page, or the page before it (the last page never pairs).
    Last,
    /// `shift+b` made this page, or the next one, start its own spread.
    Shifted,
    /// This page or the next is wider than tall.
    Landscape,
    /// This page or the next is a video, a book, an animated picture or a tiled strip.
    NotStill,
}

impl Alone {
    /// The words of the `shift+b` line on a page alone by the rule.
    pub fn reason(self) -> &'static str {
        match self {
            Alone::First => "the cover",
            Alone::Last => "the last page",
            Alone::Shifted => "shifted (shift+b)",
            Alone::Landscape => "a landscape page",
            Alone::NotStill => "not a still picture",
        }
    }
}

/// Whether page `i` of a list of `n` shows with page `i + 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spread {
    Pair,
    Alone(Alone),
    /// A size the rule needs is not known yet (that page is still decoding): the viewer waits.
    Unknown,
}

/// D-233's rule, going forward from page `i` of `n`: it pairs with the next page when it is not the
/// first, the next is not the last, both are portrait still pictures and neither starts its own
/// spread by `shift+b`. `page(k)` is None while page k's size is unknown; `shifted(k)` says whether
/// `shift+b` made page k show alone. The facts are read in the rule's order, so a page known to show
/// alone never waits for its neighbour's size.
pub fn forward(
    i: usize,
    n: usize,
    page: impl Fn(usize) -> Option<Page>,
    shifted: impl Fn(usize) -> bool,
) -> Spread {
    if i == 0 {
        return Spread::Alone(Alone::First);
    }
    if i + 2 >= n {
        return Spread::Alone(Alone::Last);
    }
    if shifted(i) || shifted(i + 1) {
        return Spread::Alone(Alone::Shifted);
    }
    let Some(cur) = page(i) else {
        return Spread::Unknown;
    };
    if !cur.still {
        return Spread::Alone(Alone::NotStill);
    }
    if !cur.portrait() {
        return Spread::Alone(Alone::Landscape);
    }
    let Some(next) = page(i + 1) else {
        return Spread::Unknown;
    };
    if !next.still {
        return Spread::Alone(Alone::NotStill);
    }
    if !next.portrait() {
        return Spread::Alone(Alone::Landscape);
    }
    Spread::Pair
}

/// Where the spread before the one starting at `start` begins, going back. `seen(k)` is the first
/// page of a spread already shown whose last page is k (k itself for a page shown alone): spreads
/// seen come back as they were (YACReader's rule), since the rule read backwards can pair a page
/// that showed alone going forward. Otherwise the page before shows with the one before it when
/// the rule pairs those two, else alone. An unknown size reads as alone (going back never waits).
pub fn back(
    start: usize,
    n: usize,
    page: impl Fn(usize) -> Option<Page>,
    shifted: impl Fn(usize) -> bool,
    seen: impl Fn(usize) -> Option<usize>,
) -> usize {
    if start == 0 {
        return 0;
    }
    let j = start - 1;
    if let Some(first) = seen(j) {
        return first;
    }
    if j >= 1 && forward(j - 1, n, page, shifted) == Spread::Pair {
        j - 1
    } else {
        j
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: Option<Page> = Some(Page {
        w: 800,
        h: 1200,
        still: true,
    });
    const L: Option<Page> = Some(Page {
        w: 1600,
        h: 1200,
        still: true,
    });
    const V: Option<Page> = Some(Page {
        w: 800,
        h: 1200,
        still: false,
    });

    fn pages(list: &[Option<Page>]) -> impl Fn(usize) -> Option<Page> + '_ {
        move |k| list.get(k).copied().flatten()
    }

    fn no_shift(_: usize) -> bool {
        false
    }

    #[test]
    fn the_cover_and_the_last_page_show_alone_two_portraits_pair() {
        let list = [P, P, P, P, P, P];
        let n = list.len();
        assert_eq!(
            forward(0, n, pages(&list), no_shift),
            Spread::Alone(Alone::First)
        );
        assert_eq!(forward(1, n, pages(&list), no_shift), Spread::Pair);
        assert_eq!(forward(3, n, pages(&list), no_shift), Spread::Pair);
        // page 4 would pair with 5, the last page: alone
        assert_eq!(
            forward(4, n, pages(&list), no_shift),
            Spread::Alone(Alone::Last)
        );
        assert_eq!(
            forward(5, n, pages(&list), no_shift),
            Spread::Alone(Alone::Last)
        );
    }

    #[test]
    fn a_landscape_page_shows_alone_and_breaks_the_pair_before_it() {
        let list = [P, P, L, P, P, P];
        let n = list.len();
        assert_eq!(
            forward(1, n, pages(&list), no_shift),
            Spread::Alone(Alone::Landscape)
        );
        assert_eq!(
            forward(2, n, pages(&list), no_shift),
            Spread::Alone(Alone::Landscape)
        );
        assert_eq!(forward(3, n, pages(&list), no_shift), Spread::Pair);
    }

    #[test]
    fn a_video_or_an_animation_never_pairs() {
        let list = [P, V, P, P, P];
        let n = list.len();
        assert_eq!(
            forward(1, n, pages(&list), no_shift),
            Spread::Alone(Alone::NotStill)
        );
        let list = [P, P, V, P, P];
        assert_eq!(
            forward(1, n, pages(&list), no_shift),
            Spread::Alone(Alone::NotStill)
        );
    }

    #[test]
    fn shift_b_makes_a_page_start_its_own_spread() {
        let list = [P, P, P, P, P, P, P];
        let n = list.len();
        let shifted = |k: usize| k == 1;
        assert_eq!(
            forward(1, n, pages(&list), shifted),
            Spread::Alone(Alone::Shifted)
        );
        // the pairing after it moved by one page: 2-3, 4-5
        assert_eq!(forward(2, n, pages(&list), shifted), Spread::Pair);
        assert_eq!(forward(4, n, pages(&list), shifted), Spread::Pair);
        // a page before a shifted page shows alone too
        let shifted = |k: usize| k == 3;
        assert_eq!(
            forward(2, n, pages(&list), shifted),
            Spread::Alone(Alone::Shifted)
        );
    }

    #[test]
    fn an_unknown_size_waits_unless_the_rule_already_decided() {
        let list = [P, P, None, P, P];
        let n = list.len();
        assert_eq!(forward(1, n, pages(&list), no_shift), Spread::Unknown);
        assert_eq!(forward(2, n, pages(&list), no_shift), Spread::Unknown);
        // the cover never waits for page 1
        let list = [P, None, P];
        assert_eq!(
            forward(0, 3, pages(&list), no_shift),
            Spread::Alone(Alone::First)
        );
        // a landscape page never waits for the next one
        let list = [P, L, None, P, P];
        assert_eq!(
            forward(1, 5, pages(&list), no_shift),
            Spread::Alone(Alone::Landscape)
        );
    }

    #[test]
    fn going_back_keeps_the_pairs_seen_else_follows_the_rule() {
        let list = [P, P, P, P, P, P, P];
        let n = list.len();
        let none = |_: usize| None;
        // from the pair 3-4 back: 1-2 pairs by the rule
        assert_eq!(back(3, n, pages(&list), no_shift, none), 1);
        // from 1 back: the cover
        assert_eq!(back(1, n, pages(&list), no_shift, none), 0);
        assert_eq!(back(0, n, pages(&list), no_shift, none), 0);
        // a pair seen as 2-3 (after a shift undone, say) stays: from 4 back is 2, not 3
        let seen = |k: usize| (k == 3).then_some(2);
        assert_eq!(back(4, n, pages(&list), no_shift, seen), 2);
        // a page that showed alone going forward comes back alone: forward from 5 paired 5-6 and left
        // 7 alone (before the last), but the rule read back from 8 would pair 6-7
        let list9 = [P, P, P, P, L, P, P, P, P];
        assert_eq!(back(8, 9, pages(&list9), no_shift, none), 6);
        let seen = |k: usize| match k {
            7 => Some(7),
            6 => Some(5),
            _ => None,
        };
        assert_eq!(back(8, 9, pages(&list9), no_shift, seen), 7);
        assert_eq!(back(7, 9, pages(&list9), no_shift, seen), 5);
        // a landscape page before: alone
        let list = [P, P, L, P, P];
        assert_eq!(back(3, 5, pages(&list), no_shift, none), 2);
        // an unknown size going back: alone, no wait
        let list = [P, None, P, P, P];
        assert_eq!(back(3, 5, pages(&list), no_shift, none), 2);
    }
}
