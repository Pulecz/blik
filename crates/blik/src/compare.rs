//! The compare view's front-end (T-051, D-136, DESIGN 17): opening and closing it, its commands, the
//! reference pane, the blink and the two strips. The geometry (split, cells, the linked view) lives in
//! blik-core's `compare`.

use std::collections::HashSet;

use eframe::egui;

use blik_core::compare::{self, Compare, Pane};
use blik_core::prefetch::Ready;
use blik_core::tone::Tone;
use blik_core::{base_scale, Command, ItemId, Mode};

use crate::{color, draw_image_quad, style, texture_of, App};
use blik_core::colour::Space;

/// Points of the one-line strip under each pane.
pub(crate) const STRIP_H: f32 = 26.0;

fn to_rect(p: Pane) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(p.x, p.y), egui::vec2(p.w, p.h))
}

/// What the texture of a picture beside the current one was made of: a pane of compare, a cell of the collage, the second
/// page of a spread. Another key, another texture (T-624: the decode's size and the hard pixels were not in it, so a pane
/// kept what a small window had needed).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct PaneKey {
    pub(crate) id: ItemId,
    frame: usize,
    px: (u32, u32),
    /// Each pixel a square: past 200 %.
    hard: bool,
    /// The space of the window its pixels are for (T-527).
    space: Space,
}

impl PaneKey {
    pub(crate) fn of(id: ItemId, frame: usize, r: &Ready, hard: bool, space: Space) -> PaneKey {
        PaneKey {
            id,
            frame,
            px: r.cached_dims(),
            hard,
            space,
        }
    }

    /// The texture of `r`, whose key this is.
    pub(crate) fn texture(
        &self,
        ctx: &egui::Context,
        what: &str,
        r: &Ready,
        max_tex: u32,
        tone: Tone,
    ) -> egui::TextureHandle {
        let img = &r.frames.frames[self.frame].image;
        let space = self.space.unless(r.space());
        texture_of(ctx, what, img, max_tex, self.hard, space, tone).0
    }
}

/// What a strip shows of one picture, read once per picture: its file size and the date taken.
pub(crate) struct Facts {
    id: ItemId,
    bytes: Option<u64>,
    taken: Option<String>,
}

impl App {
    /// `d`: open with the shown picture as the reference (exactly two marked = that pair, the first one
    /// active), or close.
    pub(crate) fn compare_toggle(&mut self) {
        if self.compare.take().is_some() {
            self.compare_end("compare closed".to_string());
            return;
        }
        if self.mode != Mode::Viewer {
            self.alert("compare: only in the picture view (Enter)".to_string());
            return;
        }
        let len = self.playlist.len();
        let Some(cur_id) = self.playlist.current_id().filter(|_| len >= 2) else {
            self.alert("compare needs two pictures".to_string());
            return;
        };
        let marked = self.playlist.action_targets();
        let (active, reference) = if self.playlist.marked_count() == 2 {
            (marked[0], marked[1])
        } else {
            let cur = self.playlist.cursor();
            let next = if cur + 1 < len { cur + 1 } else { cur - 1 };
            (self.playlist.items()[next].id, cur_id)
        };
        self.slideshow = false;
        self.crop = None;
        self.compare = Some(Compare::new(reference));
        self.view.reset();
        if let Some(i) = self.playlist.index_of(active) {
            self.go(i);
        }
        self.refocus();
        self.status = Some(
            "compare:  hold b: the other picture   x swaps   z same scale   ? all shortcuts"
                .to_string(),
        );
        if self.verbose {
            println!("blik: compare on");
        }
    }

    /// Open the list as compare pairs (T-159, D-217): pictures 1-2 the first pair, 2 active and 1 the
    /// reference, 3-4 the next. Refused (the list untouched by this) for an odd count or while the
    /// collage is up; the caller checks the count before it replaces the list.
    pub(crate) fn compare_pairs_start(&mut self) -> Result<(), String> {
        let len = self.playlist.len();
        if len < 2 || !len.is_multiple_of(2) {
            return Err(format!(
                "compare pairs need an even count of pictures, got {len}"
            ));
        }
        if self.collage.is_some() {
            return Err("compare pairs: close the collage first (w)".to_string());
        }
        self.mode = Mode::Viewer;
        self.slideshow = false;
        self.crop = None;
        self.compare_blink = None;
        let mut c = Compare::new(self.playlist.items()[0].id);
        c.pairs = true;
        self.compare = Some(c);
        self.ref_tex_key = None;
        self.view.reset();
        self.playlist.go(1);
        self.on_current_changed();
        self.status = Some(format!(
            "compare pairs:  pair 1 of {}, next / prev move both   hold b: the other picture   \
             x swaps   ? all shortcuts",
            len / 2
        ));
        if self.verbose {
            println!("blik: compare on (pairs {})", len / 2);
        }
        Ok(())
    }

    /// Pairs hold while the two panes show one pair (2k, 2k + 1) of an even list; a cull or a changed
    /// list ends them with a status line, compare stays (T-159). Checked once a frame and before every
    /// pair step (a list change and a step can arrive in one frame over IPC). True while pairs are on.
    fn compare_pairs_hold(&mut self) -> bool {
        let Some(c) = self.compare.as_ref().filter(|c| c.pairs) else {
            return false;
        };
        let (cur, len) = (self.playlist.cursor(), self.playlist.len());
        let held = self
            .playlist
            .index_of(c.reference)
            .is_some_and(|ri| len.is_multiple_of(2) && ri / 2 == cur / 2 && ri != cur);
        if !held {
            if let Some(c) = self.compare.as_mut() {
                c.pairs = false;
            }
            self.status =
                Some("compare pairs ended: the list changed (compare stays, d closes)".to_string());
            if self.verbose {
                println!("blik: compare pairs ended");
            }
        }
        held
    }

    /// Pairs mode: a navigation to `asked` moves both panes to its pair; the reference is set here
    /// and the active pane's index returned. None outside pairs mode.
    pub(crate) fn compare_pairs_target(&mut self, asked: usize) -> Option<usize> {
        if !self.compare_pairs_hold() {
            return None;
        }
        let len = self.playlist.len();
        let c = self.compare.as_mut()?;
        let (active, reference) = compare::pair_target(self.playlist.cursor(), asked, len);
        let ref_id = self.playlist.items().get(reference)?.id;
        if c.reference != ref_id {
            c.reference = ref_id;
            self.ref_tex_key = None;
            self.status = Some(format!("pair {} of {}", active / 2 + 1, len / 2));
        }
        Some(active)
    }

    /// The files of `ids` changed: no texture of a picture beside the current one is theirs any more, nor what its strip
    /// says (T-624).
    pub(crate) fn panes_edited(&mut self, ids: &HashSet<ItemId>) {
        let theirs = |k: &Option<PaneKey>| k.is_some_and(|k| ids.contains(&k.id));
        if theirs(&self.ref_tex_key) {
            self.ref_tex_key = None;
        }
        if theirs(&self.spread_tex_key) {
            self.spread_tex_key = None;
        }
        self.pin_tex.retain(|(k, _)| !ids.contains(&k.id));
        self.cell_tex.retain(|id, _| !ids.contains(id));
        self.compare_facts.retain(|f| !ids.contains(&f.id));
    }

    /// Compare closed (by `d` / Esc, or because its reference left the list): one pane again.
    fn compare_end(&mut self, why: String) {
        self.compare = None;
        self.compare_blink = None;
        self.ref_tex = None;
        self.ref_tex_key = None;
        self.pin_tex.clear();
        self.compare_facts.clear();
        self.status = Some(why);
        self.refocus();
        if self.verbose {
            println!("blik: compare off");
        }
    }

    /// The other picture shows in the active pane: its key or its button is held down.
    pub(crate) fn compare_blinks(&self) -> bool {
        self.compare_blink.is_some() || self.compare_held
    }

    /// The compare view's own commands (the `[keys.compare]` table). Without compare they only say so.
    pub(crate) fn compare_command(&mut self, cmd: Command) {
        if cmd == Command::CompareToggle {
            return self.compare_toggle();
        }
        let Some(cur) = self.playlist.current_id() else {
            return;
        };
        let Some(c) = self.compare.as_mut() else {
            self.alert(format!("{}: compare is closed (d opens it)", cmd.name()));
            return;
        };
        match cmd {
            Command::CompareSwap => {
                let reference = std::mem::replace(&mut c.reference, cur);
                let ref_view = std::mem::replace(&mut c.view, self.view);
                self.view = ref_view;
                if let Some(i) = self.playlist.index_of(reference) {
                    self.playlist.go(i);
                    self.on_current_changed();
                }
                self.ref_tex_key = None;
            }
            Command::ComparePromote => {
                if c.pairs {
                    // a new reference of the user's own: the list is no longer read as pairs
                    c.pairs = false;
                    self.status = Some("compare pairs ended: one reference again".to_string());
                }
                c.reference = cur;
                c.view = self.view;
                self.ref_tex_key = None;
                let (at, len) = (self.playlist.cursor(), self.playlist.len());
                // the active pane moves on: forward, or back from the last picture
                let next = if at + 1 < len {
                    at + 1
                } else {
                    at.saturating_sub(1)
                };
                self.go(next);
                self.refocus();
            }
            // the key loop recorded the held key (compare_blink)
            Command::CompareBlink if self.compare_blink.is_some() => {}
            Command::CompareBlink => {
                self.alert("the other picture shows while the key is held down")
            }
            Command::CompareFlip => {
                c.split = Some(self.compare_split.flipped());
            }
            Command::CompareLink => {
                c.linked = !c.linked;
                self.status = Some(if c.linked {
                    format!("compare: zoom synchronized ({})", c.link.label())
                } else {
                    "compare: zoom not synchronized, the reference stays as it is (x swaps them)"
                        .to_string()
                });
            }
            Command::CompareLinkMode => {
                c.link = c.link.toggled();
                c.linked = true;
                self.status = Some(format!("compare: zoom synchronized ({})", c.link.label()));
            }
            Command::ComparePin | Command::CompareUnpin | Command::CompareNextPane if c.pairs => {
                self.alert("compare pairs show two panes (x swaps them)".to_string());
            }
            Command::ComparePin => {
                if let Err(e) = c.pin(cur, self.view) {
                    self.alert(e);
                    return;
                }
                let n = c.panes();
                // the active pane moves on, past the held pictures
                match self.compare_free_near(self.playlist.cursor()) {
                    Some(i) => self.go(i),
                    None => {
                        // nothing left to riffle: the pin goes back
                        if let Some(c) = self.compare.as_mut() {
                            c.drop_held(cur);
                        }
                        self.alert("compare: no picture left for the active pane".to_string());
                        return;
                    }
                }
                self.refocus();
                self.compare_said(n);
            }
            Command::CompareUnpin => match c.drop_active(cur, self.view) {
                Err(e) => self.alert(e),
                Ok((id, view)) => {
                    let n = c.panes();
                    self.compare_take(id, view);
                    self.compare_said(n);
                }
            },
            Command::CompareNextPane => {
                let (id, view) = c.next_pane(cur, self.view);
                let n = c.panes();
                self.compare_take(id, view);
                self.compare_said(n);
            }
            _ => {}
        }
    }

    /// The picture `id` at `view` is the active pane's now (ctrl+tab, shift+a).
    fn compare_take(&mut self, id: ItemId, view: blik_core::ViewState) {
        self.view = view;
        self.ref_tex_key = None;
        if let Some(i) = self.playlist.index_of(id) {
            self.playlist.go(i);
            self.on_current_changed();
        }
    }

    /// The status line and `--verbose` after the panes changed: how many, which slot is active.
    fn compare_said(&mut self, n: usize) {
        let slot = self.compare.as_ref().map_or(0, |c| c.slots[0]);
        self.status = Some(format!(
            "compare: {n} panes, the active one is pane {} (a pins, shift+a closes, ctrl+tab \
             the next)",
            slot + 1
        ));
        if self.verbose {
            println!("blik: compare panes {n} active slot {slot}");
        }
    }

    /// The nearest index from `at` (forward first, then back) whose picture no other pane holds.
    fn compare_free_near(&self, at: usize) -> Option<usize> {
        let held = self.compare.as_ref().map(Compare::held).unwrap_or_default();
        let items = self.playlist.items();
        let free = |i: usize| items.get(i).is_some_and(|it| !held.contains(&it.id));
        (at + 1..items.len())
            .find(|&i| free(i))
            .or_else(|| (0..at).rev().find(|&i| free(i)))
    }

    /// Where `go(next)` really lands while comparing: never on the reference (one step further the
    /// same way, or no move at the list's end).
    pub(crate) fn compare_skip(&self, next: usize) -> usize {
        let Some(c) = &self.compare else {
            return next;
        };
        let cur = self.playlist.cursor();
        let held = c.held();
        let is_held = |i: usize| {
            self.playlist
                .items()
                .get(i)
                .is_some_and(|it| held.contains(&it.id))
        };
        let mut at = next;
        while is_held(at) {
            let beyond = if next >= cur {
                at.checked_add(1)
            } else {
                at.checked_sub(1)
            };
            match beyond.filter(|i| *i < self.playlist.len()) {
                Some(i) => at = i,
                None => return cur,
            }
        }
        at
    }

    /// Once a frame before drawing: the reference left the list (trashed after a swap, a new list over
    /// IPC) = compare closes; the cursor landed on the reference (a cull, an undo) = the active pane
    /// moves to a neighbour.
    pub(crate) fn compare_fix(&mut self) {
        let Some(c) = &self.compare else {
            return;
        };
        let gone: Vec<ItemId> = c
            .held()
            .into_iter()
            .filter(|id| self.playlist.index_of(*id).is_none())
            .collect();
        for id in gone {
            // a pin that left closes its pane; the reference's place goes to the first pin
            let kept = self.compare.as_mut().is_some_and(|c| c.drop_held(id));
            if !kept {
                return self.compare_end("compare closed: its reference left the list".to_string());
            }
        }
        let Some(c) = &self.compare else {
            return;
        };
        let held = c.held();
        self.compare_pairs_hold();
        if self
            .playlist
            .current_id()
            .is_some_and(|id| held.contains(&id))
        {
            if self.playlist.len() < 2 {
                return self.compare_end("compare closed: one picture left".to_string());
            }
            let Some(next) = self.compare_free_near(self.playlist.cursor()) else {
                return self.compare_end(
                    "compare closed: no picture left for the active pane".to_string(),
                );
            };
            self.playlist.go(next);
            self.on_current_changed();
        }
    }

    /// The ids a cull key acts on: the active picture only while comparing (D-136), else the marked set
    /// or the current picture.
    pub(crate) fn cull_ids(&self) -> Vec<ItemId> {
        if self.compare.is_some() {
            self.playlist.current_id().into_iter().collect()
        } else {
            self.playlist.action_targets()
        }
    }

    /// The cells inside `rect` in role order (the active pane's, the reference's, then each pin's),
    /// each in its slot of the layout, or None outside compare.
    pub(crate) fn compare_cells(&mut self, rect: egui::Rect) -> Option<Vec<compare::Cell>> {
        let c = self.compare.as_ref()?;
        let dims = |id: Option<ItemId>| {
            id.and_then(|id| self.prefetch.get(id))
                .map(|r| r.full_dims)
                .unwrap_or((3, 2))
        };
        let n = c.panes();
        let mut by_slot = vec![(3, 2); n];
        by_slot[c.slots[0]] = dims(self.playlist.current_id());
        for (role, id) in c.held().into_iter().enumerate() {
            by_slot[c.slots[role + 1]] = dims(Some(id));
        }
        let area = Pane::new(rect.min.x, rect.min.y, rect.width(), rect.height());
        let split = c
            .split
            .unwrap_or_else(|| compare::auto_split_of(area, STRIP_H, &by_slot));
        self.compare_split = split;
        let cells = compare::layout(area, split, STRIP_H, n);
        Some(c.slots.iter().map(|s| cells[*s]).collect())
    }

    /// The decoded picture of a pane; one past sRGB only in a window of its space.
    fn pane_ready(&self, id: ItemId) -> Option<blik_core::prefetch::Ready> {
        self.prefetch
            .get(id)
            .filter(|r| [Space::Srgb, self.wide.in_this_frame()].contains(&r.space()))
    }

    /// The reference pane, the blink and both strips, after the active pane is drawn. `act` is the
    /// active picture's dims when decoded.
    pub(crate) fn draw_compare(
        &mut self,
        painter: &egui::Painter,
        cells: Vec<compare::Cell>,
        act: Option<(u32, u32)>,
        ctx: &egui::Context,
    ) {
        let Some(reference) = self.compare.as_ref().map(|c| c.reference) else {
            return;
        };
        // The blink key held? (released, or the window lost it: back to the active picture)
        if let Some(k) = self.compare_blink {
            let held = ctx.input(|i| {
                i.keys_down
                    .iter()
                    .any(|e| crate::to_core_key(*e) == Some(k))
            });
            if !held {
                self.compare_blink = None;
            }
        }
        let rects: Vec<(egui::Rect, egui::Rect)> = cells
            .iter()
            .map(|c| (to_rect(c.picture), to_rect(c.strip)))
            .collect();
        let (act_cell, ref_cell) = (rects[0], rects[1]);
        // --- the reference's texture ---
        let ready = self.pane_ready(reference);
        let ref_dims = ready.as_ref().map(|r| r.full_dims);
        if let Some(r) = &ready {
            let fidx = r.frames.frame_at(self.elapsed_ms());
            let space = self.wide.in_this_frame();
            let key = PaneKey::of(reference, fidx, r, self.want_nearest, space);
            if self.ref_tex_key != Some(key) || self.ref_tex.is_none() {
                self.ref_tex = Some(key.texture(ctx, "reference", r, self.max_tex, self.tone));
                self.ref_tex_key = Some(key);
            }
        }
        // --- the reference's view follows the active one while linked ---
        let pane = |r: egui::Rect| (r.width(), r.height());
        if let (Some(c), Some(a), Some(rd)) = (self.compare.as_mut(), act, ref_dims) {
            c.follow(&self.view, a, pane(act_cell.0), rd, pane(ref_cell.0));
        }
        let ref_view = self.compare.as_ref().map(|c| c.view).unwrap_or_default();
        if let (Some(tex), Some(rd)) = (self.ref_tex.clone(), ref_dims) {
            self.draw_ref(painter, &tex, rd, &ref_view, ref_cell.0, reference);
            // Blink: the reference in the active pane's place, at the view it would have there.
            if self.compare_blinks() {
                let view = match (self.compare.as_ref(), act) {
                    (Some(c), Some(a)) if c.linked => compare::linked_view(
                        &self.view,
                        a,
                        pane(act_cell.0),
                        rd,
                        pane(act_cell.0),
                        c.link,
                    ),
                    _ => ref_view,
                };
                painter.rect_filled(act_cell.0, 0.0, color(self.palette.background));
                self.draw_ref(painter, &tex, rd, &view, act_cell.0, reference);
            }
        } else {
            let msg = match self.prefetch.error(reference) {
                Some(e) => Some(format!("reference: {e}")),
                None => {
                    (self.waits.note(reference)).then(|| "decoding the reference ...".to_string())
                }
            };
            if let Some(msg) = msg {
                style::plated(
                    painter,
                    ref_cell.0.center(),
                    egui::Align2::CENTER_CENTER,
                    msg,
                    style::prop(style::LARGE),
                    style::dim_text(&self.palette),
                    &self.palette,
                );
            }
        }
        // --- the strips ---
        let act_id = self.playlist.current_id();
        let blink = self.compare_blinks();
        let a = act_id.map(|id| self.facts(id));
        let r = self.facts(reference);
        let px = |d: Option<(u32, u32)>| d.map(|(w, h)| w as u64 * h as u64);
        let (a_px, r_px) = (px(act), px(ref_dims));
        let (a_b, r_b) = (a.as_ref().and_then(|f| f.0), r.0);
        let bigger = |x: Option<u64>, y: Option<u64>| matches!((x, y), (Some(x), Some(y)) if x > y);
        if let Some(id) = act_id {
            let badge = if blink {
                "active (the reference shows)"
            } else {
                "active"
            };
            let (bytes, taken) = a.clone().unwrap_or_default();
            let lit = (bigger(a_px, r_px), bigger(a_b, r_b));
            self.draw_strip(painter, act_cell.1, badge, id, act, bytes, taken, lit);
        }
        let lit = (bigger(r_px, a_px), bigger(r_b, a_b));
        self.draw_strip(
            painter,
            ref_cell.1,
            "reference",
            reference,
            ref_dims,
            r.0,
            r.1,
            lit,
        );
        // --- the pinned panes (T-331): each as the reference is drawn, its strip lit against the
        // active picture ---
        let pins: Vec<ItemId> = self
            .compare
            .as_ref()
            .map(|c| c.pins.iter().map(|p| p.id).collect())
            .unwrap_or_default();
        self.pin_tex.retain(|(k, _)| pins.contains(&k.id));
        for (i, id) in pins.into_iter().enumerate() {
            let Some(cell) = rects.get(2 + i).copied() else {
                continue;
            };
            let ready = self.pane_ready(id);
            let dims = ready.as_ref().map(|r| r.full_dims);
            if let Some(r) = &ready {
                let fidx = r.frames.frame_at(self.elapsed_ms());
                let space = self.wide.in_this_frame();
                let key = PaneKey::of(id, fidx, r, self.want_nearest, space);
                if !self.pin_tex.iter().any(|(k, _)| *k == key) {
                    let tex = key.texture(ctx, "pin", r, self.max_tex, self.tone);
                    self.pin_tex.retain(|(k, _)| k.id != id);
                    self.pin_tex.push((key, tex));
                }
            }
            if let (Some(c), Some(a), Some(d)) = (self.compare.as_mut(), act, dims) {
                c.follow_pin(i, &self.view, a, pane(act_cell.0), d, pane(cell.0));
            }
            let view = self
                .compare
                .as_ref()
                .and_then(|c| c.pins.get(i).map(|p| p.view))
                .unwrap_or_default();
            let tex = self
                .pin_tex
                .iter()
                .find(|(k, _)| k.id == id)
                .map(|(_, t)| t.clone());
            match (tex, dims) {
                (Some(tex), Some(d)) => self.draw_ref(painter, &tex, d, &view, cell.0, id),
                _ => {
                    let msg = match self.prefetch.error(id) {
                        Some(e) => Some(format!("pane {}: {e}", i + 3)),
                        None => (self.waits.note(id)).then(|| "decoding ...".to_string()),
                    };
                    if let Some(msg) = msg {
                        style::plated(
                            painter,
                            cell.0.center(),
                            egui::Align2::CENTER_CENTER,
                            msg,
                            style::prop(style::LARGE),
                            style::dim_text(&self.palette),
                            &self.palette,
                        );
                    }
                }
            }
            let f = self.facts(id);
            let p_b = f.0;
            let lit = (bigger(px(dims), a_px), bigger(p_b, a_b));
            self.draw_strip(painter, cell.1, "pinned", id, dims, f.0, f.1, lit);
        }
    }

    /// One picture drawn into `pane` at `view`, clipped to the pane; asks for the full decode when the
    /// view needs more pixels than the cached fit copy holds.
    fn draw_ref(
        &self,
        painter: &egui::Painter,
        tex: &egui::TextureHandle,
        (w, h): (u32, u32),
        view: &blik_core::ViewState,
        pane: egui::Rect,
        id: ItemId,
    ) {
        let (fw, fh) = if view.rotation_swaps_axes() {
            (h, w)
        } else {
            (w, h)
        };
        let scale = base_scale(view.mode, fw, fh, pane.width(), pane.height()) * view.zoom;
        let ppp = painter.ctx().pixels_per_point();
        // a texture smaller than the window needs is soon another one (T-166), as in `place`
        let ([tw, th], fit) = (tex.resolution(), self.limits.wanted(w, h));
        let have = (fit.0.max(tw as u32), fit.1.max(th as u32));
        let need = (w as f32 * scale * ppp, h as f32 * scale * ppp);
        if need.0 > have.0 as f32 + 0.5 || need.1 > have.1 as f32 + 0.5 {
            self.prefetch.want_full(id);
        }
        let half = egui::vec2(w as f32, h as f32) * (scale * 0.5);
        let center = pane.center() + egui::vec2(view.pan.0, view.pan.1);
        let angle = view.rotation_quarters as f32 * std::f32::consts::FRAC_PI_2;
        let clipped = painter.with_clip_rect(pane);
        draw_image_quad(
            &clipped,
            tex.id(),
            center,
            half,
            angle,
            egui::pos2(1.0, 1.0),
        );
    }

    /// File size and date taken of `id`, read once and kept for the two shown pictures.
    fn facts(&mut self, id: ItemId) -> (Option<u64>, Option<String>) {
        if let Some(f) = self.compare_facts.iter().find(|f| f.id == id) {
            return (f.bytes, f.taken.clone());
        }
        let path = self.playlist.get(id).and_then(|it| it.source.path());
        let bytes = path
            .as_ref()
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| m.len());
        let taken = path
            .as_ref()
            .and_then(|p| blik_core::organize::capture_date(p))
            .map(|d| {
                format!(
                    "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                    d.year, d.month, d.day, d.hour, d.minute, d.second
                )
            });
        if self.compare_facts.len() >= 8 {
            self.compare_facts.remove(0);
        }
        self.compare_facts.push(Facts {
            id,
            bytes,
            taken: taken.clone(),
        });
        (bytes, taken)
    }

    /// One strip in the panel's colour: the badge, the name, WxH, the file size and the date taken. The
    /// active one stands under a line in the accent colour (COMP-A, D-428); `lit` = (WxH, size) larger than
    /// the other picture's, in full ink with a plus.
    #[allow(clippy::too_many_arguments)]
    fn draw_strip(
        &self,
        painter: &egui::Painter,
        strip: egui::Rect,
        badge: &str,
        id: ItemId,
        dims: Option<(u32, u32)>,
        bytes: Option<u64>,
        taken: Option<String>,
        lit: (bool, bool),
    ) {
        let p = &self.palette;
        let active = badge.starts_with("active");
        let (ink, dim, accent) = (style::text(p), style::dim_text(p), color(p.accent));
        painter.rect_filled(strip, 0.0, color(p.panel_background));
        let line = strip.with_max_y(strip.min.y + 2.0);
        let line_ink = if active {
            accent
        } else {
            color(p.states(p.panel_background).hover)
        };
        painter.rect_filled(line, 0.0, line_ink);
        let mut job = egui::text::LayoutJob::default();
        let mut words: Vec<String> = Vec::new();
        let mut add = |text: &str, c: egui::Color32| {
            let gap = if job.text.is_empty() { 0.0 } else { 14.0 };
            job.append(
                text,
                gap,
                egui::TextFormat::simple(style::prop(style::BODY), c),
            );
            words.push(text.to_string());
        };
        add(badge, if active { accent } else { dim });
        let name = self.playlist.get(id).map(|it| it.source.label());
        add(&name.unwrap_or_default(), ink);
        let size = dims.map(|(w, h)| (format!("{w} x {h}"), lit.0));
        let bytes = bytes.map(|b| (blik_core::units::bytes(b), lit.1));
        for (value, larger) in [size, bytes].into_iter().flatten() {
            if larger {
                add(&format!("{value} +"), ink);
            } else {
                add(&value, dim);
            }
        }
        if let Some(t) = taken {
            add(&t, dim);
        }
        if self.verbose {
            let ppp = painter.ctx().pixels_per_point();
            let [x, y, w, h] = [strip.min.x, strip.min.y, strip.width(), strip.height()]
                .map(|v| (v * ppp).round());
            let said = format!("{x},{y},{w},{h}: {}", words.join(" | "));
            let key = egui::Id::unique(("compare_strip", strip.min.x as i64, strip.min.y as i64));
            let before: Option<String> = painter.ctx().data(|d| d.get_temp(key));
            if before.as_ref() != Some(&said) {
                println!("blik: compare strip at {said}");
                painter.ctx().data_mut(|d| d.insert_temp(key, said));
            }
        }
        job.wrap.max_width = strip.width() - 20.0;
        job.wrap.max_rows = 1;
        let galley = painter.layout_job(job);
        let mid = strip.center().y + 1.0;
        let pos = egui::pos2(strip.min.x + 10.0, mid - galley.size().y / 2.0);
        painter.with_clip_rect(strip).galley(pos, galley, ink);
    }
}
