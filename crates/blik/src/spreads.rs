//! Two-page spreads' front-end (T-180, D-233, D-241, DESIGN 26.2): `b` / `shift+b`, which page pairs
//! with the cursor's, next / previous by a spread, the position "5-6/24" and the second page's
//! texture. The rule itself lives in blik-core's `spread`.

use std::collections::{HashMap, HashSet};

use eframe::egui;

use blik_core::spread::{self, Page, Spread};
use blik_core::{ItemId, Mode};

use crate::{texture_of, App};

/// The session's spreads while `b` has them on (nothing is stored, D-241).
#[derive(Default)]
pub(crate) struct Spreads {
    /// Pages `shift+b` made show alone.
    shifted: HashSet<ItemId>,
    /// A spread shown: its last page -> its first (a page shown alone -> itself), so going back
    /// returns to each spread as it was seen (D-233).
    seen: HashMap<ItemId, ItemId>,
    /// The pair last reported by `--verbose` (one line a pair).
    said: Option<(ItemId, ItemId)>,
}

/// The second page of a pair on screen: its texture and its size in its own pixels.
pub(crate) struct Partner {
    pub(crate) tex: egui::TextureHandle,
    pub(crate) dims: (u32, u32),
}

impl App {
    /// Spreads apply: on, and the plain viewer (not the grid, compare, the collage or tiles).
    pub(crate) fn spreads_on_screen(&self) -> bool {
        self.spreads.is_some()
            && self.mode == Mode::Viewer
            && self.compare.is_none()
            && self.collage.is_none()
            && !self.tiles_on()
    }

    /// What the rule needs of page `k`: None while it decodes. A video, a comic book in the list, a
    /// page that failed, an animation or a picture past the texture limit is never a still picture.
    fn spread_page(&self, k: usize) -> Option<Page> {
        let it = self.playlist.items().get(k)?;
        let not_still = Some(Page {
            w: 1,
            h: 1,
            still: false,
        });
        if it.source.is_book() || it.source.path().is_some_and(blik_core::scan::is_video) {
            return not_still;
        }
        if self.prefetch.error(it.id).is_some() {
            return not_still;
        }
        let r = self.prefetch.get(it.id)?;
        let img = &r.frames.frames[0].image;
        let still =
            r.frames.frames.len() == 1 && img.width <= self.max_tex && img.height <= self.max_tex;
        let (w, h) = r.full_dims;
        Some(Page { w, h, still })
    }

    fn spread_shifted(&self, k: usize) -> bool {
        let Some(s) = &self.spreads else {
            return false;
        };
        self.playlist
            .items()
            .get(k)
            .is_some_and(|it| s.shifted.contains(&it.id))
    }

    /// The rule at the cursor (Alone when spreads do not apply).
    pub(crate) fn spread_at_cursor(&self) -> Spread {
        if !self.spreads_on_screen() {
            return Spread::Alone(spread::Alone::First);
        }
        spread::forward(
            self.playlist.cursor(),
            self.playlist.len(),
            |k| self.spread_page(k),
            |k| self.spread_shifted(k),
        )
    }

    /// The page paired with the cursor's, when the cursor's spread is a pair.
    pub(crate) fn spread_partner(&self) -> Option<ItemId> {
        (self.spread_at_cursor() == Spread::Pair)
            .then(|| {
                self.playlist
                    .items()
                    .get(self.playlist.cursor() + 1)
                    .map(|it| it.id)
            })
            .flatten()
    }

    /// The spread waits for its second page's size (DESIGN 26.2): drawn as a decode in progress.
    pub(crate) fn spread_pending(&self) -> bool {
        self.spread_at_cursor() == Spread::Unknown
    }

    /// Where next (+1) or previous (-1) goes: by a spread while spreads apply, else by one item.
    pub(crate) fn step_target(&self, dir: isize) -> usize {
        let c = self.playlist.cursor();
        let last = self.playlist.len().saturating_sub(1);
        if self.mode == crate::Mode::Grid && self.grid_layout.shares() {
            // over a folded burst in one step (T-463)
            let to = self.grid_layout.beside(c, dir).min(last);
            return crate::bursts::face(&self.grid_layout, to, c);
        }
        if !self.spreads_on_screen() {
            return if dir > 0 {
                (c + 1).min(last)
            } else {
                c.saturating_sub(1)
            };
        }
        if dir > 0 {
            let len = if self.spread_at_cursor() == Spread::Pair {
                2
            } else {
                1
            };
            return (c + len).min(last);
        }
        let seen = |k: usize| {
            let s = self.spreads.as_ref()?;
            let id = self.playlist.items().get(k)?.id;
            s.seen
                .get(&id)
                .and_then(|first| self.playlist.index_of(*first))
        };
        spread::back(
            c,
            self.playlist.len(),
            |k| self.spread_page(k),
            |k| self.spread_shifted(k),
            seen,
        )
    }

    /// "5-6/24" on a pair (and while its second page decodes), else "5/24".
    pub(crate) fn position_text(&self) -> String {
        let (c, n) = (self.playlist.cursor() + 1, self.playlist.len());
        if self.spread_partner().is_some() || self.spread_pending() {
            format!("{c}-{}/{n}", c + 1)
        } else {
            format!("{c}/{n}")
        }
    }

    /// `b`: spreads on / off for the session.
    pub(crate) fn spread_toggle(&mut self) {
        let line = if self.spreads.take().is_some() {
            self.spread_tex = None;
            self.spread_tex_key = None;
            "spreads off".to_string()
        } else {
            self.spreads = Some(Spreads::default());
            "spreads on - shift+b shifts the pairing by a page".to_string()
        };
        if self.verbose {
            println!("blik: {line}");
        }
        self.status = Some(line);
    }

    /// `shift+b`: a pair's first page shows alone from now on; a page alone by that shift pairs again.
    pub(crate) fn spread_shift(&mut self) {
        if !self.spreads_on_screen() {
            self.alert("spread_shift: spreads are off (b turns them on)".to_string());
            return;
        }
        let Some(id) = self.playlist.current_id() else {
            return;
        };
        let page = self.playlist.cursor() + 1;
        let unshift = self
            .spreads
            .as_ref()
            .is_some_and(|s| s.shifted.contains(&id));
        let line = if unshift {
            if let Some(s) = self.spreads.as_mut() {
                s.shifted.remove(&id);
                s.seen.clear();
            }
            format!("page {page} pairs again")
        } else {
            match self.spread_at_cursor() {
                Spread::Pair => {
                    if let Some(s) = self.spreads.as_mut() {
                        s.shifted.insert(id);
                        // the pairing after this page moves: the pairs seen there no longer hold
                        s.seen.clear();
                    }
                    format!("page {page} shows alone, the pairing after it moves by one page")
                }
                Spread::Alone(why) => format!("page {page} shows alone: {}", why.reason()),
                Spread::Unknown => format!("page {page} is still decoding"),
            }
        };
        if self.verbose {
            println!("blik: spread_shift: {line}");
        }
        self.status = Some(line);
    }

    /// A page shown alone while spreads apply: going back returns to it alone, as it was seen
    /// (without this the rule could pair it with the page before on the way back).
    pub(crate) fn spread_note_alone(&mut self, id: ItemId) {
        if let Some(s) = self.spreads.as_mut() {
            s.seen.insert(id, id);
        }
    }

    /// `alt+b` (T-181, D-242): the list's reading order flipped for the session (a new list starts
    /// from its own ComicInfo.xml again).
    pub(crate) fn reading_order(&mut self) {
        self.rtl = !self.rtl;
        let line = if self.rtl {
            "reading order: right to left (Left goes on)"
        } else {
            "reading order: left to right"
        };
        if self.verbose {
            println!("blik: {line}");
        }
        self.status = Some(line.to_string());
    }

    /// The second page's texture for the pair on screen (uploaded when it changed), and the pair
    /// remembered for going back. None while its decode is not there.
    pub(crate) fn spread_upload(
        &mut self,
        ctx: &egui::Context,
        first: ItemId,
        second: ItemId,
    ) -> Option<Partner> {
        let r = self.ready_srgb(second)?;
        let key = (second, 0usize, r.is_full);
        if self.spread_tex_key != Some(key) || self.spread_tex.is_none() {
            let (tex, _) = texture_of(
                ctx,
                "spread",
                &r.frames.frames[0].image,
                self.max_tex,
                self.want_nearest,
                blik_core::colour::Space::Srgb,
                self.tone,
            );
            self.spread_tex = Some(tex);
            self.spread_tex_key = Some(key);
        }
        let verbose = self.verbose;
        let pos = self.position_text();
        if let Some(s) = self.spreads.as_mut() {
            s.seen.insert(second, first);
            if s.said != Some((first, second)) {
                s.said = Some((first, second));
                if verbose {
                    println!("blik: spread {pos}");
                }
            }
        }
        Some(Partner {
            tex: self.spread_tex.clone()?,
            dims: r.full_dims,
        })
    }
}
