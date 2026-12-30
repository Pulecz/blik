//! The menu bar, the toolbar and the first-run question (T-062, D-124..D-126, D-144), drawn from
//! blik-core's registry (`blik_core::chrome`): every entry runs the same command as its key and shows
//! that key. The toolbar's icons are the Phosphor font (feature `chrome-icons`, egui-phosphor, T-314),
//! added to egui's fonts the first time a bar shows, so `minimal` and the bench never load it.

use blik_core::chrome::{self, Chrome, Item, Menu};
use blik_core::input::{Command, Mode};
use eframe::egui;

use crate::context_menu::Rows;
use crate::style;

use crate::App;

/// The icons' own font family: Phosphor alone, so neither egui's emoji font shadows an icon nor
/// Phosphor's letter glyphs reach ordinary text.
pub(crate) const ICON_FAMILY: &str = "phosphor";

/// Phosphor's regular font from egui-phosphor (D-144; back from D-322's carried copy, T-314), MIT
/// (assets/LICENSE-Phosphor ships with the package). Added in blik's own family, without the crate's
/// downward nudge for icons set inside text: blik draws an icon alone on a button.
#[cfg(feature = "chrome-icons")]
static PHOSPHOR_TTF: &[u8] = egui_phosphor::Variant::Regular.font_bytes();

/// The registry's icon names and their code points, egui-phosphor's constants. A new toolbar icon is
/// one row here; the test below checks each is in the font.
#[cfg(feature = "chrome-icons")]
const GLYPHS: [(&str, &str); 64] = [
    ("caret-left", egui_phosphor::regular::CARET_LEFT),
    ("caret-right", egui_phosphor::regular::CARET_RIGHT),
    (
        "magnifying-glass-minus",
        egui_phosphor::regular::MAGNIFYING_GLASS_MINUS,
    ),
    (
        "magnifying-glass-plus",
        egui_phosphor::regular::MAGNIFYING_GLASS_PLUS,
    ),
    ("arrows-in", egui_phosphor::regular::ARROWS_IN),
    ("arrows-out", egui_phosphor::regular::ARROWS_OUT),
    (
        "arrow-counter-clockwise",
        egui_phosphor::regular::ARROW_COUNTER_CLOCKWISE,
    ),
    ("arrow-clockwise", egui_phosphor::regular::ARROW_CLOCKWISE),
    ("grid-four", egui_phosphor::regular::GRID_FOUR),
    ("wall", egui_phosphor::regular::WALL),
    ("tree-structure", egui_phosphor::regular::TREE_STRUCTURE),
    ("columns", egui_phosphor::regular::COLUMNS),
    ("squares-four", egui_phosphor::regular::SQUARES_FOUR),
    ("play", egui_phosphor::regular::PLAY),
    ("arrow-u-up-left", egui_phosphor::regular::ARROW_U_UP_LEFT),
    ("trash", egui_phosphor::regular::TRASH),
    ("info", egui_phosphor::regular::INFO),
    ("question", egui_phosphor::regular::QUESTION),
    ("book", egui_phosphor::regular::BOOK),
    ("star", egui_phosphor::regular::STAR),
    // the tiles window's bar (T-364, D-358)
    ("layout", egui_phosphor::regular::LAYOUT),
    ("pause", egui_phosphor::regular::PAUSE),
    ("list-numbers", egui_phosphor::regular::LIST_NUMBERS),
    ("speaker-high", egui_phosphor::regular::SPEAKER_HIGH),
    // a video tile strip's muted sound (T-480)
    ("speaker-x", egui_phosphor::regular::SPEAKER_X),
    (
        "arrows-out-simple",
        egui_phosphor::regular::ARROWS_OUT_SIMPLE,
    ),
    ("arrows-in-simple", egui_phosphor::regular::ARROWS_IN_SIMPLE),
    ("corners-out", egui_phosphor::regular::CORNERS_OUT),
    ("corners-in", egui_phosphor::regular::CORNERS_IN),
    // a tile's close (T-385, D-368): trash is blik's delete of a file, never a close
    ("x", egui_phosphor::regular::X),
    // a video tile's back / forward and a tile's big place (T-387, D-372)
    ("rewind", egui_phosphor::regular::REWIND),
    ("fast-forward", egui_phosphor::regular::FAST_FORWARD),
    (
        "number-square-one",
        egui_phosphor::regular::NUMBER_SQUARE_ONE,
    ),
    // the more button of a tile row or the bar (T-390, D-374)
    ("dots-three", egui_phosphor::regular::DOTS_THREE),
    // close every tile on the tiles bar (T-388, D-375)
    ("x-square", egui_phosphor::regular::X_SQUARE),
    // the lists of a single video's strip (T-496)
    ("music-note", egui_phosphor::regular::MUSIC_NOTE),
    ("subtitles", egui_phosphor::regular::SUBTITLES),
    ("list", egui_phosphor::regular::LIST),
    // the grid's own toolbar (T-514)
    ("image", egui_phosphor::regular::IMAGE),
    ("minus", egui_phosphor::regular::MINUS),
    ("plus", egui_phosphor::regular::PLUS),
    ("text-aa", egui_phosphor::regular::TEXT_AA),
    ("sort-ascending", egui_phosphor::regular::SORT_ASCENDING),
    ("funnel", egui_phosphor::regular::FUNNEL),
    ("stack", egui_phosphor::regular::STACK),
    (
        "selection-inverse",
        egui_phosphor::regular::SELECTION_INVERSE,
    ),
    ("folder", egui_phosphor::regular::FOLDER),
    // the folder tree (T-515)
    ("caret-down", egui_phosphor::regular::CARET_DOWN),
    // the views, and the order from its other end (T-612, T-613)
    ("caret-up", egui_phosphor::regular::CARET_UP),
    ("rows", egui_phosphor::regular::ROWS),
    ("list-bullets", egui_phosphor::regular::LIST_BULLETS),
    ("sort-descending", egui_phosphor::regular::SORT_DESCENDING),
    // the bars of compare and of the collage (T-614)
    ("swap", egui_phosphor::regular::SWAP),
    ("eye", egui_phosphor::regular::EYE),
    (
        "square-split-vertical",
        egui_phosphor::regular::SQUARE_SPLIT_VERTICAL,
    ),
    ("link", egui_phosphor::regular::LINK),
    ("push-pin", egui_phosphor::regular::PUSH_PIN),
    ("repeat", egui_phosphor::regular::REPEAT),
    ("house", egui_phosphor::regular::HOUSE),
    ("hard-drive", egui_phosphor::regular::HARD_DRIVE),
    ("arrow-left", egui_phosphor::regular::ARROW_LEFT),
    // the filter's bar (T-462)
    ("film-strip", egui_phosphor::regular::FILM_STRIP),
    ("check", egui_phosphor::regular::CHECK),
    ("magnifying-glass", egui_phosphor::regular::MAGNIFYING_GLASS),
];

/// The glyph of a registry icon name (D-144, D-322).
#[cfg(feature = "chrome-icons")]
fn glyph(name: &str) -> Option<&'static str> {
    GLYPHS.iter().find(|(n, _)| *n == name).map(|(_, g)| *g)
}

#[cfg(not(feature = "chrome-icons"))]
fn glyph(_name: &str) -> Option<&'static str> {
    None
}

/// A button's face (T-364): the icon `name` at `size` in Phosphor's family when the font is in and
/// the build carries it, else the words.
pub(crate) fn face(name: &str, words: &str, icons: bool, size: f32) -> egui::RichText {
    match glyph(name).filter(|_| icons) {
        Some(g) => egui::RichText::new(g)
            .size(size)
            .family(egui::FontFamily::Name(ICON_FAMILY.into())),
        None => egui::RichText::new(words),
    }
}

/// The icon `name` at `size` with its middle at `at`, or `word` without the icon font. Whether anything was drawn.
pub(crate) fn paint_icon(
    painter: &egui::Painter,
    at: egui::Pos2,
    name: &str,
    word: &str,
    size: f32,
    ink: egui::Color32,
    icons: bool,
) -> bool {
    let (text, family) = match glyph(name).filter(|_| icons) {
        Some(g) => (g, egui::FontFamily::Name(ICON_FAMILY.into())),
        None if word.is_empty() => return false,
        None => (word, egui::FontFamily::Proportional),
    };
    let font = egui::FontId::new(size, family);
    painter.text(at, egui::Align2::CENTER_CENTER, text, font, ink);
    true
}

/// `n` stars at the left of `at`, as a rating of the details list. The icon font is live.
pub(crate) fn paint_stars(painter: &egui::Painter, at: egui::Rect, n: i32, ink: egui::Color32) {
    let font = egui::FontId::new(style::BODY, egui::FontFamily::Name(ICON_FAMILY.into()));
    let stars = glyph("star").unwrap_or_default().repeat(n.max(0) as usize);
    let left = egui::Align2::LEFT_CENTER;
    painter.text(at.left_center(), left, stars, font, ink);
}

/// A comic book's mark (T-183, D-238): a dark plate (D-150's) in the bottom-right corner of `shown`, the
/// cover as drawn, holding the book glyph and then the page count once it is known. Until the icon font
/// is live (`icons`, see `load_icons`) and in a build without `chrome-icons`, the word "book" stands in
/// for the glyph.
pub(crate) fn draw_book_mark(
    painter: &egui::Painter,
    shown: egui::Rect,
    pages: Option<usize>,
    icons: bool,
    palette: &blik_core::config::Palette,
    size: f32,
) {
    corner_mark(
        painter,
        shown,
        egui::Align2::RIGHT_BOTTOM,
        ("book", "book"),
        pages.map(|n| n.to_string()),
        icons,
        palette,
        size,
    );
}

/// A rated picture's mark in the grid (T-330, D-341 R2): the same plate as a book's, in the
/// top-left corner of `shown`, holding the star glyph and the rating (the word "rated" until the
/// icon font is live). Returns the plate, for the `--verbose` line.
pub(crate) fn draw_rating_mark(
    painter: &egui::Painter,
    shown: egui::Rect,
    rating: i32,
    icons: bool,
    palette: &blik_core::config::Palette,
    size: f32,
) -> egui::Rect {
    corner_mark(
        painter,
        shown,
        egui::Align2::LEFT_TOP,
        ("star", "rated"),
        Some(rating.to_string()),
        icons,
        palette,
        size,
    )
}

/// A burst's plate on its first picture (T-463, D-424), in the top-right corner: the first of `words` that
/// fits into `room`, else the last. Returns it with the words it took.
pub(crate) fn draw_burst_mark<'a>(
    painter: &egui::Painter,
    shown: egui::Rect,
    words: &'a [String],
    room: f32,
    icons: bool,
    palette: &blik_core::config::Palette,
    size: f32,
) -> (egui::Rect, &'a str) {
    let font = egui::FontId::proportional(size);
    // the glyph, its gap, the plate's padding and what keeps it off the corner
    let beside = size * 2.8;
    let fits = |w: &&String| {
        let ink = style::text(palette);
        let galley = painter.layout_no_wrap((*w).clone(), font.clone(), ink);
        galley.size().x + beside <= room
    };
    let pick = words.iter().find(fits).or(words.last());
    let pick = pick.map_or("", String::as_str);
    let plate = corner_mark(
        painter,
        shown,
        egui::Align2::RIGHT_TOP,
        ("stack", "burst"),
        Some(pick.to_string()),
        icons,
        palette,
        size,
    );
    (plate, pick)
}

/// The plate of a cell's mark: `glyph` (its icon name, then the word drawn without the icon font)
/// and then `count`, in the corner `at` of `shown`.
#[allow(clippy::too_many_arguments)]
fn corner_mark(
    painter: &egui::Painter,
    shown: egui::Rect,
    at: egui::Align2,
    (icon, word): (&str, &str),
    count: Option<String>,
    icons: bool,
    palette: &blik_core::config::Palette,
    size: f32,
) -> egui::Rect {
    let ink = style::text(palette);
    let first = match glyph(icon).filter(|_| icons) {
        Some(g) => painter.layout_no_wrap(
            g.to_string(),
            egui::FontId::new(size, egui::FontFamily::Name(ICON_FAMILY.into())),
            ink,
        ),
        None => painter.layout_no_wrap(word.to_string(), egui::FontId::proportional(size), ink),
    };
    let count = count.map(|n| painter.layout_no_wrap(n, egui::FontId::proportional(size), ink));
    let gap = size * 0.35;
    let width = first.size().x + count.as_ref().map_or(0.0, |c| gap + c.size().x);
    let height = count
        .as_ref()
        .map_or(first.size().y, |c| first.size().y.max(c.size().y));
    // the plate's padding stays inside the picture, its corner a little off the picture's corner
    let pad = egui::vec2(size * 0.4, size * 0.15);
    let off = egui::vec2(size * 0.3, size * 0.3);
    let text = at.align_size_within_rect(egui::vec2(width, height), shown.shrink2(pad + off));
    let plate = text.expand2(pad);
    painter.rect_filled(plate, 3.0, style::plate(palette));
    let mid = text.center().y;
    let x = text.min.x;
    let next = x + first.size().x + gap;
    painter.galley(egui::pos2(x, mid - first.size().y / 2.0), first, ink);
    if let Some(c) = count {
        painter.galley(egui::pos2(next, mid - c.size().y / 2.0), c, ink);
    }
    plate
}

/// egui's menu bar, whose menus stay open at a click on a grey row (its reason is what the user reads there).
fn menus_bar() -> egui::MenuBar {
    let config = egui::containers::menu::MenuConfig::new()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    egui::MenuBar::new().config(config)
}

/// What the bars showed last frame, logged once per change under `--verbose` (the chrome test reads it).
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Shown {
    chrome: Chrome,
    menu_bar: bool,
    toolbar: bool,
    /// Whose set of buttons the toolbar has, and in the grid which view it shows.
    mode: Mode,
    view: Option<blik_core::details::FolderView>,
    /// There is room for the words.
    wide: bool,
    /// How wide the bar of the collage is: its words count the pages.
    points: i32,
    /// The folder has pictures and videos: the switch is there.
    kinds: bool,
}

/// The toolbar as it is drawn.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    mode: Mode,
    fullscreen: bool,
    pub(crate) icons: bool,
    pub(crate) wide: bool,
}

/// What a toolbar came to: how wide each of its groups is, and whether it had its words. The next frame goes by it.
#[derive(Clone, Default)]
pub(crate) struct Measures {
    groups: Vec<f32>,
    wide: bool,
}

/// What the toolbar drew, and where, and what was clicked on it.
#[derive(Default)]
pub(crate) struct Bar {
    pub(crate) buttons: Vec<(&'static str, egui::Rect)>,
    pub(crate) picked: Option<Command>,
    /// The blink's button is held down.
    held: bool,
    kinds: bool,
    measures: Measures,
}

/// Where `App::bar_last` keeps a mode's measures.
fn slot(mode: Mode) -> usize {
    match mode {
        Mode::Grid => 1,
        Mode::Compare => 2,
        Mode::Collage => 3,
        _ => 0,
    }
}

/// The groups of each row of a bar `room` wide: a group that does not fit begins the next row. `gap` is what stands
/// between two of a row.
fn bar_rows(groups: &[f32], gap: f32, room: f32) -> Vec<std::ops::Range<usize>> {
    let mut rows = Vec::new();
    let (mut from, mut end) = (0, 0.0);
    for (i, w) in groups.iter().enumerate() {
        end = match i == from {
            true => *w,
            false => end + gap + w,
        };
        if end > room && i > from {
            rows.push(from..i);
            (from, end) = (i, *w);
        }
    }
    rows.push(from..groups.len());
    rows
}

/// Where F10's floating menu bar is, for `--verbose` (T-306).
#[derive(Clone, Copy)]
pub(crate) struct Float {
    y: f32,
    /// The right edge of its last menu title.
    titles_end: f32,
    /// The right edge of its plate.
    plate_end: f32,
}

impl App {
    /// The bars for this frame, as panels above the tree and the content. F10's menu bar is the top
    /// panel when the toolbar is up (the toolbar moves below it, D-147); with no toolbar it floats
    /// over the picture, which moves nothing.
    pub(crate) fn draw_chrome(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let fullscreen = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
        let toolbar = !fullscreen && self.chrome.toolbar();
        // F10 with the toolbar up: the menu bar takes the very top and the toolbar moves below it
        // (the owner, H-60, D-147). With no toolbar (minimal, fullscreen) it floats at the top.
        let menu_bar = !fullscreen && (self.chrome.menu_bar() || (self.menu_bar_shown && toolbar));
        let floating = self.menu_bar_shown && !menu_bar;
        // The icon font is live one pass after it is added: words until then, and no log yet (the
        // buttons change size when the icons arrive).
        let icons = toolbar && self.load_icons(ctx);
        let settled = !toolbar || icons || !cfg!(feature = "chrome-icons");
        let mut picked = None;
        let fill = crate::color(self.palette.panel_background);
        let bar_frame = egui::Frame::NONE
            .fill(fill)
            .inner_margin(egui::Margin::symmetric(6, 2));
        if menu_bar {
            egui::Panel::top("menu_bar")
                .frame(bar_frame)
                .show(ui, |ui| {
                    menus_bar().ui(ui, |ui| self.menus(ui, fullscreen, &mut picked));
                });
        }
        let mut bar = Bar::default();
        let kinds = toolbar && self.mode == Mode::Grid && self.list_known().both_kinds;
        if toolbar {
            egui::Panel::top("toolbar").frame(bar_frame).show(ui, |ui| {
                bar = self.toolbar(ui, fullscreen, icons, kinds);
            });
            picked = picked.or(bar.picked);
        }
        let mut float = None;
        if floating {
            // T-306: as wide as its menus plus one 4 px step. A menu bar takes the width it is
            // given, and an area gives egui's default 600 px; one that starts 1 px wide keeps its
            // content's width from the first pass on.
            let float_frame = bar_frame.inner_margin(egui::Margin {
                left: 6,
                right: 4,
                top: 2,
                bottom: 2,
            });
            let mut titles_end = 0.0;
            let plate = egui::Area::new(egui::Id::unique("menu_bar_floating"))
                .anchor(egui::Align2::LEFT_TOP, egui::vec2(0.0, 0.0))
                .order(egui::Order::Foreground)
                .default_width(1.0)
                .show(ctx, |ui| {
                    style::floating(ui, style::Level::Menu, float_frame, |ui| {
                        menus_bar().ui(ui, |ui| {
                            self.menus(ui, fullscreen, &mut picked);
                            titles_end = ui.cursor().min.x - ui.spacing().item_spacing.x;
                        });
                    })
                    .response
                    .rect
                })
                .inner;
            float = Some(Float {
                y: plate.min.y,
                titles_end,
                plate_end: plate.max.x,
            });
        }
        if self.verbose && self.compare_held != bar.held {
            let how = if bar.held { "held" } else { "let go" };
            println!("blik: compare: the other one {how}");
        }
        self.compare_held = bar.held;
        // the bar is laid out by its groups' widths in the last frame: again when they were others
        let mut measured = true;
        if toolbar {
            let mode = self.toolbar_mode();
            let last = &mut self.bar_last[slot(mode)];
            let (was, is) = (&last.groups, &bar.measures.groups);
            measured = last.wide == bar.measures.wide
                && was.len() == is.len()
                && was.iter().zip(is).all(|(a, b)| (a - b).abs() < 0.5);
            last.clone_from(&bar.measures);
        }
        if !measured {
            ctx.request_repaint();
        }
        if settled && measured {
            self.log_chrome(ctx, menu_bar || floating, toolbar, float, &bar);
        }
        if let Some(cmd) = picked {
            if self.verbose {
                println!("blik: chrome picked {}", cmd.name());
            }
            self.menu_bar_shown = false;
            self.execute(cmd, ctx);
        }
    }

    /// D-144: the icon font joins egui's fonts once, the first time the toolbar shows. Returns whether
    /// its family can be drawn this pass (from the pass after it was added).
    /// T-419: a second call in the pass that added it answered true while the family was not bound
    /// yet, so `button_add`'s glyph check (egui 0.37 `has_glyph`: false for an unbound family)
    /// refused every button after the first of a burst (the controller's log, 2026-12-07).
    pub(crate) fn load_icons(&mut self, ctx: &egui::Context) -> bool {
        let pass = ctx.cumulative_pass_nr();
        if let Some(added) = self.icons_pass {
            return cfg!(feature = "chrome-icons") && pass > added;
        }
        self.icons_pass = Some(pass);
        #[cfg(feature = "chrome-icons")]
        {
            use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
            ctx.add_font(FontInsert::new(
                ICON_FAMILY,
                egui::FontData::from_static(PHOSPHOR_TTF),
                vec![InsertFontFamily {
                    family: egui::FontFamily::Name(ICON_FAMILY.into()),
                    priority: FontPriority::Highest,
                }],
            ));
            // The font is live from the next pass.
            ctx.request_repaint();
        }
        #[cfg(not(feature = "chrome-icons"))]
        let _ = ctx;
        false
    }

    fn menus(&self, ui: &mut egui::Ui, fullscreen: bool, picked: &mut Option<Command>) {
        let mut titles = Rows::new();
        // a window lower than a menu scrolls it
        let titles_end = ui.max_rect().top() + ui.spacing().interact_size.y;
        let below = ui.ctx().content_rect().bottom() - titles_end - 6.0 * style::STEP;
        for m in Menu::ALL {
            let r = ui.menu_button(m.label(), |ui| {
                let rows = egui::ScrollArea::vertical()
                    .max_height(below)
                    .show(ui, |ui| {
                        self.menu_rows(ui, chrome::items(m), fullscreen, picked)
                    })
                    .inner;
                self.say_rows(ui, &format!("menu {}", m.label()), &rows);
            });
            titles.push((m.label().to_string(), r.response.rect, true));
        }
        self.say_rows(ui, "menu titles", &titles);
    }

    /// A menu's rows; the rows sharing a submenu name become one submenu at the first of them.
    fn menu_rows(
        &self,
        ui: &mut egui::Ui,
        items: &[Item],
        fullscreen: bool,
        picked: &mut Option<Command>,
    ) -> Rows {
        let mut rows = Rows::new();
        let mut subs_done: Vec<&str> = Vec::new();
        for item in items {
            match item {
                Item::Separator => {
                    ui.separator();
                }
                // A build without `comics` opens no book, so the way out of one is no row there.
                Item::Cmd(None, Command::LeaveBook) if !cfg!(feature = "comics") => {}
                Item::Cmd(None, c) => rows.push(self.menu_row(ui, *c, fullscreen, picked)),
                Item::Cmd(Some(sub), _) => {
                    if subs_done.contains(sub) {
                        continue;
                    }
                    subs_done.push(sub);
                    let mut inner = Rows::new();
                    let r = ui.menu_button(*sub, |ui| {
                        for i in items {
                            if let Item::Cmd(Some(s), c) = i {
                                if s == sub {
                                    inner.push(self.menu_row(ui, *c, fullscreen, picked));
                                }
                            }
                        }
                    });
                    rows.push(((*sub).to_string(), r.response.rect, true));
                    rows.append(&mut inner);
                }
            }
        }
        rows
    }

    pub(crate) fn menu_row(
        &self,
        ui: &mut egui::Ui,
        cmd: Command,
        fullscreen: bool,
        picked: &mut Option<Command>,
    ) -> (String, egui::Rect, bool) {
        let refused = self.entry_refused(cmd);
        let words = self.entry_label(cmd);
        let button = egui::Button::new(self.inked(cmd, egui::RichText::new(words.as_str())))
            .shortcut_text(self.key_of(cmd))
            .selected(self.command_on(cmd, fullscreen));
        let mut row = ui.add_enabled(refused.is_none(), button);
        let acts = refused.is_none();
        if let Some(why) = refused {
            row = row.on_disabled_hover_text(why);
        }
        if row.clicked() {
            *picked = Some(cmd);
            ui.close();
        }
        (words, row.rect, acts)
    }

    /// A button's or a row's words, in the alert colour when `cmd` takes a file away (T-445).
    pub(crate) fn inked(&self, cmd: Command, text: egui::RichText) -> egui::RichText {
        if cmd.destroys() {
            text.color(style::alert(&self.palette))
        } else {
            text
        }
    }

    /// Whose buttons the toolbar has.
    fn toolbar_mode(&self) -> Mode {
        match self.mode {
            Mode::Viewer if self.tiles_on() => Mode::Viewer,
            Mode::Viewer if self.compare.is_some() => Mode::Compare,
            Mode::Viewer if self.collage.is_some() => Mode::Collage,
            mode => mode,
        }
    }

    /// How wide the words beside the icons of `groups` are, with the gaps before them.
    fn words_width(&self, ui: &egui::Ui, groups: &[&[Command]]) -> f32 {
        let words = groups.iter().flat_map(|g| g.iter());
        let width = |w: &str| {
            let (font, ink) = (style::prop(style::BODY), style::text(&self.palette));
            let galley = ui.painter().layout_no_wrap(w.into(), font, ink);
            galley.size().x + ui.spacing().icon_spacing
        };
        words.filter_map(|c| c.bar_word()).map(width).sum()
    }

    /// The toolbar's buttons: the picture's, or the own set of the grid, of compare or of the collage while that is
    /// open; the switch where the folder has both `kinds`. Where the window is too narrow for the words they go, and
    /// where it is too narrow for one row the groups take two, or more.
    fn toolbar(&self, ui: &mut egui::Ui, fullscreen: bool, icons: bool, kinds: bool) -> Bar {
        let mode = self.toolbar_mode();
        let groups = match mode {
            Mode::Grid => chrome::TOOLBAR_GRID,
            Mode::Compare => chrome::TOOLBAR_COMPARE,
            Mode::Collage => chrome::TOOLBAR_COLLAGE,
            _ => chrome::TOOLBAR,
        };
        let groups: Vec<&[Command]> = groups
            .iter()
            .copied()
            .filter(|g| *g != chrome::KINDS || kinds)
            .collect();
        // a separator, with the gaps beside it
        let gap = 6.0 + 2.0 * ui.spacing().item_spacing.x;
        let gaps = gap * (groups.len() - 1) as f32;
        let room = ui.available_width();
        let last = &self.bar_last[slot(mode)];
        let known = last.groups.len() == groups.len();
        let was: f32 = last.groups.iter().sum::<f32>() + gaps;
        // what the bar needs with its words
        let needs = match mode {
            Mode::Compare | Mode::Collage if known && last.wide => was,
            Mode::Compare | Mode::Collage => {
                let buttons = groups.iter().map(|g| g.len()).sum::<usize>() as f32;
                let s = ui.spacing();
                let each = 2.0 * s.button_padding.x + style::LARGE + s.item_spacing.x;
                let bare = if known { was } else { buttons * each + gaps };
                bare + self.words_width(ui, &groups)
            }
            _ if known => was - last.groups[0] + self.views_width(ui),
            _ => crate::views::REST + self.views_width(ui),
        };
        let wide = needs <= room;
        let rows = match known && !wide && !last.wide {
            true => bar_rows(&last.groups, gap, room),
            false => std::iter::once(0..groups.len()).collect(),
        };
        let look = Look {
            mode,
            fullscreen,
            icons,
            wide,
        };
        let mut bar = Bar {
            kinds,
            ..Bar::default()
        };
        bar.measures.wide = wide;
        for row in rows {
            ui.horizontal(|ui| {
                for i in row.clone() {
                    if i > row.start {
                        ui.separator();
                    }
                    let drawn = ui.scope(|ui| match groups[i] {
                        chrome::VIEWS => self.view_buttons(ui, look, &mut bar),
                        group @ (chrome::KINDS | chrome::LAYOUTS) => {
                            self.joined(ui, group, look, &mut bar);
                        }
                        group => self.tools(ui, group, look, &mut bar),
                    });
                    bar.measures.groups.push(drawn.response.rect.width());
                }
            });
        }
        bar
    }

    /// The buttons of one group of the toolbar.
    fn tools(&self, ui: &mut egui::Ui, group: &[Command], look: Look, bar: &mut Bar) {
        let grid = look.mode == Mode::Grid;
        let own = matches!(look.mode, Mode::Compare | Mode::Collage);
        for &cmd in group {
            let (icon, label) = match cmd {
                Command::SortNext if self.turned => {
                    (Some("sort-descending"), cmd.phrase().to_string())
                }
                Command::CompareToggle if own => (Some("x"), "Close compare".to_string()),
                Command::CollageToggle if own => (Some("x"), "Close collage".to_string()),
                _ => (cmd.icon(), cmd.phrase().to_string()),
            };
            // the order and the filter say what they are at
            let says = match cmd {
                Command::SortNext if grid => Some(blik_core::names::capital(
                    self.order_words().trim_start_matches("by "),
                )),
                Command::FilterBar if grid => Some("Filter".to_string()),
                _ if own && look.wide => cmd.bar_word().map(String::from),
                _ => None,
            };
            let icon = icon.filter(|n| look.icons && glyph(n).is_some());
            let words = says.clone().unwrap_or_else(|| label.clone());
            let text = match icon {
                Some(name) if says.is_none() => self.inked(cmd, face(name, "", true, style::LARGE)),
                Some(_) => egui::RichText::new(words).size(style::BODY),
                None => self.inked(cmd, egui::RichText::new(words)),
            };
            let key = self.key_of(cmd);
            let tip = if key.is_empty() {
                label
            } else {
                format!("{label} ({key})")
            };
            let selected = !matches!(cmd, Command::CompareToggle | Command::CollageToggle if own)
                && self.command_on(cmd, look.fullscreen);
            let button = match icon.filter(|_| says.is_some()) {
                Some(name) => egui::Button::new((face(name, "", true, style::LARGE), text)),
                None => egui::Button::new(text),
            };
            // what cannot act here is grey and says why: the details list has no names to switch
            let refused = (own || self.details_shown()).then(|| self.entry_refused(cmd));
            let refused = refused.flatten();
            let mut resp = ui.add_enabled(refused.is_none(), button.selected(selected));
            resp = match refused {
                Some(why) => resp.on_disabled_hover_text(why),
                None => resp.on_hover_text(tip),
            };
            if cmd == Command::CompareBlink {
                bar.held |= crate::glyph::held_left(&resp);
            } else if resp.clicked() {
                bar.picked = Some(cmd);
            }
            bar.buttons.push((cmd.name(), resp.rect));
            let between = match cmd {
                Command::MarkInvert if grid => {
                    let r = self.move_to_button(ui, look.icons, &mut bar.picked);
                    bar.buttons.push(("move_to", r));
                    continue;
                }
                Command::CollageFewer => self.collage_count_words(),
                Command::CollagePagePrev => self.collage_page_words(),
                _ => continue,
            };
            ui.label(egui::RichText::new(between).size(style::BODY));
        }
    }

    /// The grid toolbar's Move to: its list has the nine target folders, as the menu bar's.
    fn move_to_button(
        &self,
        ui: &mut egui::Ui,
        icons: bool,
        picked: &mut Option<Command>,
    ) -> egui::Rect {
        let rows = |ui: &mut egui::Ui| {
            for n in 1..=9 {
                self.menu_row(ui, Command::MoveToTarget(n), false, picked);
            }
        };
        let words = egui::RichText::new("Move to").size(style::BODY);
        let button = if icons && glyph("folder").is_some() {
            egui::Button::new((face("folder", "", true, style::LARGE), words))
        } else {
            egui::Button::new(words)
        };
        let (resp, _) = egui::containers::menu::MenuButton::from_button(button).ui(ui, rows);
        resp.on_hover_text("Move the selected pictures, or this one, to a folder (1 to 9)")
            .rect
    }

    /// The folder a Move to or Copy to row sends to.
    fn row_target(&self, cmd: Command) -> Option<(u8, Option<&std::path::Path>)> {
        match cmd {
            Command::MoveToTarget(n) | Command::CopyToTarget(n) => {
                let n = n.clamp(1, 9);
                Some((n, self.targets[usize::from(n) - 1].as_deref()))
            }
            _ => None,
        }
    }

    /// The row's text: the target folders name the Move to / Copy to rows.
    pub(crate) fn entry_label(&self, cmd: Command) -> String {
        match self.row_target(cmd) {
            Some((n, Some(dir))) => {
                let name = dir.file_name().map_or_else(
                    || dir.display().to_string(),
                    |s| s.to_string_lossy().into_owned(),
                );
                format!("{n}: {name}")
            }
            Some((n, None)) => format!("{n}: no folder"),
            None => cmd.label(),
        }
    }

    /// Why the row is grey (T-611, D-511): what `execute` would refuse it with, or its target that is not set.
    pub(crate) fn entry_refused(&self, cmd: Command) -> Option<String> {
        if let Some((n, None)) = self.row_target(cmd) {
            return Some(format!(
                "no folder yet: right-click one in the folder tree and choose key {n}"
            ));
        }
        // the row's own words stand beside the reason, its config name is no help there
        let line = self.refusal(cmd)?;
        let why = line
            .strip_prefix(cmd.name())
            .and_then(|l| l.strip_prefix(": "));
        Some(why.unwrap_or(&line).to_string())
    }

    /// The command's shortest key (rebinds included): the one that works now, or for a row of a mode that is not
    /// open the one it has there, or "". Enter goes between the picture and the folder's view: it is the key of the one
    /// that is not on screen.
    pub(crate) fn key_of(&self, cmd: Command) -> String {
        let grid = self.mode == Mode::Grid;
        let cmd = match cmd {
            Command::ViewPicture if grid => Command::ToggleGrid,
            Command::ViewTo(v) if !grid && v == self.folder_view => Command::ToggleGrid,
            _ => cmd,
        };
        let acts = self.refusal(cmd).is_none();
        self.keys.shown(self.content_mode(), cmd, acts).to_string()
    }

    /// Whether a toggle is on now, shown as a selected row or button.
    pub(crate) fn command_on(&self, cmd: Command, fullscreen: bool) -> bool {
        match cmd {
            Command::ToggleGrid => self.mode == Mode::Grid,
            Command::ViewPicture => self.content_mode() == Mode::Viewer,
            Command::ViewTo(v) => self.mode == Mode::Grid && self.folder_view == v,
            Command::OrderTo(by) => self.order_now() == by,
            Command::OrderReverse => self.turned,
            Command::FilterTo(f) if chrome::KINDS.contains(&cmd) => {
                blik_core::filter::ListFilter::kind_of(&self.list_filter.line) == Some(f)
            }
            Command::ToggleTree => self.tree.open,
            Command::GridNames => self.grid_names.on,
            Command::BurstFold => self.bursts.folded,
            Command::FilterBar => self.filter_bar.typing || self.list_filter.is_on(),
            Command::CompareToggle => self.compare.is_some(),
            Command::CollageToggle => self.collage.is_some(),
            Command::CompareFlip => {
                self.compare.is_some() && self.compare_split == blik_core::compare::Split::Stacked
            }
            Command::CompareLink => self.compare.as_ref().is_some_and(|c| c.linked),
            Command::CollageLayoutTo(l) => self.collage.is_some() && self.layout_kind() == l,
            Command::CollageSlideshowMode => self.collage.is_some() && !self.collage_cfg.rolling,
            Command::ToggleSlideshow => self.slideshow,
            Command::ToggleInfo => self.show_info,
            Command::Loupe => self.loupe.is_some(),
            Command::ToggleFullscreen => fullscreen,
            Command::SetChrome(c) => self.chrome == c,
            Command::IconTo(icon) => self.icon == icon,
            Command::ColourManagementToggle => blik_core::colour::enabled(),
            #[cfg(feature = "video")]
            Command::TileSoundTo(s) => self.tiles_cfg.sound == s,
            #[cfg(feature = "video")]
            Command::TilesBarTo(b) => self.tiles_cfg.bar == b,
            _ => false,
        }
    }

    fn log_chrome(
        &mut self,
        ctx: &egui::Context,
        menu_bar: bool,
        toolbar: bool,
        float: Option<Float>,
        bar: &Bar,
    ) {
        let mode = match toolbar {
            true => self.toolbar_mode(),
            false => Mode::Viewer,
        };
        let now = Shown {
            chrome: self.chrome,
            menu_bar,
            toolbar,
            mode,
            view: (toolbar && self.mode == Mode::Grid).then_some(self.folder_view),
            wide: bar.measures.wide,
            points: match mode {
                Mode::Collage => bar.measures.groups.iter().sum::<f32>().round() as i32,
                _ => 0,
            },
            kinds: bar.kinds,
        };
        if !self.verbose || self.chrome_logged == Some(now) {
            return;
        }
        self.chrome_logged = Some(now);
        let menus: Vec<&str> = Menu::ALL.iter().map(|m| m.label()).collect();
        let ppp = ctx.pixels_per_point();
        if let Some(f) = float {
            println!(
                "blik: menu bar floats at y={}, its titles end at x={}, its plate at x={}",
                (f.y * ppp).round(),
                (f.titles_end * ppp).round(),
                (f.plate_end * ppp).round()
            );
        }
        println!(
            "blik: chrome {}: menu bar {}; toolbar {}",
            self.chrome.name(),
            if menu_bar {
                menus.join(" ")
            } else {
                "hidden".to_string()
            },
            if toolbar {
                bar.buttons.len().to_string()
            } else {
                "hidden".to_string()
            },
        );
        for (name, r) in &bar.buttons {
            println!(
                "blik: toolbar {} at {},{},{},{}",
                name,
                (r.min.x * ppp).round(),
                (r.min.y * ppp).round(),
                (r.width() * ppp).round(),
                (r.height() * ppp).round()
            );
        }
    }

    /// F10: the menu bar, floating over the picture, where it is not shown already.
    pub(crate) fn toggle_menu_bar(&mut self, ctx: &egui::Context) {
        let fullscreen = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
        if self.chrome.menu_bar() && !fullscreen {
            self.status = Some(format!(
                "the menu bar is always shown with [ui] chrome = \"{}\"",
                self.chrome.name()
            ));
            return;
        }
        self.menu_bar_shown = !self.menu_bar_shown;
        if self.verbose {
            println!(
                "blik: menu bar {}",
                if self.menu_bar_shown {
                    "shown"
                } else {
                    "hidden"
                }
            );
        }
    }

    /// View > Bars or a `chrome_*` key: for this session; the config key keeps it.
    pub(crate) fn set_chrome(&mut self, c: Chrome) {
        self.chrome = c;
        self.menu_bar_shown = false;
        self.status = Some(format!(
            "toolbars: {} for this session - [ui] chrome = \"{}\" in the config keeps it",
            c.name(),
            c.name()
        ));
    }

    /// The first-run question (D-125, D-126) while it is up: four choices with a sketch each; the
    /// picked one shows behind the question at once, OK writes it (H-59: "a preview and
    /// confirmation before accepting it"). Below them the three cats, where a pick has an effect (T-589).
    pub(crate) fn show_first_run(&mut self, ctx: &egui::Context) {
        if !self.first_run {
            return;
        }
        let mut preview = None;
        let mut ok = false;
        let mut sizing = false;
        let mut rows: Vec<egui::Rect> = Vec::new();
        let ask_icon = self.cats.ask;
        let (mut cat, mut cats) = (None, Vec::new());
        // in a low window the two questions scroll, and the button stays in sight
        let most = (ctx.content_rect().height() - 90.0).max(120.0);
        let modal = style::modal(ctx, egui::Id::unique("first_run"), |ui| {
            egui::Frame::new().inner_margin(10.0).show(ui, |ui| {
                ui.set_width(FIRST_RUN_W);
                let ink = style::text(&self.palette);
                let questions = egui::ScrollArea::vertical().max_height(most);
                questions.show(ui, |ui| {
                    ui.heading(egui::RichText::new("How should blik look?").color(ink));
                    ui.add_space(4.0);
                    for (i, c) in Chrome::ALL.into_iter().enumerate() {
                        let picked = self.first_run_pick == c;
                        let row = first_run_row(ui, i + 1, c, picked, &self.palette);
                        if row.clicked() {
                            preview = Some(c);
                        }
                        rows.push(row.rect);
                    }
                    if ask_icon {
                        ui.add_space(8.0);
                        ui.heading(egui::RichText::new("Application icon").color(ink));
                        ui.add_space(4.0);
                        (cat, cats) = self.cats_row(ui);
                    }
                });
                sizing = ui.is_sizing_pass();
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let use_it = egui::RichText::new(format!("Use {}", self.first_run_pick.name()))
                        .color(crate::color(self.palette.background))
                        .strong();
                    let button = egui::Button::new(use_it)
                        .fill(crate::color(self.palette.accent))
                        .min_size(egui::vec2(0.0, 28.0));
                    ok = ui.add(button).clicked();
                    ui.add_space(6.0);
                    ui.label(if ask_icon {
                        "Keys 1 to 7 choose, Enter confirms. Change it later in the menu View, Toolbars and Icon."
                    } else {
                        "Keys 1 to 4 choose, Enter confirms. Change it later in the menu View, Toolbars."
                    });
                });
            });
        });
        if self.verbose && !sizing && !std::mem::replace(&mut self.first_run_said, true) {
            let ppp = ctx.pixels_per_point();
            let bars = Chrome::ALL.into_iter().map(|c| c.name().to_string());
            let icons = blik_core::icon::Icon::ALL.map(|i| format!("icon {}", i.name()));
            let all = bars.zip(&rows).chain(icons.into_iter().zip(&cats));
            for (name, r) in all {
                let [x, y, w, h] =
                    [r.min.x, r.min.y, r.width(), r.height()].map(|v| (v * ppp).round());
                println!("blik: first-run: {name} at {x},{y},{w},{h}");
            }
        }
        if let Some(c) = preview {
            self.preview_first_run(c);
        }
        if let Some(icon) = cat {
            self.preview_icon(icon);
        }
        if ok {
            self.answer_first_run(true, ctx);
        } else if modal.should_close() {
            self.answer_first_run(false, ctx);
        }
    }

    /// 1-4 or a click in the first-run question: that mode for now, behind the question.
    pub(crate) fn preview_first_run(&mut self, c: Chrome) {
        self.first_run_pick = c;
        self.chrome = c;
        self.menu_bar_shown = false;
        if self.verbose {
            println!("blik: first-run: showing {}", c.name());
        }
    }

    /// The answer, what is `picked` or minimal and the icon as it is: this session's mode, and the config file written
    /// once with it (create_new); another icon goes where the desktop reads it.
    pub(crate) fn answer_first_run(&mut self, picked: bool, ctx: &egui::Context) {
        if !self.first_run {
            return;
        }
        let c = match picked {
            true => self.first_run_pick,
            false => Chrome::Minimal,
        };
        let icon =
            (picked && self.cats.pick != self.icon).then(|| self.keep_icon(self.cats.pick, ctx));
        self.first_run = false;
        self.chrome = c;
        match blik_core::config::write_first_run(c) {
            Ok(path) => {
                if self.verbose {
                    println!("blik: first-run: chrome {} written", c.name());
                }
                let said = format!("toolbars: {} - saved in {}", c.name(), path.display());
                match icon {
                    None => self.status = Some(said),
                    Some(Ok(icon)) => self.status = Some(format!("{said}; {icon}")),
                    Some(Err(e)) => self.alert(format!("{said}; the icon could not be saved: {e}")),
                }
            }
            Err(e) => {
                if self.verbose {
                    println!("blik: first-run: chrome {} not written: {e}", c.name());
                }
                self.alert(format!(
                    "toolbars: {} for now - the config could not be saved ({e}); blik asks again at the next start",
                    c.name()
                ));
            }
        }
    }
}

/// The first-run question's width; its rows' picture and the column of the names.
const FIRST_RUN_W: f32 = 540.0;
const SKETCH: egui::Vec2 = egui::vec2(84.0, 50.0);
const NAMES_W: f32 = 104.0;

/// One choice of the first-run question: its picture, its name and what it is, each in a column of its
/// own; the whole row is the button.
fn first_run_row(
    ui: &mut egui::Ui,
    n: usize,
    c: Chrome,
    picked: bool,
    palette: &blik_core::config::Palette,
) -> egui::Response {
    let size = egui::vec2(ui.available_width(), SKETCH.y + 12.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let states = palette.states(palette.panel_background);
    let painter = ui.painter();
    if picked || resp.hovered() {
        let fill = if picked {
            states.selected
        } else {
            states.hover
        };
        painter.rect_filled(rect, 6.0, crate::color(fill));
    }
    let picture = egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 6.0), SKETCH);
    sketch(painter, picture, c);
    let at = |x: f32| egui::pos2(picture.right() + 14.0 + x, rect.center().y);
    let left = egui::Align2::LEFT_CENTER;
    let ink = style::text(palette);
    let name = format!("{n}  {}", c.name());
    painter.text(at(0.0), left, name, style::prop(style::TITLE), ink);
    let words = if picked {
        ink
    } else {
        style::faint_text(palette)
    };
    painter.text(
        at(NAMES_W),
        left,
        c.describe(),
        style::prop(style::BODY),
        words,
    );
    resp
}

/// A small window per mode for the first-run question (FIRST-A, D-426): the picture, and above it what the
/// mode adds: a bar of words, a row of icons, or both.
fn sketch(painter: &egui::Painter, rect: egui::Rect, c: Chrome) {
    let (l, r) = (rect.left(), rect.right());
    let across = |top: f32, h: f32| egui::Rect::from_x_y_ranges(l..=r, top..=top + h);
    let mut top = rect.top();
    if c.menu_bar() {
        painter.rect_filled(across(top, 10.0), 0.0, style::SKETCH_MENU);
        let mut x = l + 5.0;
        for word in [9.0, 11.0, 8.0, 12.0] {
            let at = egui::Rect::from_min_size(egui::pos2(x, top + 3.5), egui::vec2(word, 3.0));
            painter.rect_filled(at, 1.0, style::SKETCH_INK);
            x += word + 5.0;
        }
        top += 10.0;
    }
    if c.toolbar() {
        painter.rect_filled(across(top, 14.0), 0.0, style::SKETCH_TOOLS);
        for k in 0..6u8 {
            let x = l + 5.0 + f32::from(k) * 12.0;
            let icon = egui::Rect::from_min_size(egui::pos2(x, top + 3.5), egui::vec2(7.0, 7.0));
            if k % 2 == 0 {
                painter.rect_filled(icon, 1.5, style::SKETCH_INK);
            } else {
                painter.circle_filled(icon.center(), 3.5, style::SKETCH_INK);
            }
        }
        top += 14.0;
    }
    let picture = egui::Rect::from_x_y_ranges(l..=r, top..=rect.bottom());
    painter.rect_filled(picture, 0.0, style::SKETCH_PICTURE);
    painter.circle_filled(egui::pos2(r - 17.0, top + 8.0), 4.0, style::SKETCH_SUN);
    let hill = |from: f32, peak: f32, to: f32, up: f32| {
        let floor = rect.bottom();
        let points = [(from, 0.0), (peak, up), (to, 0.0)];
        let points = points.map(|(x, y)| egui::pos2(l + x, floor - y)).to_vec();
        egui::Shape::convex_polygon(points, style::SKETCH_HILL, egui::Stroke::NONE)
    };
    painter.add(hill(0.0, 26.0, 56.0, 19.0));
    painter.add(hill(34.0, 60.0, SKETCH.x, 13.0));
    let edge = egui::Stroke::new(1.0, style::SKETCH_FRAME);
    painter.rect_stroke(rect, 0.0, edge, egui::StrokeKind::Outside);
}

#[cfg(test)]
mod bar_tests {
    use super::*;

    #[test]
    fn a_bar_breaks_between_groups_and_only_where_it_must() {
        let ends = |room| -> Vec<usize> {
            let rows = bar_rows(&[100.0, 50.0, 60.0, 200.0], 10.0, room);
            assert!(rows.windows(2).all(|two| two[0].end == two[1].start));
            rows.iter().map(|row| row.end).collect()
        };
        assert_eq!(ends(440.0), [4]);
        assert_eq!(ends(439.0), [3, 4]);
        assert_eq!(ends(200.0), [2, 3, 4]);
        // a group wider than the window stands alone, none is lost
        assert_eq!(ends(90.0), [1, 2, 3, 4]);
        assert!(bar_rows(&[], 10.0, 100.0)[0].is_empty());
    }
}

#[cfg(all(test, feature = "chrome-icons"))]
mod tests {
    use super::*;
    use skrifa::{FontRef, MetadataProvider};

    /// D-322, T-314: every toolbar icon's code point is in the font (a code point the font lacks shows
    /// the replacement box instead), and the registry names no icon the table lacks.
    #[test]
    fn every_icon_is_in_the_font() {
        let font = FontRef::new(PHOSPHOR_TTF).expect("Phosphor's font parses");
        let cmap = font.charmap();
        for (i, (name, g)) in GLYPHS.into_iter().enumerate() {
            let twice = GLYPHS[..i].iter().any(|(n, _)| *n == name);
            assert!(!twice, "{name}: one row");
            let mut cs = g.chars();
            let c = cs.next().expect("one char");
            assert!(cs.next().is_none(), "{name}: one char");
            assert!(
                cmap.map(c).is_some(),
                "{name}: U+{:04X} is not in Phosphor.ttf",
                c as u32
            );
        }
        assert!(
            cmap.map('\u{F8FF}').is_none(),
            "a code point Phosphor lacks (the private area's last) maps to nothing"
        );
        let bars = [
            chrome::TOOLBAR,
            chrome::TOOLBAR_GRID,
            chrome::TOOLBAR_COMPARE,
            chrome::TOOLBAR_COLLAGE,
        ];
        let all = bars.into_iter().flatten().filter(|g| **g != chrome::KINDS);
        for cmd in all.flat_map(|group| group.iter()) {
            let icon = cmd.icon().expect("every toolbar command names an icon");
            assert!(
                glyph(icon).is_some(),
                "the registry's icon {icon:?} has no code point here"
            );
        }
        assert!(
            glyph("book").is_some(),
            "the comic book mark's glyph (T-183)"
        );
    }
}
