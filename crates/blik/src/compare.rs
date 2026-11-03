//! The compare view's front-end (T-051, D-136, DESIGN 17): opening and closing it, its commands, the
//! reference pane, the blink and the two strips. The geometry (split, cells, the linked view) lives in
//! blik-core's `compare`.

use eframe::egui;

use blik_core::compare::{self, Compare, Pane};
use blik_core::{base_scale, Command, ItemId, Mode};

use crate::{color, draw_image_quad, human_bytes, texture_of, App};

/// Points of the one-line strip under each pane.
pub(crate) const STRIP_H: f32 = 22.0;

fn to_rect(p: Pane) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(p.x, p.y), egui::vec2(p.w, p.h))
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
            self.alert("compare works in the viewer (Enter)".to_string());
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
            "compare: d / Esc closes, x swaps, shift+x new reference, hold b blinks, v flips, \
             shift+d unlinks, z same pixel"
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
            "compare pairs: pair 1 of {}; next / prev move both panes, d / Esc closes, x swaps, \
             hold b blinks, z same pixel",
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

    /// Compare closed (by `d` / Esc, or because its reference left the list): one pane again.
    fn compare_end(&mut self, why: String) {
        self.compare = None;
        self.compare_blink = None;
        self.ref_tex = None;
        self.ref_tex_key = None;
        self.compare_facts.clear();
        self.status = Some(why);
        self.refocus();
        if self.verbose {
            println!("blik: compare off");
        }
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
            self.alert(format!("{}: compare is off (d opens it)", cmd.name()));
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
            Command::CompareBlink => {} // the key loop records the held key (compare_blink)
            Command::CompareFlip => {
                c.split = Some(self.compare_split.flipped());
            }
            Command::CompareLink => {
                c.linked = !c.linked;
                self.status = Some(if c.linked {
                    format!("compare linked ({})", c.link.label())
                } else {
                    "compare unlinked: the reference keeps its view (x to move it)".to_string()
                });
            }
            Command::CompareLinkMode => {
                c.link = c.link.toggled();
                c.linked = true;
                self.status = Some(format!("compare linked ({})", c.link.label()));
            }
            _ => {}
        }
    }

    /// Where `go(next)` really lands while comparing: never on the reference (one step further the
    /// same way, or no move at the list's end).
    pub(crate) fn compare_skip(&self, next: usize) -> usize {
        let Some(c) = &self.compare else {
            return next;
        };
        let cur = self.playlist.cursor();
        if self.playlist.items().get(next).map(|it| it.id) != Some(c.reference) {
            return next;
        }
        let beyond = if next >= cur {
            next.checked_add(1)
        } else {
            next.checked_sub(1)
        };
        beyond.filter(|i| *i < self.playlist.len()).unwrap_or(cur)
    }

    /// Once a frame before drawing: the reference left the list (trashed after a swap, a new list over
    /// IPC) = compare closes; the cursor landed on the reference (a cull, an undo) = the active pane
    /// moves to a neighbour.
    pub(crate) fn compare_fix(&mut self) {
        let Some(c) = &self.compare else {
            return;
        };
        let reference = c.reference;
        if self.playlist.index_of(reference).is_none() {
            return self.compare_end("compare closed: its reference left the list".to_string());
        }
        self.compare_pairs_hold();
        if self.playlist.current_id() == Some(reference) {
            let (at, len) = (self.playlist.cursor(), self.playlist.len());
            if len < 2 {
                return self.compare_end("compare closed: one picture left".to_string());
            }
            let next = if at + 1 < len { at + 1 } else { at - 1 };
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

    /// The two cells inside `rect` (active first) and the split they use, or None outside compare.
    pub(crate) fn compare_cells(&mut self, rect: egui::Rect) -> Option<[compare::Cell; 2]> {
        let c = self.compare.as_ref()?;
        let dims = |id: Option<ItemId>| {
            id.and_then(|id| self.prefetch.get(id))
                .map(|r| r.full_dims)
                .unwrap_or((3, 2))
        };
        let act = dims(self.playlist.current_id());
        let refd = dims(Some(c.reference));
        let area = Pane::new(rect.min.x, rect.min.y, rect.width(), rect.height());
        let split = c
            .split
            .unwrap_or_else(|| compare::auto_split(area, STRIP_H, act, refd));
        self.compare_split = split;
        Some(compare::cells(area, split, STRIP_H))
    }

    /// The reference pane, the blink and both strips, after the active pane is drawn. `act` is the
    /// active picture's dims when decoded.
    pub(crate) fn draw_compare(
        &mut self,
        painter: &egui::Painter,
        cells: [compare::Cell; 2],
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
        let [act_cell, ref_cell] = cells.map(|c| (to_rect(c.picture), to_rect(c.strip)));
        // --- the reference's texture ---
        let ready = self.prefetch.get(reference);
        let ref_dims = ready.as_ref().map(|r| r.full_dims);
        if let Some(r) = &ready {
            let fidx = r.frames.frame_at(self.elapsed_ms());
            let key = (reference, fidx, r.is_full);
            if self.ref_tex_key != Some(key) || self.ref_tex.is_none() {
                let (tex, _) = texture_of(
                    ctx,
                    "reference",
                    &r.frames.frames[fidx].image,
                    self.max_tex,
                    self.want_nearest,
                );
                self.ref_tex = Some(tex);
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
            if self.compare_blink.is_some() {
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
                Some(e) => format!("reference: {e}"),
                None => "decoding the reference ...".to_string(),
            };
            painter.text(
                ref_cell.0.center(),
                egui::Align2::CENTER_CENTER,
                msg,
                egui::FontId::proportional(18.0),
                egui::Color32::from_gray(180),
            );
        }
        // --- the strips ---
        let act_id = self.playlist.current_id();
        let blink = self.compare_blink.is_some();
        let a = act_id.map(|id| self.facts(id));
        let r = self.facts(reference);
        let px = |d: Option<(u32, u32)>| d.map(|(w, h)| w as u64 * h as u64);
        let (a_px, r_px) = (px(act), px(ref_dims));
        let (a_b, r_b) = (a.as_ref().and_then(|f| f.0), r.0);
        let bigger = |x: Option<u64>, y: Option<u64>| matches!((x, y), (Some(x), Some(y)) if x > y);
        if let Some(id) = act_id {
            let badge = if blink {
                "ACTIVE (blink: REF)"
            } else {
                "ACTIVE"
            };
            let (bytes, taken) = a.clone().unwrap_or_default();
            let lit = (bigger(a_px, r_px), bigger(a_b, r_b));
            self.draw_strip(painter, act_cell.1, badge, id, act, bytes, taken, lit);
        }
        let lit = (bigger(r_px, a_px), bigger(r_b, a_b));
        self.draw_strip(
            painter, ref_cell.1, "REF", reference, ref_dims, r.0, r.1, lit,
        );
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
        let [tw, th] = tex.size();
        if (w as f32 * scale * ppp) > tw as f32 + 0.5 || (h as f32 * scale * ppp) > th as f32 + 0.5
        {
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
        if self.compare_facts.len() >= 4 {
            self.compare_facts.remove(0);
        }
        self.compare_facts.push(Facts {
            id,
            bytes,
            taken: taken.clone(),
        });
        (bytes, taken)
    }

    /// One strip: the badge, the name, WxH, the file size and the date taken; `lit` = (WxH, size) larger
    /// than the other picture's, drawn in the accent colour.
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
        painter.rect_filled(strip, 0.0, egui::Color32::from_black_alpha(200));
        let font = egui::FontId::proportional(14.0);
        let plain = egui::Color32::from_gray(210);
        let accent = color(self.palette.accent);
        let mut job = egui::text::LayoutJob::default();
        let mut add = |text: String, c: egui::Color32| {
            job.append(
                &text,
                0.0,
                egui::TextFormat {
                    font_id: font.clone(),
                    color: c,
                    ..Default::default()
                },
            );
        };
        add(format!("{badge}   "), accent);
        let name = self
            .playlist
            .get(id)
            .map(|it| it.source.label())
            .unwrap_or_default();
        add(format!("{name}   "), plain);
        if let Some((w, h)) = dims {
            add(format!("{w} x {h}   "), if lit.0 { accent } else { plain });
        }
        if let Some(b) = bytes {
            add(
                format!("{}   ", human_bytes(b)),
                if lit.1 { accent } else { plain },
            );
        }
        if let Some(t) = taken {
            add(t, plain);
        }
        job.wrap.max_width = strip.width() - 12.0;
        job.wrap.max_rows = 1;
        let galley = painter.layout_job(job);
        let pos = egui::pos2(strip.min.x + 6.0, strip.center().y - galley.size().y / 2.0);
        painter.with_clip_rect(strip).galley(pos, galley, plain);
    }
}
