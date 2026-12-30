//! The `i` panel (T-506, D-425, DESIGN 45.1) of a picture, a video, a tile and the grid's cell: the name and
//! the place on top, then two groups of rows, each value with its field's name at its left; under them, on
//! the same plate, the histogram, the colours and the loupe. The config's lists say which fields there are;
//! where each stands is said here.

use eframe::egui;

use blik_core::config::Palette;
use blik_core::source::Source;
use blik_core::{InfoField, VideoInfoField};

use crate::{fit, style};

/// What a line is about.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Of {
    Picture(InfoField),
    /// A plugin's line, under this name.
    Plugin(&'static str),
    #[cfg_attr(not(feature = "video"), allow(dead_code))]
    Video(VideoInfoField),
}

/// The panel's lines in the config's order, each in its long form ("taken 2017-09-03 16:59:09").
pub(crate) type Lines = Vec<(Of, String)>;

/// The lines as `--verbose` prints them.
pub(crate) fn said(lines: &Lines) -> String {
    let words: Vec<&str> = lines.iter().map(|(_, l)| l.as_str()).collect();
    words.join(" | ")
}

/// The panel's words, put where they stand.
#[derive(Default, PartialEq, Debug)]
pub(crate) struct Panel {
    title: Option<String>,
    place: Option<String>,
    groups: [Vec<(&'static str, String)>; 2],
}

/// A row: its group, its place there, a value's place in it, and its name.
type Spot = (usize, u8, u8, &'static str);

fn spot(of: Of) -> Spot {
    use InfoField as P;
    use VideoInfoField as V;
    match of {
        Of::Picture(P::Name | P::Index | P::Path) | Of::Video(V::Name | V::Index) => (0, 0, 0, ""),
        // the shot
        Of::Picture(P::Taken) => (0, 0, 0, "taken"),
        Of::Picture(P::MTime) => (0, 1, 0, "file date"),
        Of::Picture(P::Camera) => (0, 2, 0, "camera"),
        Of::Picture(P::Exposure) => (0, 3, 0, "exposure"),
        Of::Picture(P::Aperture) => (0, 3, 1, "exposure"),
        Of::Picture(P::Iso) => (0, 3, 2, "exposure"),
        Of::Picture(P::Lens) => (0, 4, 0, "lens"),
        Of::Picture(P::Focal) => (0, 4, 1, "lens"),
        Of::Picture(P::Rating) => (0, 5, 0, "rating"),
        Of::Picture(P::Label) => (0, 6, 0, "label"),
        // the file and how it shows
        Of::Picture(P::Dims) => (1, 0, 0, "size"),
        Of::Picture(P::Size) => (1, 0, 1, "size"),
        Of::Picture(P::Format) => (1, 0, 2, "size"),
        Of::Picture(P::Zoom) => (1, 1, 0, "shown at"),
        Of::Picture(P::Rotation) => (1, 1, 1, "shown at"),
        Of::Picture(P::Frame) => (1, 2, 0, "frame"),
        Of::Picture(P::Colour) => (1, 3, 0, "colour"),
        Of::Picture(P::Plugins) => (1, 9, 0, "plugins"),
        Of::Plugin(name) => match name {
            "xmp" => (0, 7, 0, name),
            "quality" => (1, 4, 0, name),
            "light" => (1, 5, 0, name),
            _ => (1, 6, 0, name),
        },
        Of::Video(V::Dims) => (0, 0, 0, "size"),
        Of::Video(V::Size) => (0, 0, 1, "size"),
        Of::Video(V::Format) => (0, 0, 2, "size"),
        Of::Video(V::MTime) => (0, 1, 0, "file date"),
        Of::Video(V::Time) => (1, 0, 0, "time"),
        Of::Video(V::Fps) => (1, 1, 0, "rate"),
        Of::Video(V::Bitrate) => (1, 1, 1, "rate"),
        Of::Video(V::Audio) => (1, 2, 0, "audio"),
        Of::Video(V::Hwdec) => (1, 3, 0, "decoder"),
        Of::Video(V::Colour) => (1, 4, 0, "colour"),
    }
}

/// A line without the words its name says already.
fn value(name: &str, line: &str) -> String {
    let word = match name {
        "taken" => "taken ",
        "rating" => "rated ",
        "label" => "label ",
        "colour" => "colour: ",
        "frame" => "frame ",
        "rate" => "video ",
        "audio" => "audio ",
        "decoder" => "hwdec ",
        "tilt" => "tilted ",
        "shake" => "shake ",
        "phone" => "phone processing: ",
        "xmp" => "XMP: ",
        _ => "",
    };
    let line = line.strip_prefix(word).unwrap_or(line);
    // a plugin's error names the plugin
    let line = line
        .strip_prefix(name)
        .and_then(|l| l.strip_prefix(": "))
        .unwrap_or(line);
    match name {
        "size" => line.strip_suffix(" px").unwrap_or(line).to_string(),
        "frame" => line.replacen('/', " of ", 1),
        "quality" => brisque(line),
        _ => line.to_string(),
    }
}

/// The brisque plugin's line without its scale and its tenths, never cut between the word and the number.
fn brisque(line: &str) -> String {
    let score = line
        .strip_prefix("BRISQUE ")
        .and_then(|l| l.split(' ').next())
        .and_then(|n| n.parse::<f32>().ok());
    score.map_or_else(|| line.to_string(), |n| format!("BRISQUE\u{a0}{n:.0}"))
}

/// The assess plugin's line in two: what says how sharp and noisy, and what says how bright.
fn halves(line: &str) -> (String, String) {
    let light = |p: &&str| {
        ["mean ", "blown ", "crushed "]
            .iter()
            .any(|w| p.starts_with(w))
    };
    let (b, a): (Vec<&str>, Vec<&str>) = line.split(", ").partition(light);
    (a.join(", "), b.join(", "))
}

/// Where a source lies: a file's last two folders, a page's book, a URL's host.
fn folder(src: &Source) -> Option<String> {
    match src.plain() {
        Source::File(p) => {
            let names: Vec<String> = p
                .parent()?
                .components()
                .filter_map(|c| match c {
                    std::path::Component::Normal(n) => Some(n.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect();
            let last = &names[names.len().saturating_sub(2)..];
            (!last.is_empty()).then(|| last.join(" / "))
        }
        Source::Archive { book, .. } => Some(book.file_name()?.to_string_lossy().into_owned()),
        // never the login before it (auditer 2b5dd652)
        Source::Url { .. } => src.host().map(str::to_string),
        Source::Turned { .. } => None, // `plain` is never one
    }
}

impl Panel {
    /// The panel of `lines`. The file's own date stands only for a picture without a taken one, and not
    /// while that is still read (`reading`), so no row comes and goes.
    pub(crate) fn of(lines: &Lines, src: Option<&Source>, reading: bool) -> Panel {
        let mut panel = Panel::default();
        let dated = reading
            || lines
                .iter()
                .any(|(o, _)| *o == Of::Picture(InfoField::Taken));
        let mut rows: Vec<(Spot, String)> = Vec::new();
        let (mut at, mut within) = (None, None);
        for (of, line) in lines {
            match of {
                Of::Picture(InfoField::Name) | Of::Video(VideoInfoField::Name) => {
                    panel.title = Some(line.clone());
                }
                Of::Picture(InfoField::Index) | Of::Video(VideoInfoField::Index) => {
                    at = Some(line.replace('/', " of "));
                }
                Of::Picture(InfoField::Path) => within = src.and_then(folder),
                Of::Picture(InfoField::MTime) if dated => {}
                Of::Plugin("quality") => {
                    let (quality, light) = halves(line);
                    for (name, words) in [("quality", quality), ("light", light)] {
                        if !words.is_empty() {
                            rows.push((spot(Of::Plugin(name)), value(name, &words)));
                        }
                    }
                }
                of => {
                    let s = spot(*of);
                    rows.push((s, value(s.3, line)));
                }
            }
        }
        panel.place = match (at, within) {
            (Some(n), Some(f)) => Some(format!("{n} in {f}")),
            (None, Some(f)) => Some(format!("in {f}")),
            (n, None) => n,
        };
        rows.sort_by_key(|((group, row, part, _), _)| (*group, *row, *part));
        for ((group, _, _, name), words) in rows {
            match panel.groups[group].last_mut() {
                Some((n, v)) if *n == name => *v = format!("{v}, {words}"),
                _ => panel.groups[group].push((name, words)),
            }
        }
        panel
    }

    /// The panel as `--verbose` prints it, a row as "name: value".
    pub(crate) fn said(&self) -> String {
        let head = [&self.title, &self.place].into_iter().flatten().cloned();
        let rows = self
            .groups
            .iter()
            .flatten()
            .map(|(n, v)| format!("{n}: {v}"));
        head.chain(rows).collect::<Vec<_>>().join("; ")
    }

    pub(crate) fn is_empty(&self) -> bool {
        *self == Panel::default()
    }
}

/// The plate's width, where the view has it.
const WIDTH: f32 = 82.0 * style::STEP;
const PAD: f32 = 3.0 * style::STEP;
/// Between two blocks: the head, a group, the histogram, the colours, the loupe.
const GAP: f32 = 2.0 * style::STEP;
/// Between two rows of a group.
const ROW_GAP: f32 = style::STEP;
/// The names' column.
const NAME_W: f32 = 18.0 * style::STEP;
#[cfg(feature = "wasm")]
const HISTOGRAM_H: f32 = 16.0 * style::STEP;
#[cfg(feature = "wasm")]
const SWATCH_H: f32 = 5.0 * style::STEP;
#[cfg(feature = "wasm")]
const SWATCH_GAP: f32 = style::STEP;

/// The plate at the view's top left while its blocks are drawn into it, one under the other: its shape is
/// kept free first and filled in at the end, when its height is known.
pub(crate) struct Drawn {
    plate: egui::layers::ShapeIdx,
    min: egui::Pos2,
    width: f32,
    /// Where the last block ended.
    end: f32,
    ink: egui::Color32,
    faint: egui::Color32,
    line: egui::Color32,
    fill: egui::Color32,
}

impl Drawn {
    pub(crate) fn new(painter: &egui::Painter, view: egui::Rect, p: &Palette) -> Drawn {
        let min = view.min + egui::vec2(style::MARGIN, style::MARGIN);
        Drawn {
            plate: painter.add(egui::Shape::Noop),
            min,
            width: WIDTH
                .min(view.width() - 2.0 * style::MARGIN)
                .max(2.0 * NAME_W),
            end: min.y + PAD,
            ink: style::text(p),
            faint: style::faint_text(p),
            line: style::color(p.states(p.panel_background).divider),
            fill: style::plate_on(p.panel_background),
        }
    }

    /// The next block, `high`: its rectangle, `gap` under the one before.
    fn block(&mut self, high: f32, gap: f32) -> egui::Rect {
        let first = self.end <= self.min.y + PAD;
        let top = self.end + if first { 0.0 } else { gap };
        self.end = top + high;
        egui::Rect::from_min_size(
            egui::pos2(self.min.x + PAD, top),
            egui::vec2(self.width - 2.0 * PAD, high),
        )
    }

    /// The next block, under a line when there is one above it.
    pub(crate) fn part(&mut self, painter: &egui::Painter, high: f32) -> egui::Rect {
        if self.end > self.min.y + PAD {
            let at = self.block(1.0, GAP);
            painter.hline(
                at.x_range(),
                at.center().y,
                egui::Stroke::new(1.0, self.line),
            );
        }
        self.block(high, GAP)
    }

    /// The name, the place and the groups.
    pub(crate) fn text(&mut self, painter: &egui::Painter, panel: &Panel) {
        let inner = self.width - 2.0 * PAD;
        for (words, size, ink) in [
            (&panel.title, style::TITLE, self.ink),
            (&panel.place, style::SUB, self.faint),
        ] {
            let Some(words) = words else { continue };
            let font = style::prop(size);
            let width = |s: &str| painter.layout_no_wrap(s.into(), font.clone(), ink).size().x;
            let words = fit::fit_middle(words, inner, &width);
            let laid = painter.layout_no_wrap(words, font.clone(), ink);
            let at = self.block(laid.size().y, 1.0);
            painter.galley(at.min, laid, ink);
        }
        for group in panel.groups.iter().filter(|g| !g.is_empty()) {
            let font = style::prop(style::BODY);
            let laid: Vec<_> = group
                .iter()
                .map(|(name, words)| {
                    let wide = inner - NAME_W - GAP;
                    (
                        painter.layout_no_wrap((*name).into(), font.clone(), self.faint),
                        painter.layout(words.clone(), font.clone(), self.ink, wide),
                    )
                })
                .collect();
            let high = laid.iter().map(|(_, v)| v.size().y + ROW_GAP).sum::<f32>() - ROW_GAP;
            let at = self.part(painter, high);
            let mut y = at.min.y;
            for (name, words) in laid {
                let step = words.size().y + ROW_GAP;
                painter.galley(egui::pos2(at.min.x, y), name, self.faint);
                painter.galley(egui::pos2(at.min.x + NAME_W + GAP, y), words, self.ink);
                y += step;
            }
        }
    }

    /// A plugin's failure in place of what it draws.
    #[cfg(feature = "wasm")]
    fn failure(&mut self, painter: &egui::Painter, words: String) -> egui::Rect {
        let (font, ink) = (style::prop(style::BODY), style::PANEL_ERROR);
        let laid = painter.layout(words, font, ink, self.width - 2.0 * PAD);
        let at = self.block(laid.size().y, GAP);
        painter.galley(at.min, laid, ink);
        at
    }

    /// The histogram (T-098): red, green and blue as three curves over 256 bins, scaled to the tallest
    /// bin; or the plugin's error.
    #[cfg(feature = "wasm")]
    pub(crate) fn histogram(
        &mut self,
        painter: &egui::Painter,
        res: &Result<blik_core::plugin::Histogram, String>,
    ) {
        let hist = match res {
            Ok(h) => h,
            Err(e) => {
                self.failure(painter, format!("histogram: {e}"));
                return;
            }
        };
        let at = self.block(HISTOGRAM_H, GAP);
        let peak = hist.peak().max(1) as f32;
        for (bins, colour) in [
            (&hist.r, style::HIST_RED),
            (&hist.g, style::HIST_GREEN),
            (&hist.b, style::HIST_BLUE),
        ] {
            let points = bins.iter().enumerate().map(|(i, &c)| {
                let x = at.min.x + i as f32 * at.width() / 255.0;
                egui::pos2(x, at.max.y - c as f32 / peak * at.height())
            });
            let stroke = egui::Stroke::new(1.2, colour);
            painter.add(egui::Shape::line(points.collect(), stroke));
        }
    }

    /// The colours (T-103): one box per dominant colour, the largest share first, its share in it; or the
    /// plugin's error. The first box and the step to the next.
    #[cfg(feature = "wasm")]
    pub(crate) fn swatches(
        &mut self,
        painter: &egui::Painter,
        res: &Result<Vec<blik_core::plugin::Swatch>, String>,
    ) -> Option<(egui::Rect, f32)> {
        let swatches = match res {
            Ok(s) => s,
            Err(e) => {
                self.failure(painter, format!("colours: {e}"));
                return None;
            }
        };
        let at = self.block(SWATCH_H, GAP);
        let wide = (at.width() - 4.0 * SWATCH_GAP) / 5.0;
        let step = wide + SWATCH_GAP;
        let first = at.with_max_x(at.min.x + wide);
        for (k, s) in swatches.iter().enumerate() {
            let bx = first.translate(egui::vec2(k as f32 * step, 0.0));
            let [r, g, b] = s.rgb;
            painter.rect_filled(bx, 3.0, style::swatch(s.rgb));
            // dark text on a light swatch, light on a dark one
            let luma = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
            let ink = if luma > 140.0 {
                style::SWATCH_INK_DARK
            } else {
                style::SWATCH_INK_LIGHT
            };
            painter.text(
                bx.right_center() - egui::vec2(style::STEP, 0.0),
                egui::Align2::RIGHT_CENTER,
                format!("{:.0}%", s.share * 100.0),
                style::prop(style::SMALL),
                ink,
            );
        }
        Some((first, step))
    }

    /// The plate under what was drawn into it, and its rectangle.
    pub(crate) fn finish(self, painter: &egui::Painter) -> egui::Rect {
        let max = egui::pos2(self.min.x + self.width, self.end + PAD);
        let plate = egui::Rect::from_min_max(self.min, max);
        painter.set(self.plate, egui::Shape::rect_filled(plate, 6.0, self.fill));
        plate
    }
}

/// The words alone, on their plate at the top left of `view`: a video's panel, a tile's, the grid's.
pub(crate) fn draw(
    painter: &egui::Painter,
    view: egui::Rect,
    panel: &Panel,
    p: &Palette,
) -> egui::Rect {
    if panel.is_empty() {
        return egui::Rect::from_min_size(view.min, egui::Vec2::ZERO);
    }
    let mut d = Drawn::new(painter, view, p);
    d.text(painter, panel);
    d.finish(painter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use InfoField as P;

    fn lines(of: &[(Of, &str)]) -> Lines {
        of.iter().map(|(o, l)| (*o, l.to_string())).collect()
    }

    /// auditer 2b5dd652: `i` showed the login of an address.
    #[test]
    fn the_folder_of_an_address_is_its_server_alone() {
        let of = |url| folder(&Source::from_arg(url, &Default::default()));
        assert_eq!(
            of("https://me:pw@h.example:8/a/b.jpg").as_deref(),
            Some("h.example:8")
        );
        assert_eq!(
            of("http://me:p/w@h/a.jpg"),
            None,
            "login and server cannot be told apart"
        );
    }

    #[test]
    fn a_picture_s_facts_stand_in_two_named_groups() {
        // the config's order, as the default full list has it
        let l = lines(&[
            (Of::Picture(P::Name), "a.jpg"),
            (Of::Picture(P::Index), "1/10"),
            (Of::Picture(P::Path), "/mnt/nas/Pictures/2024/a.jpg"),
            (Of::Picture(P::Dims), "4864 x 3648 px"),
            (Of::Picture(P::Format), "JPG"),
            (Of::Picture(P::Colour), "colour: no profile"),
            (Of::Picture(P::Size), "7.2 MiB"),
            (Of::Picture(P::MTime), "2026-12-22 10:00:00 UTC"),
            (Of::Picture(P::Zoom), "19 % (fit)"),
            (Of::Picture(P::Rotation), "rotated 90 degrees"),
            (Of::Picture(P::Camera), "Panasonic DMC-FZ1000"),
            (Of::Picture(P::Exposure), "1/400 s"),
            (Of::Picture(P::Aperture), "f/8"),
            (Of::Picture(P::Iso), "ISO 125"),
            (Of::Picture(P::Focal), "18.2 mm (54 mm in 35 mm)"),
            (Of::Picture(P::Taken), "taken 2017-09-03 16:59:09"),
            (Of::Picture(P::Rating), "rated 4 of 5"),
            (
                Of::Plugin("quality"),
                "sharp 446, mean 118, blown 0.3 %, crushed 1.2 %, noise 3 / 3 / 3",
            ),
            (Of::Plugin("quality"), "BRISQUE 12.4 (0 best, 100 worst)"),
        ]);
        let src = Source::File("/mnt/nas/Pictures/2024/a.jpg".into());
        let p = Panel::of(&l, Some(&src), false);
        assert_eq!(p.title.as_deref(), Some("a.jpg"));
        assert_eq!(p.place.as_deref(), Some("1 of 10 in Pictures / 2024"));
        let row = |n: &'static str, v: &str| (n, v.to_string());
        assert_eq!(
            p.groups,
            [
                vec![
                    row("taken", "2017-09-03 16:59:09"),
                    row("camera", "Panasonic DMC-FZ1000"),
                    row("exposure", "1/400 s, f/8, ISO 125"),
                    row("lens", "18.2 mm (54 mm in 35 mm)"),
                    row("rating", "4 of 5"),
                ],
                vec![
                    row("size", "4864 x 3648, 7.2 MiB, JPG"),
                    row("shown at", "19 % (fit), rotated 90 degrees"),
                    row("colour", "no profile"),
                    row("quality", "sharp 446, noise 3 / 3 / 3, BRISQUE\u{a0}12"),
                    row("light", "mean 118, blown 0.3 %, crushed 1.2 %"),
                ],
            ]
        );
    }

    #[test]
    fn the_file_s_date_stands_in_for_a_missing_taken_one_only() {
        let l = lines(&[(Of::Picture(P::MTime), "2026-12-22 10:00:00 UTC")]);
        assert!(Panel::of(&l, None, true).is_empty(), "still reading");
        let p = Panel::of(&l, None, false);
        assert_eq!(p.groups[0][0].0, "file date");
        let mut both = l;
        both.push((Of::Picture(P::Taken), "taken 2017-09-03 16:59:09".into()));
        let p = Panel::of(&both, None, false);
        assert_eq!(p.groups[0].len(), 1);
        assert_eq!(p.groups[0][0].0, "taken");
    }

    #[test]
    fn a_place_is_two_folders_a_book_or_a_host() {
        let at = |p: &str| folder(&Source::File(p.into()));
        assert_eq!(at("/home/user/b/c.jpg").as_deref(), Some("user / b"));
        assert_eq!(at("/b/c.jpg").as_deref(), Some("b"));
        assert_eq!(at("/c.jpg"), None);
        let l = lines(&[(Of::Picture(P::Path), "/b/c.jpg")]);
        let p = Panel::of(&l, Some(&Source::File("/b/c.jpg".into())), false);
        assert_eq!(p.place.as_deref(), Some("in b"));
    }

    #[test]
    fn an_error_and_a_word_the_name_says_lose_it() {
        for (name, line, want) in [
            ("tilt", "tilt: no memory", "no memory"),
            (
                "tilt",
                "tilted 2.3 degrees clockwise",
                "2.3 degrees clockwise",
            ),
            (
                "shake",
                "shake risk: 1/40 s at 50 mm",
                "risk: 1/40 s at 50 mm",
            ),
            ("rating", "rejected", "rejected"),
            ("frame", "frame 3/20 paused", "3 of 20 paused"),
            ("rate", "video 8120 kbps", "8120 kbps"),
        ] {
            assert_eq!(value(name, line), want, "{line}");
        }
        assert_eq!(
            halves("BRISQUE 12.4"),
            ("BRISQUE 12.4".into(), String::new())
        );
    }

    #[test]
    fn a_video_s_facts_take_the_same_shape() {
        use VideoInfoField as V;
        let l = lines(&[
            (Of::Video(V::Name), "clip.mkv"),
            (Of::Video(V::Index), "2/5"),
            (Of::Video(V::Dims), "3840 x 2160 px"),
            (Of::Video(V::Format), "MKV, AV1"),
            (Of::Video(V::Size), "23 MiB"),
            (Of::Video(V::Time), "01:05 / 1:02:05"),
            (Of::Video(V::Fps), "23.976 fps"),
            (Of::Video(V::Bitrate), "video 8120 kbps"),
            (Of::Video(V::Hwdec), "hwdec vaapi"),
        ]);
        let p = Panel::of(&l, None, false);
        assert_eq!(p.place.as_deref(), Some("2 of 5"));
        let row = |n: &'static str, v: &str| (n, v.to_string());
        assert_eq!(
            p.groups,
            [
                vec![row("size", "3840 x 2160, 23 MiB, MKV, AV1")],
                vec![
                    row("time", "01:05 / 1:02:05"),
                    row("rate", "23.976 fps, 8120 kbps"),
                    row("decoder", "vaapi"),
                ],
            ]
        );
    }
}
