//! The crop mode (v0.6, DESIGN sec 5; 45.4, D-427): a frame dragged over the picture, written without loss.
//! alt+c starts it, at once or when the picture is decoded; while it is up a line at the bottom says what
//! the file will be: size, shape and place.

use std::path::Path;

use blik_core::edit_undo::SystemTrash;
use blik_core::{crop_grid, write_crop_undoable, CropRect, ItemId};
use eframe::egui;

use crate::{color, style, App, EditDone, Mode};

/// What the pointer is doing to the crop rect (coords in display-image pixels, f32 so a slow drag
/// does not accumulate rounding).
enum CropDrag {
    /// Drawing a new rect from this anchor.
    Draw { anchor: (f32, f32) },
    /// Moving the whole rect; `grab` is the pointer offset from the rect origin at press time.
    Grab { grab: (f32, f32), orig: CropRect },
    /// Resizing by a handle: (hx, hy) in {-1, 0, 1} names which edge(s) follow the pointer; the
    /// opposite corner of `orig` stays put.
    Resize { handle: (i8, i8), orig: CropRect },
}

/// Interactive crop mode (v0.6.x, DESIGN sec 5): the rect lives in DISPLAY-image pixels - what is on
/// screen with EXIF orientation and the view rotation applied. Spike S9 pinned that turbojpeg's crop
/// region is exactly that space (destination, after the op), so no coordinate mapping is needed.
pub(crate) struct CropState {
    /// The framed region; None until the first drag.
    rect: Option<CropRect>,
    /// Origin snap grid: the JPEG MCU in display space (edit::crop_grid), (1, 1) for PNG.
    grid: (u32, u32),
    /// Display-space image dimensions (full resolution), for clamping.
    dims: (u32, u32),
    drag: Option<CropDrag>,
    /// The frame and the line last said under `--verbose`.
    said: std::cell::RefCell<[String; 2]>,
}

impl CropState {
    fn say(&self, which: usize, line: String) {
        let said = &mut self.said.borrow_mut()[which];
        if *said != line {
            println!("blik: {line}");
            *said = line;
        }
    }
}

/// Build a float rect (x0, y0, x1, y1) from a drag anchor to the pointer with the satty modifier
/// grammar: Ctrl = square, Shift = snap the aspect to one of `aspects` (`[edit] crop_aspect_ratios`,
/// inverses included, width leads; an empty list does not snap), Alt = centered on the anchor instead
/// of cornered.
fn drag_rect(
    anchor: (f32, f32),
    cur: (f32, f32),
    m: &egui::Modifiers,
    aspects: &[(f32, f32)],
) -> (f32, f32, f32, f32) {
    let mut dx = cur.0 - anchor.0;
    let mut dy = cur.1 - anchor.1;
    let (sx, sy) = (
        if dx < 0.0 { -1.0f32 } else { 1.0 },
        if dy < 0.0 { -1.0f32 } else { 1.0 },
    );
    if m.ctrl || m.command {
        let s = dx.abs().max(dy.abs());
        dx = s * sx;
        dy = s * sy;
    } else if m.shift && !aspects.is_empty() {
        let (adx, ady) = (dx.abs().max(1.0), dy.abs().max(1.0));
        let ratio = adx / ady;
        let mut best = (1.0f32, 1.0f32);
        let mut best_err = f32::INFINITY;
        for &(a, b) in aspects {
            for (a, b) in [(a, b), (b, a)] {
                let err = (ratio.ln() - (a / b).ln()).abs();
                if err < best_err {
                    best_err = err;
                    best = (a, b);
                }
            }
        }
        dy = adx * best.1 / best.0 * sy;
        dx = adx * sx;
    }
    if m.alt {
        (
            anchor.0 - dx.abs(),
            anchor.1 - dy.abs(),
            anchor.0 + dx.abs(),
            anchor.1 + dy.abs(),
        )
    } else {
        (
            anchor.0.min(anchor.0 + dx),
            anchor.1.min(anchor.1 + dy),
            anchor.0.max(anchor.0 + dx),
            anchor.1.max(anchor.1 + dy),
        )
    }
}

/// Clamp a float rect into the image and snap its ORIGIN to the grid (the right/bottom edges stay -
/// turbojpeg only constrains x/y, spike S9 R2). Returns None while the rect is degenerate.
fn clamp_snap(fr: (f32, f32, f32, f32), dims: (u32, u32), grid: (u32, u32)) -> Option<CropRect> {
    let (dw, dh) = (dims.0 as f32, dims.1 as f32);
    let x0 = fr.0.clamp(0.0, dw);
    let y0 = fr.1.clamp(0.0, dh);
    let x1 = fr.2.clamp(0.0, dw);
    let y1 = fr.3.clamp(0.0, dh);
    let (gw, gh) = (grid.0 as f32, grid.1 as f32);
    let sx = ((x0 / gw).round() * gw).clamp(0.0, dw - 1.0);
    let sy = ((y0 / gh).round() * gh).clamp(0.0, dh - 1.0);
    let w = (x1 - sx).round().max(0.0).min(dw - sx);
    let h = (y1 - sy).round().max(0.0).min(dh - sy);
    if w < 1.0 || h < 1.0 {
        return None;
    }
    Some(CropRect {
        x: sx as u32,
        y: sy as u32,
        w: w as u32,
        h: h as u32,
    })
}

/// A frame's shape in the line: the name of the one it has among `aspects` (within 1 %, either way up), a
/// square as 1:1, else the long side for a short side of 1.
fn shape_name(w: u32, h: u32, aspects: &[(f32, f32)]) -> String {
    let has = w as f32 / h.max(1) as f32;
    let square = [(1.0, 1.0)];
    for &(a, b) in aspects.iter().chain(&square) {
        for (a, b) in [(a, b), (b, a)] {
            if (has * b / a - 1.0).abs() < 0.01 {
                return format!("{a}:{b}");
            }
        }
    }
    if has >= 1.0 {
        format!("{has:.2}:1")
    } else {
        format!("1:{:.2}", 1.0 / has)
    }
}

impl App {
    /// Enter crop mode (alt+c, viewer only): an on-disk JPEG/PNG; one that is still decoding starts it when
    /// it is up (D-427). The rect is framed on
    /// the DISPLAY image; `edit::crop_grid` gives the snap grid for the origin (JPEG MCU, 1x1 PNG).
    pub(crate) fn enter_crop(&mut self) {
        if self.crop.is_some() || self.disk_busy() {
            return;
        }
        if self.mode != Mode::Viewer {
            self.alert("crop: only in the picture view");
            return;
        }
        let Some(item) = self.playlist.current() else {
            return;
        };
        let Some(path) = item.source.path().map(Path::to_path_buf) else {
            self.alert("crop needs a file on disk".to_string());
            return;
        };
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        if !matches!(ext.as_str(), "jpg" | "jpeg" | "png") {
            self.alert(format!(
                "crop: only JPEG and PNG, without loss - .{ext} kept as is"
            ));
            return;
        }
        let (id, turn) = (item.id, item.source.turn());
        if !self.picture_is_up(id) {
            self.crop_waits = Some(id);
            self.status =
                Some("crop: starts when the picture is here - Esc ends the wait".to_string());
            if self.verbose {
                println!("blik: crop waits for the picture");
            }
            return;
        }
        let (w, h) = self.tex_dims;
        let dims = if self.view.rotation_quarters % 2 == 1 {
            (h, w)
        } else {
            (w, h)
        };
        let grid = crop_grid(&path, turn.then(self.view.rotation_quarters.into()));
        // the crop's own line stands there now
        self.status = None;
        if self.verbose {
            println!(
                "blik: crop on, {}x{}, grid {}x{}",
                dims.0, dims.1, grid.0, grid.1
            );
        }
        self.crop = Some(CropState {
            rect: None,
            grid,
            dims,
            drag: None,
            said: std::cell::RefCell::default(),
        });
    }

    /// Enter in crop mode: write the framed region to disk and leave the mode. A failure (for
    /// example an unaligned JPEG under a rotated view) keeps the mode up so the user can adjust.
    pub(crate) fn apply_crop(&mut self, ctx: &egui::Context) {
        if self.disk_busy() || self.bulk_busy() {
            return;
        }
        let Some(rect) = self.crop.as_ref().and_then(|c| c.rect) else {
            self.alert("crop: drag to select an area first".to_string());
            return;
        };
        let Some(item) = self.playlist.current() else {
            return;
        };
        let id = item.id;
        let Some(path) = item.source.path().map(Path::to_path_buf) else {
            return;
        };
        let (quarters, policy) = (self.view.rotation_quarters, self.undo_policy);
        let seen = item.source.turn().then(quarters.into());
        let asked = self.answered(id, None);
        self.run_edit(id, quarters, ctx, move || {
            let agreed = &asked.agreed;
            let result = write_crop_undoable(&path, rect, seen, policy, &SystemTrash, agreed);
            EditDone { asked, result }
        });
    }

    /// Crop-mode pointer handling: press starts a draw / grab / handle-resize, drag updates the rect
    /// (modifiers applied live), release ends the gesture. All math in display-image pixels.
    pub(crate) fn crop_pointer(
        &mut self,
        resp: &egui::Response,
        viewport: egui::Rect,
        mods: egui::Modifiers,
    ) {
        let (center, scale) = {
            let Some(cs) = self.crop.as_ref() else { return };
            self.view_transform(viewport, cs.dims)
        };
        let Some(cs) = self.crop.as_mut() else { return };
        let (dw, dh) = (cs.dims.0 as f32, cs.dims.1 as f32);
        let to_img = |p: egui::Pos2| {
            (
                (p.x - center.x) / scale + dw / 2.0,
                (p.y - center.y) / scale + dh / 2.0,
            )
        };
        let to_screen = |x: f32, y: f32| {
            egui::pos2(
                (x - dw / 2.0) * scale + center.x,
                (y - dh / 2.0) * scale + center.y,
            )
        };
        // a middle click that slips a little fits the picture, it draws no new frame
        if resp.drag_started_by(egui::PointerButton::Primary) {
            // egui calls it a drag some pixels after the press; the frame begins at the press
            let press = resp.ctx.input(|i| i.pointer.press_origin());
            if let Some(p) = press.or(resp.interact_pointer_pos()) {
                let ip = to_img(p);
                cs.drag = Some(match cs.rect {
                    Some(r) => {
                        let mut hit = None;
                        for hx in [-1i8, 0, 1] {
                            for hy in [-1i8, 0, 1] {
                                if hx == 0 && hy == 0 {
                                    continue;
                                }
                                let px = match hx {
                                    -1 => r.x as f32,
                                    0 => r.x as f32 + r.w as f32 / 2.0,
                                    _ => (r.x + r.w) as f32,
                                };
                                let py = match hy {
                                    -1 => r.y as f32,
                                    0 => r.y as f32 + r.h as f32 / 2.0,
                                    _ => (r.y + r.h) as f32,
                                };
                                if to_screen(px, py).distance(p) <= 12.0 {
                                    hit = Some((hx, hy));
                                }
                            }
                        }
                        let inside = ip.0 >= r.x as f32
                            && ip.0 < (r.x + r.w) as f32
                            && ip.1 >= r.y as f32
                            && ip.1 < (r.y + r.h) as f32;
                        match hit {
                            Some(handle) => CropDrag::Resize { handle, orig: r },
                            None if inside => CropDrag::Grab {
                                grab: (ip.0 - r.x as f32, ip.1 - r.y as f32),
                                orig: r,
                            },
                            None => CropDrag::Draw { anchor: ip },
                        }
                    }
                    None => CropDrag::Draw { anchor: ip },
                });
            }
        }
        // the release's own place too: it can come in the frame of the last move
        if resp.dragged() || resp.drag_stopped() {
            if let (Some(drag), Some(p)) = (&cs.drag, resp.interact_pointer_pos()) {
                let cur = to_img(p);
                let fr = match drag {
                    CropDrag::Draw { anchor } => drag_rect(*anchor, cur, &mods, &self.crop_aspects),
                    CropDrag::Grab { grab, orig } => {
                        let x0 = (cur.0 - grab.0).clamp(0.0, dw - orig.w as f32);
                        let y0 = (cur.1 - grab.1).clamp(0.0, dh - orig.h as f32);
                        (x0, y0, x0 + orig.w as f32, y0 + orig.h as f32)
                    }
                    CropDrag::Resize { handle, orig } => {
                        let (hx, hy) = *handle;
                        if hx != 0 && hy != 0 {
                            // A corner behaves like drawing from the OPPOSITE corner, so the
                            // modifier grammar applies naturally.
                            let ax = if hx < 0 {
                                (orig.x + orig.w) as f32
                            } else {
                                orig.x as f32
                            };
                            let ay = if hy < 0 {
                                (orig.y + orig.h) as f32
                            } else {
                                orig.y as f32
                            };
                            drag_rect((ax, ay), cur, &mods, &self.crop_aspects)
                        } else if hx != 0 {
                            // Edge: only that edge follows; the other axis keeps its bounds.
                            let ax = if hx < 0 {
                                (orig.x + orig.w) as f32
                            } else {
                                orig.x as f32
                            };
                            (
                                ax.min(cur.0),
                                orig.y as f32,
                                ax.max(cur.0),
                                (orig.y + orig.h) as f32,
                            )
                        } else {
                            let ay = if hy < 0 {
                                (orig.y + orig.h) as f32
                            } else {
                                orig.y as f32
                            };
                            (
                                orig.x as f32,
                                ay.min(cur.1),
                                (orig.x + orig.w) as f32,
                                ay.max(cur.1),
                            )
                        }
                    }
                };
                if let Some(r) = clamp_snap(fr, cs.dims, cs.grid) {
                    cs.rect = Some(r);
                }
            }
        }
        if resp.drag_stopped() {
            cs.drag = None;
        }
    }

    /// Whether the picture on screen is `id`, decoded: right after a step the texture is still the one before.
    fn picture_is_up(&self, id: ItemId) -> bool {
        self.tex_key.map(|k| k.0) == Some(id) && (self.tex.is_some() || self.tiles.is_some())
    }

    /// The crop asked for before its picture was decoded: starts once it is up, forgotten when it cannot
    /// open or another one came.
    pub(crate) fn crop_when_ready(&mut self) {
        let Some(id) = self.crop_waits else { return };
        let gone = self.playlist.current_id() != Some(id) || self.prefetch.error(id).is_some();
        if gone {
            self.end_crop_wait();
        } else if self.picture_is_up(id) {
            self.crop_waits = None;
            self.enter_crop();
        }
    }

    /// Whether a crop was waiting; it is not any more.
    pub(crate) fn end_crop_wait(&mut self) -> bool {
        let waited = self.crop_waits.take().is_some();
        if waited {
            self.status = None;
            if self.verbose {
                println!("blik: crop wait ended");
            }
        }
        waited
    }

    /// Everything outside the frame dimmed, the frame with its handles and thirds. The same geometry as
    /// `crop_pointer`'s (`view_transform`).
    pub(crate) fn draw_crop(&self, painter: &egui::Painter, area: egui::Rect) {
        let Some(cs) = &self.crop else { return };
        let Some(r) = cs.rect else { return };
        let (c, s) = self.view_transform(area, cs.dims);
        let (dw2, dh2) = (cs.dims.0 as f32 / 2.0, cs.dims.1 as f32 / 2.0);
        let ts =
            |x: u32, y: u32| egui::pos2((x as f32 - dw2) * s + c.x, (y as f32 - dh2) * s + c.y);
        let sel = egui::Rect::from_min_max(ts(r.x, r.y), ts(r.x + r.w, r.y + r.h));
        let cut = sel.intersect(area);
        let (l, t, right, b) = (area.min.x, area.min.y, area.max.x, area.max.y);
        for part in [
            egui::Rect::from_x_y_ranges(l..=right, t..=cut.min.y),
            egui::Rect::from_x_y_ranges(l..=right, cut.max.y..=b),
            egui::Rect::from_x_y_ranges(l..=cut.min.x, cut.min.y..=cut.max.y),
            egui::Rect::from_x_y_ranges(cut.max.x..=right, cut.min.y..=cut.max.y),
        ] {
            if part.is_positive() {
                painter.rect_filled(part, 0.0, style::CROP_DIM);
            }
        }
        if self.crop_thirds {
            let line = egui::Stroke::new(1.0, style::CROP_THIRDS);
            for k in [1.0, 2.0] {
                let (x, y) = (sel.width() * k / 3.0, sel.height() * k / 3.0);
                painter.vline(sel.min.x + x, sel.y_range(), line);
                painter.hline(sel.x_range(), sel.min.y + y, line);
            }
        }
        let accent = color(self.palette.accent);
        let edge = egui::Stroke::new(2.0, accent);
        painter.rect_stroke(sel, 0.0, edge, egui::StrokeKind::Outside);
        let (mx, my) = (sel.center().x, sel.center().y);
        for x in [sel.min.x, mx, sel.max.x] {
            for y in [sel.min.y, my, sel.max.y] {
                if (x, y) != (mx, my) {
                    let at = egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(8.0, 8.0));
                    painter.rect_filled(at, 0.0, accent);
                }
            }
        }
        if self.verbose {
            let line = format!(
                "crop frame {}x{} at {},{}, drawn {:.0},{:.0},{:.0},{:.0}",
                r.w,
                r.h,
                r.x,
                r.y,
                sel.min.x,
                sel.min.y,
                sel.width(),
                sel.height()
            );
            cs.say(0, line);
        }
    }

    /// The crop's line at the bottom left of `area`: what the file will be, then the keys. Returns what is
    /// left of `area` above it, for the status line.
    pub(crate) fn draw_crop_line(&self, painter: &egui::Painter, area: egui::Rect) -> egui::Rect {
        let Some(cs) = &self.crop else { return area };
        let p = &self.palette;
        let (ink, dim) = (style::text(p), style::dim_text(p));
        let mut words = vec![("crop".to_string(), color(p.accent))];
        match cs.rect {
            Some(r) => {
                words.push((format!("{} x {}", r.w, r.h), ink));
                words.push((shape_name(r.w, r.h, &self.crop_aspects), ink));
                words.push((format!("at {}, {}", r.x, r.y), dim));
            }
            None => words.push(("drag to select".to_string(), ink)),
        }
        let said: Vec<&str> = words.iter().map(|w| w.0.as_str()).collect();
        if self.verbose {
            cs.say(1, format!("crop line: {}", said.join("; ")));
        }
        for keys in [
            "shift: aspect ratio",
            "ctrl: square",
            "Enter: crop",
            "Esc: cancel",
        ] {
            words.push((keys.to_string(), dim));
        }
        let at = area.left_bottom() + egui::vec2(style::MARGIN, -style::MARGIN);
        let plate = style::plated_words(painter, at, &words, area.width() - 2.0 * style::MARGIN, p);
        area.with_max_y(plate.min.y)
    }
}

#[cfg(test)]
mod tests {
    use super::shape_name;

    #[test]
    fn a_frame_is_named_by_its_shape() {
        let known = [(4.0, 3.0), (3.0, 2.0), (16.0, 9.0)];
        assert_eq!(shape_name(2208, 1240, &known), "16:9");
        assert_eq!(shape_name(1240, 2208, &known), "9:16", "turned");
        assert_eq!(shape_name(600, 600, &[]), "1:1");
        assert_eq!(shape_name(2000, 1000, &known), "2.00:1");
        assert_eq!(shape_name(1000, 2500, &known), "1:2.50");
        // a pixel off, as the JPEG grid leaves it, is still that shape
        assert_eq!(shape_name(1200, 805, &known), "3:2");
    }
}
