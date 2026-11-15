//! blik's look in one place (T-309, DESIGN 35.2): the palette's roles as egui colours, the colours
//! that belong to no theme (the checkerboard, the histogram's channels, the first-run sketches, the
//! tree's row states), the type scale, the plates' alphas and the spacing steps. Every paint site in
//! crates/blik/src reads its colours and sizes from here: `tests::no_typed_style_outside_this_module`
//! fails on a `Color32::from_*`, a `FontId::*` or a `RichText` size with a number anywhere else.
//!
//! The values are the ones blik drew with before T-309 named them (the ui-shots set is pixel-equal);
//! the type scale's in-between sizes (12, 14, 15) and the plates' alphas other than 235 are named
//! for the commit that collapses them.

use blik_core::config::Palette;
use eframe::egui::{Color32, FontId};

/// A palette role (RGB bytes from blik-core's `[colors]`) as an egui colour.
pub fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// The text role, on a plate or panel.
pub fn text(p: &Palette) -> Color32 {
    color(p.text)
}

/// The dim text role, a line centred on the canvas.
pub fn dim_text(p: &Palette) -> Color32 {
    color(p.dim_text)
}

// --- the type scale (points at scale 1.0) ---

/// Counters: the tree's picture counts, a swatch's share.
pub const SMALL: f32 = 11.0;
/// The tree's targets line.
pub const CAPTION: f32 = 12.0;
/// Plates, the panel, the tree's rows, the badges.
pub const BODY: f32 = 13.0;
/// The compare strips, a collage cell's line, the crop's size, a drag's label, CULL ARMED.
pub const LABEL: f32 = 14.0;
/// A clip screen's label plate (T-216).
#[cfg(feature = "video")]
pub const TILE_LABEL: f32 = 15.0;
/// A centred message, the IPC text panels, the toolbar's icons.
pub const LARGE: f32 = 18.0;
/// A comic book's mark on its cover in the viewer (T-183; the grid's scales with its cell).
pub const BOOK_MARK: f32 = 16.0;

/// Words at `size`.
pub fn prop(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Numbers, keys and paths at `size`.
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

// --- plates ---

/// The plates' alpha (D-150): the status line's, the book plate's, the `i` panel's (T-304).
pub const PLATE_ALPHA: u8 = 235;
/// The tree's drag label (its own blue plate).
pub const DRAG_ALPHA: u8 = 220;
/// The compare strips' black plate.
pub const STRIP_ALPHA: u8 = 200;
/// The IPC text panels' black plate (T-063).
pub const OSD_ALPHA: u8 = 170;

/// A plate's fill: the palette's panel colour at the plates' alpha.
pub fn plate(p: &Palette) -> Color32 {
    plate_on(p.panel_background)
}

/// A plate's fill on the panel colour `rgb` (a caller that holds the role, not the palette).
pub fn plate_on([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, PLATE_ALPHA)
}

/// The compare strips' plate.
pub const STRIP_PLATE: Color32 = Color32::from_black_alpha(STRIP_ALPHA);
/// The IPC text panels' plate.
pub const OSD_PLATE: Color32 = Color32::from_black_alpha(OSD_ALPHA);
/// The IPC text panels' text.
pub const OSD_TEXT: Color32 = Color32::from_gray(240);
/// The tree's drag label plate.
pub const DRAG_PLATE: Color32 = Color32::from_rgba_unmultiplied_const(30, 90, 160, DRAG_ALPHA);

// --- shades over a picture ---

/// The 1 px shadow under a badge's text, readable over any picture.
pub const SHADOW: Color32 = Color32::from_black_alpha(200);
/// The crop's outside, dimmed.
pub const CROP_DIM: Color32 = Color32::from_black_alpha(120);
/// A video cell's play mark: its disc and its triangle (D-186).
pub const PLAY_DISC: Color32 = Color32::from_black_alpha(0xa0);
pub const PLAY_GLYPH: Color32 = Color32::from_gray(0xee);

// --- lines in amber that are not the status line's alert ---

/// The viewer's note under a picture: a damaged JPEG, its colour profile.
pub const NOTE: Color32 = Color32::from_rgb(255, 190, 60);
/// A plugin panel's error line in the `i` overlay (the histogram's, the swatches').
#[cfg(feature = "wasm")]
pub const PANEL_ERROR: Color32 = Color32::from_rgb(255, 190, 80);
/// A prompt's refusal under its field (the shrink dialog).
pub const PROMPT_ERROR: Color32 = Color32::from_rgb(255, 120, 90);

// --- cells that wait or failed ---

/// A grid cell whose thumbnail is still on its way.
pub const THUMB_WAITING: Color32 = Color32::from_gray(0x2a);
/// A grid cell whose thumbnail failed: its fill and its cross.
pub const THUMB_FAILED: Color32 = Color32::from_rgb(0x3a, 0x22, 0x22);
pub const THUMB_FAILED_CROSS: Color32 = Color32::from_rgb(0xb0, 0x40, 0x40);
/// A collage cell still waiting for its picture or its video's still.
pub const COLLAGE_WAITING: Color32 = Color32::from_gray(30);
/// A collage cell's line ("...", "cannot decode").
pub const COLLAGE_LINE: Color32 = Color32::from_gray(160);
/// The compare strips' text (the accent marks the lit parts).
pub const STRIP_TEXT: Color32 = Color32::from_gray(210);
/// A clip screen's label ink (T-216).
#[cfg(feature = "video")]
pub const TILE_INK: Color32 = Color32::from_rgb(0xe8, 0xe8, 0xe8);

// --- the tree's rows ---

/// A row's name, a recent folder that exists.
pub const TREE_ROW: Color32 = Color32::from_gray(220);
/// The header and the counts while the tree is not focused.
pub const TREE_FAINT: Color32 = Color32::from_gray(140);
/// A folder's caret.
pub const TREE_CARET: Color32 = Color32::from_gray(150);
/// A folder on another file system.
pub const TREE_OTHER_FS: Color32 = Color32::from_gray(130);
/// The cursor's frame while the tree is not focused.
pub const TREE_CURSOR_IDLE: Color32 = Color32::from_gray(120);
/// A recent folder that is gone.
pub const TREE_GONE: Color32 = Color32::from_gray(110);
/// The row under the pointer.
pub const TREE_HOVER: Color32 = Color32::from_gray(45);
/// The row a drag would drop on.
pub const TREE_DROP: Color32 = Color32::from_rgb(0x28, 0x5a, 0x32);
/// A folder that cannot be read.
pub const TREE_UNREADABLE: Color32 = Color32::from_rgb(0xc8, 0x5a, 0x5a);

// --- the first-run question's window sketches ---

pub const SKETCH_FRAME: Color32 = Color32::from_gray(150);
pub const SKETCH_MENU: Color32 = Color32::from_gray(110);
pub const SKETCH_TOOLS: Color32 = Color32::from_gray(170);
pub const SKETCH_PICTURE: Color32 = Color32::from_rgb(70, 110, 150);

// --- data colours, the same in every theme ---

/// The checkerboard behind a transparent picture (D-083).
pub const CHECKER_DARK: Color32 = Color32::from_gray(0x66);
pub const CHECKER_LIGHT: Color32 = Color32::from_gray(0x99);
/// The histogram's channels (T-098).
#[cfg(feature = "wasm")]
pub const HIST_RED: Color32 = Color32::from_rgb(240, 90, 90);
#[cfg(feature = "wasm")]
pub const HIST_GREEN: Color32 = Color32::from_rgb(90, 220, 110);
#[cfg(feature = "wasm")]
pub const HIST_BLUE: Color32 = Color32::from_rgb(100, 150, 255);
/// A swatch's share on a light swatch and on a dark one (T-103).
#[cfg(feature = "wasm")]
pub const SWATCH_INK_DARK: Color32 = Color32::from_gray(20);
#[cfg(feature = "wasm")]
pub const SWATCH_INK_LIGHT: Color32 = Color32::from_gray(235);

/// A swatch's own colour.
#[cfg(feature = "wasm")]
pub fn swatch([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// A picture fading out at alpha `a` (the collage's page turn).
pub fn fade(a: u8) -> Color32 {
    Color32::from_white_alpha(a)
}

// --- spacing, in steps of 4 px (the web KB's A5) ---

/// One step.
pub const STEP: f32 = 4.0;
/// A plate's or panel's padding (two steps).
pub const PAD: f32 = 2.0 * STEP;
/// A plate's distance from the window's edge.
pub const MARGIN: f32 = 10.0;

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// A call that types a colour or a font size: its opening up to its name's end; the scan then
    /// skips to the call's `(` (every `Color32::from_*` constructor, each `FontId` one).
    const TYPED: [&str; 3] = ["Color32::from_", "FontId::", ".size("];

    /// The places in `src` where a typed call takes a number as its first argument, as `line: text`.
    fn typed_numbers(src: &str) -> Vec<String> {
        let mut out = Vec::new();
        for (n, line) in src.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for call in TYPED {
                let mut rest = code;
                while let Some(at) = rest.find(call) {
                    rest = rest.get(at + call.len()..).unwrap_or("");
                    // `.size(` holds its `(`; the others end before a constructor's name
                    let name_end = if call.ends_with('(') {
                        0
                    } else {
                        rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                            .unwrap_or(rest.len())
                    };
                    let after = rest.get(name_end..).unwrap_or("");
                    let after = if call.ends_with('(') {
                        format!("({after}")
                    } else {
                        after.to_string()
                    };
                    if let Some(args) = after.strip_prefix('(') {
                        if args.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                            out.push(format!("{}: {}", n + 1, line.trim()));
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn the_scan_sees_a_typed_number() {
        assert_eq!(
            typed_numbers("let c = egui::Color32::from_gray(140);").len(),
            1
        );
        assert_eq!(typed_numbers("f(FontId::monospace( 13.0), x)").len(), 1);
        assert_eq!(typed_numbers("RichText::new(g).size(18.0)").len(), 1);
        assert!(typed_numbers("FontId::monospace(style::BODY)").is_empty());
        assert!(typed_numbers("Color32::from_rgb(r, g, b)").is_empty());
        assert!(typed_numbers("// Color32::from_gray(1) in a comment").is_empty());
        assert_eq!(
            typed_numbers("Color32::from_rgba_unmultiplied_const(1, 2, 3, 4)").len(),
            1
        );
        assert_eq!(typed_numbers("egui::FontId::new(13.0, family)").len(), 1);
    }

    #[test]
    fn no_typed_style_outside_this_module() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files: Vec<_> = std::fs::read_dir(&src)
            .expect("crates/blik/src")
            .map(|e| e.expect("entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "rs"))
            .collect();
        files.sort();
        assert!(
            files.len() > 10,
            "{} files in {}",
            files.len(),
            src.display()
        );
        let mut found = Vec::new();
        for f in files {
            if f.file_name().is_some_and(|n| n == "style.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&f).expect("read");
            for hit in typed_numbers(&text) {
                found.push(format!(
                    "{}:{hit}",
                    f.file_name().unwrap().to_string_lossy()
                ));
            }
        }
        assert!(
            found.is_empty(),
            "a colour or size typed outside style.rs:\n{}",
            found.join("\n")
        );
    }
}
