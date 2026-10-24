//! `blik sheet` (T-037, D-097): contact sheets - a folder's photos as a grid of upright
//! thumbnails with the file name under each, one JPEG per page (6 x 8 cells of 256 px by
//! default). Pages, folders and `-r` follow `blik pack` ([`crate::pack::plan`]).
//!
//! No new crate: the label font is Ubuntu Light from `epaint_default_fonts` (already in the
//! binary for the GUI), its glyph outlines come from `skrifa` (egui's font reader) and are filled
//! by `tiny-skia` (resvg's rasterizer).
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use std::path::{Path, PathBuf};

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

use crate::source::Source;
use crate::DecodedImage;

/// The layout of a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub cols: u32,
    pub rows: u32,
    /// Thumbnail box edge in pixels.
    pub size: u32,
    pub labels: bool,
    pub theme: Theme,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            cols: 6,
            rows: 8,
            size: 256,
            labels: true,
            theme: Theme::default(),
        }
    }
}

impl Layout {
    fn pad(&self) -> u32 {
        (self.size / 16).max(4)
    }
    fn font_px(&self) -> f32 {
        (self.size as f32 / 16.0).max(11.0)
    }
    fn label_h(&self) -> u32 {
        if self.labels {
            (self.font_px() * 1.6).ceil() as u32
        } else {
            0
        }
    }
    /// The canvas size of a page holding `n` photos.
    pub fn canvas(&self, n: usize) -> (u32, u32) {
        self.canvas_box(n, self.size)
    }
    /// The canvas size with boxes `box_h` pixels tall (a video's frames share one shape).
    fn canvas_box(&self, n: usize, box_h: u32) -> (u32, u32) {
        let rows = (n as u32).div_ceil(self.cols).clamp(1, self.rows);
        let cols = (n as u32).clamp(1, self.cols);
        let pad = self.pad();
        (
            cols * (self.size + pad) + pad,
            rows * (box_h + self.label_h() + pad) + pad,
        )
    }
    /// Photos per page.
    pub fn per_page(&self) -> usize {
        (self.cols * self.rows) as usize
    }
}

/// The colours of a sheet (T-047, D-099): a preset by name, then `background` / `ink` overridden
/// one by one (`--background`, `[sheet] background`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub background: [u8; 3],
    pub ink: [u8; 3],
    /// A 1 px frame round each thumbnail (`print`), or none.
    pub frame: Option<[u8; 3]>,
}

/// The preset names, the default first.
pub const THEMES: &[&str] = &["dark", "light", "print"];

impl Theme {
    /// The preset called `name` (see [`THEMES`]).
    pub fn preset(name: &str) -> Option<Theme> {
        let (background, ink, frame) = match name {
            "dark" => ([30; 3], [200; 3], None),
            "light" => ([230; 3], [32; 3], None),
            "print" => ([255; 3], [0; 3], Some([180; 3])),
            _ => return None,
        };
        Some(Theme {
            background,
            ink,
            frame,
        })
    }
}

impl Default for Theme {
    fn default() -> Self {
        Theme::preset(THEMES[0]).expect("the default preset exists")
    }
}

/// A colour written `R,G,B` (each 0-255) or `#rrggbb`.
pub fn parse_rgb(s: &str) -> Option<[u8; 3]> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        return Some([byte(0)?, byte(2)?, byte(4)?]);
    }
    let parts: Vec<&str> = s.split(',').map(str::trim).collect();
    match parts.as_slice() {
        [r, g, b] => Some([r.parse().ok()?, g.parse().ok()?, b.parse().ok()?]),
        _ => None,
    }
}

fn opaque(c: [u8; 3]) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(c[0], c[1], c[2], 0xFF)
}

struct Pen<'a> {
    b: &'a mut PathBuilder,
    x: f32,
    y: f32,
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.b.move_to(self.x + x, self.y - y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.b.line_to(self.x + x, self.y - y);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.b
            .quad_to(self.x + cx, self.y - cy, self.x + x, self.y - y);
    }
    fn curve_to(&mut self, c0x: f32, c0y: f32, c1x: f32, c1y: f32, x: f32, y: f32) {
        self.b.cubic_to(
            self.x + c0x,
            self.y - c0y,
            self.x + c1x,
            self.y - c1y,
            self.x + x,
            self.y - y,
        );
    }
    fn close(&mut self) {
        self.b.close();
    }
}

fn font() -> FontRef<'static> {
    FontRef::new(epaint_default_fonts::UBUNTU_LIGHT).expect("the bundled font parses")
}

/// The width of `text` at `px`, in pixels.
fn text_width(font: &FontRef, text: &str, px: f32) -> f32 {
    let (charmap, metrics) = (
        font.charmap(),
        font.glyph_metrics(Size::new(px), LocationRef::default()),
    );
    text.chars()
        .map(|c| {
            charmap
                .map(c)
                .and_then(|g| metrics.advance_width(g))
                .unwrap_or(px / 2.0)
        })
        .sum()
}

/// `text` cut to `max` pixels, ending with "..." when cut.
fn fit_label(font: &FontRef, text: &str, px: f32, max: f32) -> String {
    if text_width(font, text, px) <= max {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let s: String = chars.iter().collect::<String>() + "...";
        if text_width(font, &s, px) <= max {
            return s;
        }
    }
    "...".into()
}

/// Draw `text` with its baseline at (x, y).
fn draw_text(
    canvas: &mut Pixmap,
    font: &FontRef,
    text: &str,
    px: f32,
    (x, y): (f32, f32),
    ink: [u8; 3],
) {
    let (charmap, outlines) = (font.charmap(), font.outline_glyphs());
    let metrics = font.glyph_metrics(Size::new(px), LocationRef::default());
    let mut builder = PathBuilder::new();
    let mut pen_x = x;
    for c in text.chars() {
        let Some(gid) = charmap.map(c) else {
            pen_x += px / 2.0;
            continue;
        };
        if let Some(glyph) = outlines.get(gid) {
            let mut pen = Pen {
                b: &mut builder,
                x: pen_x,
                y,
            };
            let _ = glyph.draw(
                DrawSettings::unhinted(Size::new(px), LocationRef::default()),
                &mut pen,
            );
        }
        pen_x += metrics.advance_width(gid).unwrap_or(px / 2.0);
    }
    if let Some(path) = builder.finish() {
        let mut paint = Paint::default();
        paint.set_color(opaque(ink));
        paint.anti_alias = true;
        canvas.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

/// An upright thumbnail of `path` that fits `size`, or `None` when it does not decode.
fn thumbnail(path: &Path, size: u32) -> Option<DecodedImage> {
    let frames = crate::decode::decode(&Source::File(path.to_path_buf())).ok()?;
    let first = frames.frames.into_iter().next()?.image;
    Some(crate::downscale_to_fit(&first, size))
}

/// Copy `img` onto `canvas` at (x, y), alpha over the canvas.
fn blit(canvas: &mut Pixmap, img: &DecodedImage, x: u32, y: u32) {
    let (cw, ch) = (canvas.width(), canvas.height());
    let data = canvas.data_mut();
    for row in 0..img.height {
        for col in 0..img.width {
            let (dx, dy) = (x + col, y + row);
            if dx >= cw || dy >= ch {
                continue;
            }
            let s = ((row * img.width + col) * 4) as usize;
            let d = ((dy * cw + dx) * 4) as usize;
            let a = u32::from(img.rgba[s + 3]);
            for k in 0..3 {
                let (src, dst) = (u32::from(img.rgba[s + k]), u32::from(data[d + k]));
                data[d + k] = ((src * a + dst * (255 - a) + 127) / 255) as u8;
            }
            data[d + 3] = 255;
        }
    }
}

/// Render one page of `pages` (at most `layout.per_page()`). Returns the RGBA page and how many
/// photos did not decode (their cell stays empty, the name is still written).
pub fn render(pages: &[PathBuf], layout: &Layout, jobs: usize) -> (DecodedImage, usize) {
    let thumbs = par_thumbs(pages, layout.size, jobs);
    let names: Vec<String> = pages
        .iter()
        .map(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
        .collect();
    let cells: Vec<(Option<&DecodedImage>, &str)> = thumbs
        .iter()
        .zip(&names)
        .map(|(t, n)| (t.as_ref(), n.as_str()))
        .collect();
    compose(&cells, layout, layout.size)
}

/// One page of pictures already in memory, each under its own label (a video's frames with their
/// times, T-120); each is fitted into the thumbnail box, and the boxes are only as tall as the
/// tallest picture (a video's 16:9 frames leave no band above their labels). Returns the page
/// and how many cells were empty.
pub fn render_labelled(
    cells: &[(Option<DecodedImage>, String)],
    layout: &Layout,
) -> (DecodedImage, usize) {
    let fitted: Vec<Option<DecodedImage>> = cells
        .iter()
        .map(|(img, _)| {
            img.as_ref()
                .map(|i| crate::downscale_to_fit(i, layout.size))
        })
        .collect();
    let cells: Vec<(Option<&DecodedImage>, &str)> = fitted
        .iter()
        .zip(cells)
        .map(|(t, (_, label))| (t.as_ref(), label.as_str()))
        .collect();
    let box_h = fitted
        .iter()
        .flatten()
        .map(|t| t.height)
        .max()
        .unwrap_or(layout.size)
        .min(layout.size);
    compose(&cells, layout, box_h)
}

/// Draw `cells` (a thumbnail that fits the box, `layout.size` wide and `box_h` tall, or none,
/// and its label) on one page.
fn compose(
    cells: &[(Option<&DecodedImage>, &str)],
    layout: &Layout,
    box_h: u32,
) -> (DecodedImage, usize) {
    let (w, h) = layout.canvas_box(cells.len(), box_h);
    let mut canvas = Pixmap::new(w, h).expect("a non-empty canvas");
    let theme = layout.theme;
    canvas.fill(opaque(theme.background));
    let font = font();
    let (pad, cell_h, px) = (
        layout.pad(),
        box_h + layout.label_h() + layout.pad(),
        layout.font_px(),
    );
    let mut failed = 0;
    for (i, &(thumb, name)) in cells.iter().enumerate() {
        let (c, r) = (i as u32 % layout.cols, i as u32 / layout.cols);
        let (x0, y0) = (pad + c * (layout.size + pad), pad + r * cell_h);
        match thumb {
            Some(t) => {
                let (x, y) = (
                    x0 + (layout.size - t.width) / 2,
                    y0 + box_h.saturating_sub(t.height) / 2,
                );
                if let Some(frame) = theme.frame {
                    // The pad (at least 4 px) leaves room for the 1 px frame outside the photo.
                    let rect = tiny_skia::Rect::from_xywh(
                        x as f32 - 1.0,
                        y as f32 - 1.0,
                        t.width as f32 + 2.0,
                        t.height as f32 + 2.0,
                    );
                    if let Some(rect) = rect {
                        let mut paint = Paint::default();
                        paint.set_color(opaque(frame));
                        canvas.fill_rect(rect, &paint, Transform::identity(), None);
                    }
                }
                blit(&mut canvas, t, x, y);
            }
            None => failed += 1,
        }
        if layout.labels {
            let label = fit_label(&font, name, px, layout.size as f32);
            let tw = text_width(&font, &label, px);
            let baseline = (y0 + box_h) as f32 + px * 1.25;
            draw_text(
                &mut canvas,
                &font,
                &label,
                px,
                (x0 as f32 + (layout.size as f32 - tw) / 2.0, baseline),
                theme.ink,
            );
        }
    }
    (
        DecodedImage {
            width: w,
            height: h,
            rgba: canvas.take(),
        },
        failed,
    )
}

fn par_thumbs(paths: &[PathBuf], size: u32, jobs: usize) -> Vec<Option<DecodedImage>> {
    let workers = match jobs {
        0 => std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(6),
        n => n,
    }
    .clamp(1, paths.len().max(1));
    let chunk = paths.len().div_ceil(workers).max(1);
    std::thread::scope(|s| {
        let handles: Vec<_> = paths
            .chunks(chunk)
            .map(|c| s.spawn(move || c.iter().map(|p| thumbnail(p, size)).collect::<Vec<_>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    })
}

/// The file names of an archive's sheets: `Book-sheet.jpg`, or `Book-sheet-01.jpg` ... when
/// there is more than one page.
pub fn sheet_names(base: &str, pages: usize) -> Vec<String> {
    if pages <= 1 {
        return vec![format!("{base}-sheet.jpg")];
    }
    let width = pages.to_string().len().max(2);
    (1..=pages)
        .map(|i| format!("{base}-sheet-{i:0width$}.jpg"))
        .collect()
}

/// What one sheet run wrote.
#[derive(Debug, Default)]
pub struct Summary {
    pub sheets: Vec<PathBuf>,
    pub photos: usize,
    pub undecodable: usize,
    pub failed: Vec<String>,
}

/// Write the sheets of every archive of `plan` under `out` as JPEG at `quality`. Never replaces a
/// file (` (n)` names, D-019).
pub fn write_all(
    plan: &[crate::pack::Archive],
    layout: &Layout,
    quality: u8,
    out: &Path,
    jobs: usize,
) -> Summary {
    let mut s = Summary::default();
    for archive in plan {
        let base = archive
            .name
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "photos".into());
        let dir = out.join(archive.name.parent().unwrap_or(Path::new("")));
        let chunks: Vec<&[PathBuf]> = archive.pages.chunks(layout.per_page()).collect();
        for (chunk, name) in chunks.iter().zip(sheet_names(&base, chunks.len())) {
            let (img, failed) = render(chunk, layout, jobs);
            s.photos += chunk.len();
            s.undecodable += failed;
            let settings = crate::encode::Settings {
                quality,
                avif_speed: 10,
                webp_lossless: false,
            };
            let written = crate::encode::encode(&img, crate::encode::Format::Jpeg, settings, None)
                .and_then(|e| {
                    std::fs::create_dir_all(&dir)
                        .map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
                    let dest = crate::fileops::unique_dest(&dir, std::ffi::OsStr::new(&name));
                    std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&dest)
                        .and_then(|mut f| std::io::Write::write_all(&mut f, &e.bytes))
                        .map_err(|e| format!("write {}: {e}", dest.display()))?;
                    Ok(dest)
                });
            match written {
                Ok(dest) => s.sheets.push(dest),
                Err(e) => s.failed.push(format!("{name}: {e}")),
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("blik-sheet-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn photo(path: &Path, w: u32, h: u32, rgb: [u8; 3]) {
        image::RgbImage::from_pixel(w, h, image::Rgb(rgb))
            .save(path)
            .unwrap();
    }

    #[test]
    fn layout_sizes_and_page_names() {
        let l = Layout {
            cols: 3,
            rows: 2,
            size: 64,
            labels: true,
            ..Layout::default()
        };
        let pad = 4;
        let label = (11.0f32 * 1.6).ceil() as u32;
        assert_eq!(l.canvas(1), (64 + 2 * pad, 64 + label + 2 * pad));
        assert_eq!(
            l.canvas(5),
            (3 * (64 + pad) + pad, 2 * (64 + label + pad) + pad)
        );
        assert_eq!(
            l.canvas(50),
            l.canvas(6),
            "a page never grows past cols x rows"
        );
        assert_eq!(sheet_names("Book", 1), ["Book-sheet.jpg"]);
        assert_eq!(
            sheet_names("Book", 3),
            [
                "Book-sheet-01.jpg",
                "Book-sheet-02.jpg",
                "Book-sheet-03.jpg"
            ]
        );
    }

    #[test]
    fn labels_are_cut_with_an_ellipsis_and_drawn_in_ink() {
        let font = font();
        let long = "a_really_long_camera_file_name_P1260112.JPG";
        let cut = fit_label(&font, long, 12.0, 100.0);
        assert!(
            cut.ends_with("...") && text_width(&font, &cut, 12.0) <= 100.0,
            "{cut}"
        );
        assert_eq!(fit_label(&font, "a.jpg", 12.0, 100.0), "a.jpg");
        let mut p = Pixmap::new(120, 30).unwrap();
        p.fill(tiny_skia::Color::WHITE);
        draw_text(&mut p, &font, "Hello", 16.0, (4.0, 22.0), [32; 3]);
        let dark = p
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[0] < 128)
            .count();
        assert!(dark > 20, "glyphs are filled: {dark} dark pixels");
    }

    #[test]
    fn a_page_places_thumbnails_and_names_and_counts_failures() {
        let d = scratch("render");
        photo(&d.join("red.png"), 200, 100, [220, 20, 20]);
        photo(&d.join("blue.png"), 100, 200, [20, 20, 220]);
        std::fs::write(d.join("broken.png"), b"not a png").unwrap();
        let l = Layout {
            cols: 3,
            rows: 1,
            size: 64,
            labels: true,
            ..Layout::default()
        };
        let pages = vec![d.join("red.png"), d.join("blue.png"), d.join("broken.png")];
        let l = Layout {
            theme: Theme::preset("light").unwrap(),
            ..l
        };
        let (img, failed) = render(&pages, &l, 2);
        assert_eq!(failed, 1);
        assert_eq!((img.width, img.height), l.canvas(3));
        let at = |x: u32, y: u32| {
            let i = ((y * img.width + x) * 4) as usize;
            [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]]
        };
        assert_eq!(
            at(4 + 32, 4 + 32),
            [220, 20, 20],
            "red thumb centred in cell 1"
        );
        assert_eq!(
            at(4 + 68 + 32, 4 + 32),
            [20, 20, 220],
            "blue thumb in cell 2"
        );
        assert_eq!(
            at(4 + 2 * 68 + 32, 4 + 32)[0],
            230,
            "the broken one leaves its cell empty (the light background)"
        );
        let label_band = (4 + 64..img.height - 4).flat_map(|y| (4..4 + 64).map(move |x| (x, y)));
        assert!(
            label_band.into_iter().any(|(x, y)| at(x, y)[0] < 100),
            "a name under cell 1"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn frames_in_memory_are_fitted_and_labelled() {
        // a video's frames (T-120): bigger than the box, so each is fitted; a missing one is empty
        let frame = |w: u32, h: u32, rgb: [u8; 3]| DecodedImage {
            width: w,
            height: h,
            rgba: (0..w * h)
                .flat_map(|_| [rgb[0], rgb[1], rgb[2], 255])
                .collect(),
        };
        let l = Layout {
            cols: 3,
            rows: 1,
            size: 64,
            labels: true,
            theme: Theme::preset("light").unwrap(),
        };
        let cells = vec![
            (Some(frame(256, 144, [220, 20, 20])), "0:05".to_string()),
            (None, "0:15".to_string()),
            (Some(frame(320, 240, [20, 20, 220])), "0:25".to_string()),
        ];
        let (img, failed) = render_labelled(&cells, &l);
        assert_eq!(failed, 1);
        // fitted: 64 x 36 and 64 x 48, so the boxes are 48 tall, not 64: 3 x (64 + 4) + 4 wide,
        // 48 + an 18 px label + 4 + 4 tall
        assert_eq!((img.width, img.height), (208, 74));
        let at = |x: u32, y: u32| {
            let i = ((y * img.width + x) * 4) as usize;
            [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]]
        };
        assert_eq!(
            at(4 + 32, 4 + 24),
            [220, 20, 20],
            "frame 1 fitted into its cell"
        );
        assert_eq!(
            at(4 + 68 + 32, 4 + 24)[0],
            230,
            "the missing frame leaves its cell empty"
        );
        assert_eq!(at(4 + 2 * 68 + 32, 4 + 24), [20, 20, 220], "frame 3");
        // frame 1 is 36 tall in a 48 box: centred from y 10, so the rows above stay background
        assert_eq!(at(4 + 32, 4 + 2)[0], 230);
        assert_eq!(
            at(4 + 2 * 68 + 32, 4 + 2),
            [20, 20, 220],
            "frame 3 fills its box"
        );
    }

    #[test]
    fn write_all_pages_and_never_replaces() {
        let d = scratch("write");
        let book = d.join("Book");
        std::fs::create_dir_all(&book).unwrap();
        for i in 0..5 {
            photo(&book.join(format!("p{i}.png")), 40, 30, [i * 40, 100, 100]);
        }
        let l = Layout {
            cols: 2,
            rows: 1,
            size: 32,
            labels: false,
            ..Layout::default()
        };
        let plan = crate::pack::plan(std::slice::from_ref(&book), false).unwrap();
        let out = d.join("out");
        let s = write_all(&plan, &l, 85, &out, 1);
        assert_eq!(
            (s.sheets.len(), s.photos, s.undecodable),
            (3, 5, 0),
            "{:?}",
            s.failed
        );
        assert_eq!(s.sheets[0], out.join("Book-sheet-01.jpg"));
        let again = write_all(&plan, &l, 85, &out, 1);
        assert_eq!(again.sheets[0], out.join("Book-sheet-01 (1).jpg"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn themes_colour_the_page_and_print_frames_each_photo() {
        let d = scratch("themes");
        photo(&d.join("red.png"), 40, 40, [220, 20, 20]);
        let pages = vec![d.join("red.png")];
        let corner = |theme: Theme| {
            let l = Layout {
                cols: 1,
                rows: 1,
                size: 64,
                labels: false,
                theme,
            };
            let (img, _) = render(&pages, &l, 1);
            let at = |x: u32, y: u32| {
                let i = ((y * img.width + x) * 4) as usize;
                [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]]
            };
            // The 40 px photo sits centred in the 64 px box at (4 + 12, 4 + 12).
            (at(0, 0), at(15, 15), at(16, 16), at(14, 14))
        };
        assert_eq!(corner(Theme::default()).0, [30; 3], "dark is the default");
        assert_eq!(corner(Theme::preset("light").unwrap()).0, [230; 3]);
        let (bg, frame, photo_px, outside) = corner(Theme::preset("print").unwrap());
        assert_eq!(
            (bg, frame, photo_px, outside),
            ([255; 3], [180; 3], [220, 20, 20], [255; 3]),
            "print: white, a 1 px grey frame just outside the photo"
        );
        assert_eq!(corner(Theme::default()).1, [30; 3], "no frame in dark");
        let custom = Theme {
            background: [1, 2, 3],
            ..Theme::default()
        };
        assert_eq!(corner(custom).0, [1, 2, 3]);
        assert_eq!(Theme::preset("explorer"), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn colours_parse_as_rgb_triples_or_hex() {
        assert_eq!(parse_rgb("230,230,230"), Some([230; 3]));
        assert_eq!(parse_rgb(" 1, 2 ,3 "), Some([1, 2, 3]));
        assert_eq!(parse_rgb("#1e1e1e"), Some([30; 3]));
        for bad in [
            "256,0,0", "1,2", "1,2,3,4", "a,b,c", "#12345", "#gggggg", "",
        ] {
            assert_eq!(parse_rgb(bad), None, "{bad}");
        }
    }
}
