//! The tiles' layout `mosaic` (D-497, DESIGN 56.1): the tiles packed at their own shapes, only the gap
//! between them, the first ones the largest. No tile is cut.
//!
//! Two blocks side by side share a height, two on top of each other a width. For a tile of shape `a`
//! the width is `a * height`; for any block it is `a * height + b`, where `b` holds the gaps inside, so
//! a tree of blocks has one shape however large it is drawn, and it fits the area at one size.
//!
//! What a tree is worth: each tile has a wish, a share of the area that falls with its number
//! ([`FALL`]), and the best tree has the largest sum of wish x log(area). That is one number for "covers
//! much" and "in the right proportions", it never lets a tile vanish, and the sum over two blocks is
//! made of the sums inside them, so the best trees of a run of tiles are made from the best trees of
//! shorter runs. Of those only the best per shape is kept.
//!
//! A run is cut where it stands, so the seats matter: two tiles change seats as long as that is worth
//! more. Every tile keeps its wish.

use crate::compare::Pane;

/// Tile `i` (from 0) wishes for a share of `1 / (i + 1) ^ FALL`: 0 would be equal tiles.
const FALL: f32 = 0.7;

/// The longest run that is cut in every way; a longer list gives its first tiles away in blocks of at
/// most this many.
const LONGEST: usize = 12;

/// Up to this many tiles change seats, each with the next [`REACH`]; more keep their order.
const SEATED: usize = 16;
const REACH: usize = 4;

/// How far apart, as a logarithm, the shapes are of which a run keeps the best block each: while the
/// seats are looked for, once they are found, and for more tiles than change seats.
const COARSE: f32 = 0.4;
const FINE: f32 = 0.1;
const MANY: f32 = 0.2;

/// A block of tiles: a tile, or two blocks and how they lie.
#[derive(Clone, Copy)]
struct Block {
    /// Its width is `a * height + b`.
    a: f32,
    b: f32,
    /// The logarithm of `a`.
    log: f32,
    /// How far its tiles are from their wishes; 0 is exactly.
    cost: f32,
    made: Made,
}

/// The logarithm of the widest and of the tallest shape that is told from its neighbours.
const LOG_MOST: f32 = 3.0;

const TILE: Block = Block {
    a: 1.0,
    b: 0.0,
    log: 0.0,
    cost: 0.0,
    made: Made::Tile,
};

#[derive(Clone, Copy)]
enum Made {
    Tile,
    /// The first `len` tiles of the run, block `one` of theirs, and block `two` of the rest.
    Two {
        beside: bool,
        len: usize,
        one: usize,
        two: usize,
    },
}

/// The blocks kept for each run of tiles.
struct Runs {
    n: usize,
    gap: f32,
    /// [`COARSE`], [`FINE`] or [`MANY`].
    step: f32,
    /// The sum of the wishes of the tiles before `i`.
    wish: Vec<f32>,
    /// `short[i][len - 1]`: the run of `len` tiles from `i`, up to [`LONGEST`].
    short: Vec<Vec<Vec<Block>>>,
    /// `rest[i]`: every tile from `i` on, where that is longer.
    rest: Vec<Vec<Block>>,
}

/// One rectangle for each shape in `aspects` (width by height, above 0), in the middle of `area`. The
/// tree is the best one for `room`, the part of the area that is always free: the tiles keep their
/// places while a bar comes and goes (T-525).
pub fn mosaic(room: Pane, area: Pane, aspects: &[f32], gap: f32) -> Vec<Pane> {
    let packed = pack(room, area, aspects, gap);
    // more gaps than room: the tiles touch
    if gap > 0.0 && packed.iter().any(|p| p.w < 1.0 || p.h < 1.0) {
        return pack(room, area, aspects, 0.0);
    }
    packed
}

fn pack(room: Pane, area: Pane, aspects: &[f32], gap: f32) -> Vec<Pane> {
    let n = aspects.len();
    if n == 0 {
        return Vec::new();
    }
    let mut seats: Vec<usize> = (0..n).collect();
    if n <= SEATED {
        let (_, mut worth) = Runs::of(aspects, &seats, gap, COARSE).best(room);
        let mut better = true;
        while better {
            better = false;
            for i in 0..n {
                for j in i + 1..n.min(i + 1 + REACH) {
                    // which of two equal shapes gets the larger place is settled at the end
                    if aspects[seats[i]] == aspects[seats[j]] {
                        continue;
                    }
                    seats.swap(i, j);
                    let (_, w) = Runs::of(aspects, &seats, gap, COARSE).best(room);
                    if w > worth + 1e-3 {
                        (worth, better) = (w, true);
                    } else {
                        seats.swap(i, j);
                    }
                }
            }
        }
    }
    let runs = Runs::of(aspects, &seats, gap, if n <= SEATED { FINE } else { MANY });
    let (best, _) = runs.best(room);
    let h = runs.height(area, &best);
    let w = best.a * h + best.b;
    let at = Pane::new(
        area.x + (area.w - w) / 2.0,
        area.y + (area.h - h) / 2.0,
        w,
        h,
    );
    let mut out = vec![Pane::new(area.x, area.y, 0.0, 0.0); n];
    runs.place(best, 0, n, at, &seats, &mut out);
    // of two tiles of one shape the lower number has the larger place: the tree is the same
    let mut by_size: Vec<usize> = (0..n).collect();
    let size = |seat: usize| out[seats[seat]].w * out[seats[seat]].h;
    by_size.sort_by(|a, b| size(*b).total_cmp(&size(*a)));
    let mut sat = seats.clone();
    for (k, &seat) in by_size.iter().enumerate() {
        let alike = |s: &&usize| aspects[sat[**s]] == aspects[sat[seat]];
        if let Some(&low) = by_size[k..].iter().filter(alike).min_by_key(|s| sat[**s]) {
            sat.swap(seat, low);
        }
    }
    if sat != seats {
        runs.place(best, 0, n, at, &sat, &mut out);
    }
    out
}

impl Runs {
    /// The runs of the tiles as they sit: `seats[i]` is the tile on seat `i`.
    fn of(aspects: &[f32], seats: &[usize], gap: f32, step: f32) -> Runs {
        let n = seats.len();
        let mut wish = vec![0.0];
        for (i, tile) in seats.iter().enumerate() {
            wish.push(wish[i] + ((tile + 1) as f32).powf(-FALL));
        }
        let mut runs = Runs {
            n,
            gap,
            step,
            wish,
            short: seats
                .iter()
                .map(|&tile| {
                    vec![vec![Block {
                        a: aspects[tile],
                        log: aspects[tile].ln(),
                        ..TILE
                    }]]
                })
                .collect(),
            rest: vec![Vec::new(); n],
        };
        for len in 2..=n.min(LONGEST) {
            for i in 0..=n - len {
                let kept = runs.made_of(i, len);
                runs.short[i].push(kept);
            }
        }
        for i in (0..n.saturating_sub(LONGEST)).rev() {
            runs.rest[i] = runs.made_of(i, n - i);
        }
        runs
    }

    fn height(&self, area: Pane, b: &Block) -> f32 {
        area.h.min((area.w - b.b) / b.a).max(0.0)
    }

    /// The whole's best tree in `area`, and what it is worth.
    fn best(&self, area: Pane) -> (Block, f32) {
        let worth = |b: &Block| {
            let h = self.height(area, b);
            ((b.a * h + b.b) * h).max(f32::MIN_POSITIVE).ln() - b.cost
        };
        let mut whole = self.blocks(0, self.n).iter().map(|b| (*b, worth(b)));
        let first = whole.next().unwrap_or((TILE, f32::MIN));
        whole.fold(first, |x, y| if y.1 > x.1 { y } else { x })
    }

    fn blocks(&self, i: usize, len: usize) -> &[Block] {
        if len == 0 {
            &[]
        } else if len <= LONGEST {
            &self.short[i][len - 1]
        } else {
            debug_assert_eq!(i + len, self.n);
            &self.rest[i]
        }
    }

    /// The best block of each shape for the `len` tiles from `i`.
    fn made_of(&self, i: usize, len: usize) -> Vec<Block> {
        let mut kept: Vec<Option<Block>> = Vec::new();
        let slots = (LOG_MOST / self.step).ceil() as i32;
        kept.resize(2 * slots as usize + 1, None);
        let all = self.wish[i + len] - self.wish[i];
        // the rest of a long list is always all of it: only its first tiles are given away
        for first in 1..=(len - 1).min(LONGEST) {
            let w1 = (self.wish[i + first] - self.wish[i]) / all;
            let w2 = 1.0 - w1;
            let even = w1 * w1.ln() + w2 * w2.ln();
            for (one, x) in self.blocks(i, first).iter().enumerate() {
                for (two, y) in self.blocks(i + first, len - first).iter().enumerate() {
                    let inside = even + w1 * x.cost + w2 * y.cost;
                    // the wish x log(wish / share) of both, the share of a block being its `a` over the
                    // whole's beside each other, and the whole's over its own on top of each other
                    let logs = w1 * x.log + w2 * y.log;
                    for beside in [true, false] {
                        let (a, b) = if beside {
                            (x.a + y.a, x.b + y.b + self.gap)
                        } else {
                            let a = x.a * y.a / (x.a + y.a);
                            (a, a * (x.b / x.a + y.b / y.a - self.gap))
                        };
                        let log = a.ln();
                        let cost = inside + if beside { log - logs } else { logs - log };
                        let slot = ((log / self.step).round() as i32).clamp(-slots, slots) + slots;
                        let kept = &mut kept[slot as usize];
                        if kept.is_none_or(|k| k.cost > cost) {
                            *kept = Some(Block {
                                a,
                                b,
                                log,
                                cost,
                                made: Made::Two {
                                    beside,
                                    len: first,
                                    one,
                                    two,
                                },
                            });
                        }
                    }
                }
            }
        }
        kept.into_iter().flatten().collect()
    }

    /// Where the tiles of `block`, the `len` seats from `i`, lie in `at`. Of two blocks the one with the
    /// lower number is on the left or on top.
    fn place(
        &self,
        block: Block,
        i: usize,
        len: usize,
        at: Pane,
        seats: &[usize],
        out: &mut [Pane],
    ) {
        let Made::Two {
            beside,
            len: first,
            one,
            two,
        } = block.made
        else {
            out[seats[i]] = at;
            return;
        };
        let j = i + first;
        let x = self.blocks(i, first)[one];
        let y = self.blocks(j, len - first)[two];
        let (w, h) = if beside {
            (x.a * at.h + x.b, at.h)
        } else {
            (at.w, (at.w - x.b) / x.a)
        };
        // how far the later block is moved by the one before it
        let moved = |w: f32, h: f32| {
            if beside {
                (w + self.gap, 0.0)
            } else {
                (0.0, h + self.gap)
            }
        };
        let (rest_w, rest_h) = if beside {
            (at.w - w - self.gap, at.h)
        } else {
            (at.w, at.h - h - self.gap)
        };
        let leads = seats[i..j].iter().min() < seats[j..i + len].iter().min();
        let ((px, py), (qx, qy)) = if leads {
            ((0.0, 0.0), moved(w, h))
        } else {
            (moved(rest_w, rest_h), (0.0, 0.0))
        };
        let p = Pane::new(at.x + px, at.y + py, w, h);
        let q = Pane::new(at.x + qx, at.y + qy, rest_w, rest_h);
        self.place(x, i, first, p, seats, out);
        self.place(y, j, len - first, q, seats, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: f32 = 16.0 / 9.0;
    const GAP: f32 = 4.0;
    /// The owner's screen without the tiles' bar.
    const SCREEN: Pane = Pane {
        x: 10.0,
        y: 20.0,
        w: 3440.0,
        h: 1404.0,
    };
    const MIXED: [f32; 12] = [
        HD, 0.5625, HD, 1.333, HD, 0.5625, 0.75, HD, 2.35, 1.5, 0.5625, HD,
    ];

    fn at(area: Pane, shapes: &[f32]) -> Vec<Pane> {
        mosaic(area, area, shapes, GAP)
    }

    fn covered(r: &[Pane], area: Pane) -> f32 {
        r.iter().map(|p| p.w * p.h).sum::<f32>() / (area.w * area.h)
    }

    /// Inside the area, apart by the gap or more, each at its own shape: no tile is cut.
    fn check(area: Pane, shapes: &[f32], r: &[Pane], gap: f32) {
        assert_eq!(r.len(), shapes.len());
        let eps = 0.05;
        for (i, (p, a)) in r.iter().zip(shapes).enumerate() {
            assert!(p.w >= 1.0 && p.h >= 1.0, "{i} of {shapes:?}: {p:?}");
            assert!((p.w - p.h * a).abs() < 0.5, "{i} is not {a}: {p:?}");
            assert!(
                p.x >= area.x - eps
                    && p.y >= area.y - eps
                    && p.x + p.w <= area.x + area.w + eps
                    && p.y + p.h <= area.y + area.h + eps,
                "{i} outside: {p:?}"
            );
            for q in &r[i + 1..] {
                let (dx, dy) = (
                    (q.x - p.x - p.w).max(p.x - q.x - q.w),
                    (q.y - p.y - p.h).max(p.y - q.y - q.h),
                );
                assert!(dx.max(dy) >= gap - eps, "{i}: {p:?} {q:?}");
            }
        }
    }

    #[test]
    fn no_tile_is_cut_or_covered_in_any_window() {
        let upright = Pane::new(0.0, 0.0, 1080.0, 1920.0);
        let small = Pane::new(0.0, 0.0, 640.0, 360.0);
        for area in [SCREEN, upright, small] {
            for n in 1..=MIXED.len() {
                check(area, &MIXED[..n], &at(area, &MIXED[..n]), GAP);
                check(area, &vec![HD; n], &at(area, &vec![HD; n]), GAP);
            }
        }
    }

    #[test]
    fn the_tiles_leave_no_room_between_them() {
        // what is not a tile inside the tiles' own box is the gaps and nothing else
        for n in 2..=MIXED.len() {
            let r = at(SCREEN, &MIXED[..n]);
            let left = r.iter().map(|p| p.x).fold(f32::MAX, f32::min);
            let top = r.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            let right = r.iter().map(|p| p.x + p.w).fold(0.0, f32::max);
            let bottom = r.iter().map(|p| p.y + p.h).fold(0.0, f32::max);
            let (w, h) = (right - left, bottom - top);
            // each of the n - 1 cuts is a gap long as the box at the most
            let gaps = GAP * w.max(h) * (n as f32 - 1.0);
            let bare = w * h - r.iter().map(|p| p.w * p.h).sum::<f32>();
            assert!(bare <= gaps, "{n}: {bare} bare, {gaps} in gaps");
            // and the box touches two edges of the window
            assert!(
                (w - SCREEN.w).abs() < 0.1 || (h - SCREEN.h).abs() < 0.1,
                "{n}: {w} x {h}"
            );
        }
    }

    #[test]
    fn mixed_shapes_cover_more_than_the_other_layouts() {
        use crate::collage::{layout, Layout};
        for n in [4, 6, 8, 12] {
            let mine = covered(&at(SCREEN, &MIXED[..n]), SCREEN);
            for kind in [Layout::Grid, Layout::Centre, Layout::Best] {
                let other = covered(&layout(kind, SCREEN, &MIXED[..n], GAP), SCREEN);
                assert!(mine > other + 0.1, "{n} {kind:?}: {mine} {other}");
            }
        }
        assert!(covered(&at(SCREEN, &MIXED), SCREEN) > 0.95);
    }

    #[test]
    fn the_first_tile_is_the_largest_of_its_shape() {
        for n in 2..=MIXED.len() {
            for shapes in [vec![HD; n], MIXED[..n].to_vec()] {
                let r = at(SCREEN, &shapes);
                let area = |i: usize| r[i].w * r[i].h;
                for i in 0..n {
                    for j in i + 1..n {
                        if shapes[i] == shapes[j] {
                            assert!(area(i) >= area(j) * 0.98, "{n}: {i} and {j}: {r:?}");
                        }
                    }
                }
                // and it sits at the left top
                assert!(r.iter().all(|p| p.x >= r[0].x - 0.1), "{n}: {r:?}");
            }
        }
    }

    #[test]
    fn the_same_shapes_give_the_same_places() {
        let first = at(SCREEN, &MIXED);
        assert_eq!(first, at(SCREEN, &MIXED));
        // a bar of 36 points that hides: the same tree in the larger area
        let whole = Pane::new(SCREEN.x, SCREEN.y, SCREEN.w, SCREEN.h + 36.0);
        let r = mosaic(SCREEN, whole, &MIXED, GAP);
        check(whole, &MIXED, &r, GAP);
        for (a, b) in first.iter().zip(&r) {
            assert!((a.w - b.w).abs() < 0.05 * a.w, "{a:?} {b:?}");
        }
    }

    #[test]
    fn a_window_smaller_than_its_gaps_and_ninety_nine_tiles() {
        assert!(at(SCREEN, &[]).is_empty());
        check(SCREEN, &[0.5], &at(SCREEN, &[0.5]), GAP);
        let many: Vec<f32> = (0..99).map(|i| MIXED[i % 12]).collect();
        let r = at(SCREEN, &many);
        check(SCREEN, &many, &r, GAP);
        assert!(covered(&r, SCREEN) > 0.6);
        let tiny = Pane::new(0.0, 0.0, 60.0, 40.0);
        let r = at(tiny, &MIXED);
        assert_eq!(r.len(), 12);
        assert!(r.iter().all(|p| p.w > 0.0 && p.h > 0.0), "{r:?}");
    }
}
