//! The lists of a single video's strip (T-496; D-415, DESIGN 44.4): the audio and the subtitle tracks with
//! "load a file ...", the files of blik's list, and more with the chapters, the video tracks, the
//! editions, the audio devices, the loops and the shuffle (T-497). A list stands above the button
//! that opened it, inside the video's area. Up, Down, Page Up, Page Down and Enter pick a line, Esc or a
//! press outside closes it. The files and the chapters take typed letters as a filter; under the others
//! every other key stays the video's.

use eframe::egui;
use serde_json::Value;

use blik_core::input::{Key, KeyChord};
use blik_core::slideshow::Order;
use blik_core::{palette, units, ItemId};

use crate::single_strip::{chapters, Layout, Part};
use crate::strip_parts::px;
use crate::{style, App};

/// The lowest line, a list's over a strip up to 32 high; over a higher one 7/8 of it (T-505).
const ROW: f32 = 7.0 * style::STEP;
/// A list's width where the video is wide enough for it, at the shipped size of its words.
const WIDTH: f32 = 80.0 * style::STEP;
/// The space around a list: to the strip, to the video's edges.
const GAP: f32 = 2.0 * style::STEP;

/// Which list is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum List {
    Audio,
    Subs,
    Files,
    More,
    Chapters,
    Video,
    Editions,
    Devices,
}

impl List {
    fn name(self) -> &'static str {
        match self {
            List::Audio => "audio",
            List::Subs => "subtitles",
            List::Files => "files",
            List::More => "more",
            List::Chapters => "chapters",
            List::Video => "video tracks",
            List::Editions => "editions",
            List::Devices => "audio devices",
        }
    }

    /// Letters filter it.
    fn typed(self) -> bool {
        matches!(self, List::Files | List::Chapters)
    }
}

/// What a line does.
#[derive(Debug, Clone, PartialEq)]
enum Do {
    /// mpv's property to a value.
    Set(&'static str, String),
    /// The file of blik's list.
    Go(ItemId),
    /// The file dialog, for an audio or a subtitle file.
    Load(TrackKind),
    /// Another list in this one's place.
    Open(List),
    /// What follows a video's end: the list again from its start, a file at random.
    LoopList,
    Shuffle,
    /// A button the strip has no room for.
    Press(Part),
}

/// The tracks a file can be loaded for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrackKind {
    Audio,
    Subs,
}

impl TrackKind {
    /// mpv's command that adds a file of this kind and selects it.
    fn command(self) -> &'static str {
        match self {
            TrackKind::Audio => "audio-add",
            TrackKind::Subs => "sub-add",
        }
    }

    /// The file dialog's title, its filter's name and the endings it shows.
    pub(crate) fn dialog(self) -> (&'static str, &'static str, Vec<&'static str>) {
        match self {
            TrackKind::Audio => (
                "Load an audio file",
                "Audio",
                vec![
                    "aac", "ac3", "dts", "eac3", "flac", "m4a", "mka", "mp3", "ogg", "opus", "wav",
                    "wv",
                ],
            ),
            TrackKind::Subs => (
                "Load a subtitle file",
                "Subtitles",
                vec![
                    "ass", "idx", "lrc", "mks", "smi", "srt", "ssa", "sub", "sup", "vtt",
                ],
            ),
        }
    }
}

/// One line.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    text: String,
    /// At the right, dim: a codec, a chapter's time.
    note: String,
    /// What plays or shows now: amber.
    on: bool,
    /// None: greyed, nothing to do.
    act: Option<Do>,
}

impl Row {
    fn new(text: impl Into<String>, act: Do) -> Row {
        Row {
            text: text.into(),
            note: String::new(),
            on: false,
            act: Some(act),
        }
    }

    /// A line of more's that opens `list` with its `n` lines; greyed under `least` of them.
    fn opens(text: &str, list: List, n: usize, least: usize) -> Row {
        Row {
            note: if n == 0 { "none".into() } else { n.to_string() },
            act: (n >= least).then_some(Do::Open(list)),
            ..Row::new(text, Do::Open(list))
        }
    }

    /// A line of more's that turns something on (amber) and off.
    fn turns(text: &str, on: bool, act: Do) -> Row {
        Row {
            on,
            note: if on { "on" } else { "off" }.into(),
            ..Row::new(text, act)
        }
    }
}

/// The open list.
pub(crate) struct Menu {
    pub(crate) list: List,
    /// The button it stands above.
    pub(crate) from: Part,
    /// Where the last frame drew it: its presses and the wheel there are its own.
    pub(crate) rect: Option<egui::Rect>,
    /// The video it was opened on: another one closes it.
    item: Option<ItemId>,
    query: String,
    sel: usize,
    /// The selected line comes into view in this frame.
    reveal: bool,
    /// Not drawn yet: the selection starts on the line that is on.
    fresh: bool,
    files: Option<Files>,
    /// `--verbose`: the line said last.
    said: Option<String>,
}

impl Menu {
    pub(crate) fn new(list: List, from: Part, item: Option<ItemId>) -> Menu {
        Menu {
            list,
            from,
            rect: None,
            item,
            query: String::new(),
            sel: 0,
            reveal: true,
            fresh: true,
            files: None,
            said: None,
        }
    }
}

/// The names of blik's list for the filter: read once per list, matched once per query.
struct Files {
    generation: u64,
    lower: Vec<String>,
    query: String,
    hits: Vec<usize>,
}

/// The places in `lower` whose name holds `query`, in the list's order; every place for an empty one.
fn holding(query: &str, lower: &[String]) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    (0..lower.len())
        .filter(|i| lower[*i].contains(&q))
        .collect()
}

/// mpv's `track-list` as the lines of one type ("video", "audio", "sub"), each setting `prop` to its id.
fn tracks_of(list: Option<&Value>, of_type: &str, prop: &'static str) -> Vec<Row> {
    let word = |t: &Value, k: &str| t.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let yes = |t: &Value, k: &str| t.get(k).and_then(Value::as_bool) == Some(true);
    let number = |t: &Value, k: &str| t.get(k).and_then(Value::as_i64);
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|t| t.get("type").and_then(Value::as_str) == Some(of_type))
        .filter_map(|t| {
            let id = number(t, "id")?;
            let named: Vec<String> = [word(t, "lang"), word(t, "title")]
                .into_iter()
                .filter(|w| !w.is_empty())
                .collect();
            let mut note = word(t, "codec");
            if let Some(n) = number(t, "demux-channel-count") {
                note += &format!(", {n} ch");
            }
            if let (Some(w), Some(h)) = (number(t, "demux-w"), number(t, "demux-h")) {
                note += &format!(", {w}x{h}");
            }
            if yes(t, "external") {
                note += ", a file";
            }
            Some(Row {
                text: if named.is_empty() {
                    format!("track {id}")
                } else {
                    named.join("  ")
                },
                note,
                on: yes(t, "selected"),
                act: Some(Do::Set(prop, id.to_string())),
            })
        })
        .collect()
}

/// The audio's or the subtitles' list: off, each track, a file of the user's.
fn track_rows(list: Option<&Value>, kind: TrackKind) -> Vec<Row> {
    let (of_type, prop) = match kind {
        TrackKind::Audio => ("audio", "aid"),
        TrackKind::Subs => ("sub", "sid"),
    };
    let tracks = tracks_of(list, of_type, prop);
    let mut rows = vec![Row {
        on: !tracks.iter().any(|t| t.on),
        ..Row::new("off", Do::Set(prop, "no".into()))
    }];
    rows.extend(tracks);
    rows.push(Row::new("load a file ...", Do::Load(kind)));
    rows
}

/// mpv's `edition-list`; `now` is its `current-edition`.
fn edition_rows(list: Option<&Value>, now: Option<i64>) -> Vec<Row> {
    let one = |e: &Value| {
        let id = e.get("id")?.as_i64()?;
        let title = e.get("title").and_then(Value::as_str).unwrap_or("");
        Some(Row {
            on: now == Some(id),
            ..Row::new(
                if title.is_empty() {
                    format!("edition {}", id + 1)
                } else {
                    title.to_string()
                },
                Do::Set("edition", id.to_string()),
            )
        })
    };
    let list = list.and_then(Value::as_array).into_iter().flatten();
    list.filter_map(one).collect()
}

/// mpv's `audio-device-list` by its own words; `now` is its `audio-device`.
fn device_rows(list: Option<&Value>, now: Option<&str>) -> Vec<Row> {
    let one = |d: &Value| {
        let name = d.get("name")?.as_str()?;
        let words = d.get("description").and_then(Value::as_str);
        Some(Row {
            on: now == Some(name),
            ..Row::new(words.unwrap_or(name), Do::Set("audio-device", name.into()))
        })
    };
    let list = list.and_then(Value::as_array).into_iter().flatten();
    list.filter_map(one).collect()
}

/// Whether mpv's `loop-file` (false, "no", "inf", a count) loops.
fn loops(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null | Value::Bool(false)) => false,
        Some(v) => v.as_str() != Some("no"),
    }
}

/// The chapters whose name or time holds `query`; `now` is mpv's `chapter` (from 0, -1 before the first).
fn chapter_rows(list: Option<&Value>, now: Option<i64>, query: &str) -> Vec<Row> {
    let q = query.trim().to_lowercase();
    chapters(list)
        .into_iter()
        .enumerate()
        .map(|(k, c)| Row {
            text: c.title,
            note: units::clock(c.time),
            on: now == i64::try_from(k).ok(),
            act: Some(Do::Set("chapter", k.to_string())),
        })
        .filter(|r| r.text.to_lowercase().contains(&q) || r.note.contains(&q))
        .collect()
}

impl App {
    /// A list of the strip is open over the video this view shows.
    pub(crate) fn strip_list_open(&self) -> bool {
        self.vid_strip.menu.is_some() && self.has_video_strip()
    }

    /// The open list takes letters: no key goes past it.
    pub(crate) fn strip_list_typed(&self) -> bool {
        self.strip_list_open() && self.vid_strip.menu.as_ref().is_some_and(|m| m.list.typed())
    }

    /// Whether `chord` is the open list's (it reads it while drawing): a key that moves in it, picks or
    /// closes it.
    pub(crate) fn strip_list_takes(&self, chord: &KeyChord) -> bool {
        self.strip_list_open()
            && matches!(
                chord.key,
                Key::Esc | Key::Enter | Key::Up | Key::Down | Key::PageUp | Key::PageDown
            )
    }

    /// The button `part` of `list`: it opens, or closes where it is open already.
    pub(crate) fn strip_list_press(&mut self, list: List, part: Part) {
        let open = self.vid_strip.menu.take();
        if open.is_some_and(|m| m.from == part) {
            self.strip_list_said_closed();
            return;
        }
        let item = self.playlist.current_id();
        self.vid_strip.menu = Some(Menu::new(list, part, item));
    }

    fn strip_list_said_closed(&self) {
        if self.verbose {
            println!("blik: video strip list closed");
        }
    }

    /// The lines of `m`'s list now, but the files', whose names are drawn from blik's list.
    fn strip_rows(&self, m: &Menu, at: &Layout) -> Vec<Row> {
        let Some(v) = self.video.as_ref() else {
            return Vec::new();
        };
        match m.list {
            List::Audio => track_rows(v.observed("track-list").as_ref(), TrackKind::Audio),
            List::Subs => track_rows(v.observed("track-list").as_ref(), TrackKind::Subs),
            List::Chapters => chapter_rows(
                v.observed("chapter-list").as_ref(),
                v.observed("chapter").and_then(|c| c.as_i64()),
                &m.query,
            ),
            List::More => {
                let mut rows: Vec<Row> = at
                    .gone
                    .iter()
                    .filter(|p| **p != Part::More)
                    .map(|p| Row::new(p.words(), Do::Press(*p)))
                    .collect();
                let n = chapters(v.observed("chapter-list").as_ref()).len();
                rows.push(Row::opens("chapters ...", List::Chapters, n, 1));
                let n = tracks_of(v.observed("track-list").as_ref(), "video", "vid").len();
                rows.push(Row::opens("video track ...", List::Video, n, 2));
                let n = edition_rows(v.observed("edition-list").as_ref(), None).len();
                rows.push(Row::opens("edition ...", List::Editions, n, 2));
                rows.push(Row::new("audio device ...", Do::Open(List::Devices)));
                let on = loops(v.observed("loop-file").as_ref());
                let to = if on { "no" } else { "inf" };
                rows.push(Row::turns(
                    "loop this file",
                    on,
                    Do::Set("loop-file", to.into()),
                ));
                let s = &self.vid_strip;
                rows.push(Row::turns("loop the list", s.loop_list, Do::LoopList));
                rows.push(Row::turns(
                    "shuffle what comes next",
                    s.order.shuffle,
                    Do::Shuffle,
                ));
                rows
            }
            List::Video => tracks_of(v.observed("track-list").as_ref(), "video", "vid"),
            List::Editions => edition_rows(
                v.observed("edition-list").as_ref(),
                v.observed("current-edition").and_then(|e| e.as_i64()),
            ),
            List::Devices => {
                let now = v.observed("audio-device");
                let now = now.as_ref().and_then(Value::as_str);
                device_rows(v.observed("audio-device-list").as_ref(), now)
            }
            List::Files => Vec::new(),
        }
    }

    /// The names of the files' list that hold its query, matched anew when either changed.
    fn strip_files(&self, m: &mut Menu) {
        let generation = self.playlist.generation();
        if m.files.as_ref().is_none_or(|f| f.generation != generation) {
            let names: Vec<String> = self
                .playlist
                .items()
                .iter()
                .map(|i| i.source.label())
                .collect();
            let lower = palette::lower_names(&names);
            m.files = Some(Files {
                generation,
                hits: holding(&m.query, &lower),
                query: m.query.clone(),
                lower,
            });
        }
        if let Some(f) = m.files.as_mut().filter(|f| f.query != m.query) {
            f.hits = holding(&m.query, &f.lower);
            f.query.clone_from(&m.query);
        }
    }

    /// Draw the open list above its button in the video's area, and do what is picked in it.
    pub(crate) fn strip_list_ui(&mut self, ctx: &egui::Context, area: egui::Rect, at: &Layout) {
        let Some(mut m) = self.vid_strip.menu.take() else {
            return;
        };
        // its button is its place: a window made narrower sends the button into more
        let anchor = at.buttons.iter().find(|(p, _)| *p == m.from);
        let Some(&(_, anchor)) = anchor.filter(|_| m.item == self.playlist.current_id()) else {
            self.strip_list_said_closed();
            return;
        };
        let is_files = m.list == List::Files;
        if is_files {
            self.strip_files(&mut m);
        }
        let made = self.strip_rows(&m, at);
        let hits: &[usize] = m
            .files
            .as_ref()
            .filter(|_| is_files)
            .map_or(&[], |f| &f.hits);
        let items = self.playlist.items();
        let cursor = self.playlist.cursor();
        let count = if is_files { hits.len() } else { made.len() };
        let row = |k: usize| -> Option<Row> {
            if !is_files {
                return made.get(k).cloned();
            }
            let i = *hits.get(k)?;
            let it = items.get(i)?;
            Some(Row {
                on: i == cursor,
                note: (i + 1).to_string(),
                ..Row::new(it.source.label(), Do::Go(it.id))
            })
        };
        let on = if is_files {
            hits.iter().position(|i| *i == cursor)
        } else {
            made.iter().position(|r| r.on)
        };
        // on what is on; mpv's first answer to a new question comes a moment later
        if let Some(k) = on.filter(|_| m.fresh && m.list != List::More) {
            m.sel = k;
            m.reveal = true;
            m.fresh = false;
        }
        // --- its place: over the button, right edges together, inside the video ---
        let side = at.strip.height();
        let row_h = (side * 7.0 / 8.0).max(ROW);
        let text = style::strip_text(side);
        let width = (WIDTH * text / style::BODY).min(area.width() - 2.0 * GAP);
        let head = row_h;
        let most = (at.strip.min.y - area.min.y - 2.0 * GAP - head - 2.0 * GAP).max(row_h);
        let fits = ((most / row_h).floor() as usize).max(1);
        let list_h = count.clamp(1, fits) as f32 * row_h;
        let right = anchor
            .max
            .x
            .clamp(area.min.x + GAP + width, area.max.x - GAP);
        // --- its keys ---
        use egui::Key as K;
        let hit = |k: K| ctx.input(|i| i.key_pressed(k));
        let esc = hit(K::Escape);
        let last = count.saturating_sub(1);
        let was = m.sel.min(last);
        m.sel = if hit(K::ArrowDown) {
            (was + 1).min(last)
        } else if hit(K::ArrowUp) {
            was.saturating_sub(1)
        } else if hit(K::PageDown) {
            (was + fits).min(last)
        } else if hit(K::PageUp) {
            was.saturating_sub(fits)
        } else {
            was
        };
        m.reveal |= m.sel != was;
        m.fresh &= m.sel == was;
        let mut picked = (hit(K::Enter) && !esc).then_some(m.sel);
        // --- drawn ---
        let mut first_row = None;
        let query_before = m.query.clone();
        let shown = egui::Area::new(self.ui_id("strip_list"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(right, at.strip.min.y - GAP))
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .constrain(false)
            .show(ctx, |ui| {
                let front = style::list_frame(ui).inner_margin(0.0);
                style::floating(ui, style::Level::Menu, front, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if m.list.typed() {
                        let hint = if is_files {
                            "part of a name"
                        } else {
                            "part of a name or a time"
                        };
                        let field = egui::TextEdit::singleline(&mut m.query)
                            .hint_text(hint)
                            .font(style::prop(text))
                            .margin(egui::vec2(3.0 * style::STEP, 1.5 * style::STEP))
                            .desired_width(f32::INFINITY);
                        let r = ui.add_sized([width, head], field);
                        if !r.has_focus() {
                            r.request_focus();
                        }
                    } else {
                        let (r, _) =
                            ui.allocate_exact_size([width, head].into(), egui::Sense::hover());
                        ui.painter().text(
                            r.left_center() + egui::vec2(3.0 * style::STEP, 0.0),
                            egui::Align2::LEFT_CENTER,
                            m.list.name(),
                            style::prop(text),
                            ui.visuals().weak_text_color(),
                        );
                    }
                    ui.style_mut().spacing.scroll = egui::style::ScrollStyle::thin();
                    let mut scroll = egui::ScrollArea::vertical()
                        .max_height(list_h)
                        .min_scrolled_height(list_h)
                        .auto_shrink([false, false]);
                    if std::mem::take(&mut m.reveal) && count > fits {
                        // the selected line in the middle of what shows
                        let to = m.sel as f32 * row_h - (list_h - row_h) / 2.0;
                        scroll = scroll.vertical_scroll_offset(to.max(0.0));
                    }
                    scroll.show_rows(ui, row_h, count.max(1), |ui, range| {
                        for k in range {
                            let (r, resp) = ui.allocate_exact_size(
                                egui::vec2(width, row_h),
                                egui::Sense::click(),
                            );
                            let Some(line) = row(k) else {
                                // mpv has not answered yet, or the filter left none
                                line_text(
                                    ui,
                                    r,
                                    if m.query.is_empty() {
                                        "..."
                                    } else {
                                        "no name holds that"
                                    },
                                    "",
                                    text,
                                    ui.visuals().weak_text_color(),
                                );
                                continue;
                            };
                            first_row.get_or_insert((k, r));
                            if resp.clicked() {
                                picked = Some(k);
                            }
                            draw_row(ui, r, &resp, &line, text, k == m.sel);
                        }
                    });
                });
            });
        let rect = shown.response.rect;
        m.rect = Some(rect);
        if m.query != query_before {
            m.sel = 0;
            m.reveal = true;
            picked = None;
            ctx.request_repaint();
        }
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !rect.contains(p) && !anchor.contains(p))
        });
        if self.verbose {
            let ppp = ctx.pixels_per_point();
            // the lines by their number: a file's name is drawn, never logged
            let mut line = format!(
                "blik: video strip list {} at {}",
                m.list.name(),
                px(rect, ppp)
            );
            if let Some((k, r)) = first_row {
                line += &format!("; line {k} at {}", px(r, ppp));
            }
            line += &format!(
                "; lines {count}; on {}",
                on.map_or("-".into(), |k| k.to_string())
            );
            if m.said.as_ref() != Some(&line) {
                println!("{line}");
                m.said = Some(line);
            }
        }
        let act = picked.and_then(row).and_then(|r| r.act);
        match act {
            Some(Do::Open(list)) => {
                let from = m.from;
                self.vid_strip.menu = Some(Menu::new(list, from, m.item));
                ctx.request_repaint();
            }
            Some(act) => {
                self.strip_list_said_closed();
                self.strip_list_do(act, ctx);
            }
            None if esc || outside => {
                self.strip_list_said_closed();
                ctx.request_repaint();
            }
            None => self.vid_strip.menu = Some(m),
        }
    }

    fn strip_list_do(&mut self, act: Do, ctx: &egui::Context) {
        if self.verbose {
            match &act {
                Do::Set(name, value) => println!("blik: video strip sets {name} {value}"),
                Do::Go(_) => println!("blik: video strip goes to a file"),
                Do::Load(kind) => println!("blik: video strip loads with {}", kind.command()),
                Do::LoopList => println!(
                    "blik: video strip loops the list {}",
                    !self.vid_strip.loop_list
                ),
                Do::Shuffle => println!(
                    "blik: video strip shuffles {}",
                    !self.vid_strip.order.shuffle
                ),
                Do::Press(_) | Do::Open(_) => {}
            }
        }
        match act {
            Do::Set(name, value) => {
                if let Some(v) = self.video.as_ref() {
                    v.command_soon(&["set", name, &value]);
                }
            }
            Do::Go(id) => match self.playlist.index_of(id) {
                Some(i) => self.go(i),
                None => self.alert("that file left the list".to_string()),
            },
            Do::Load(kind) => self.open_track_dialog(kind, ctx),
            Do::LoopList => self.vid_strip.loop_list = !self.vid_strip.loop_list,
            Do::Shuffle => {
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(1, |d| d.as_nanos() as u64);
                self.vid_strip.order = Order::new(!self.vid_strip.order.shuffle, seed);
            }
            Do::Press(part) => self.video_strip_run(part, ctx),
            Do::Open(_) => {}
        }
        ctx.request_repaint();
    }

    /// The file picked for a track (`dialog.rs`): mpv adds and selects it; one it cannot read is said.
    pub(crate) fn load_track(&mut self, kind: TrackKind, path: &std::path::Path) {
        let Some(v) = self.video.as_ref() else {
            self.alert("no video is shown any more".to_string());
            return;
        };
        match path.to_str() {
            Some(p) => v.add_track(kind.command(), p),
            None => self.alert(format!("{}: the name is not UTF-8", path.display())),
        }
    }
}

/// Words at the left of `r`, `size` high, cut with an ellipsis before `note` at its right.
fn line_text(ui: &egui::Ui, r: egui::Rect, text: &str, note: &str, size: f32, ink: egui::Color32) {
    let painter = ui.painter_at(r);
    let pad = 3.0 * style::STEP;
    let end = if note.is_empty() {
        r.max.x - pad
    } else {
        painter
            .text(
                egui::pos2(r.max.x - pad, r.center().y),
                egui::Align2::RIGHT_CENTER,
                note,
                style::prop(size * style::SMALL / style::BODY),
                ink.gamma_multiply(0.75),
            )
            .min
            .x
            - pad
    };
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), style::prop(size), ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width((end - r.min.x - pad).max(0.0));
    let galley = painter.layout_job(job);
    let at = egui::pos2(r.min.x + pad, r.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, ink);
}

/// A line: amber while on, the selection's fill under the keys' line, the hover's under the pointer.
fn draw_row(
    ui: &egui::Ui,
    r: egui::Rect,
    resp: &egui::Response,
    line: &Row,
    size: f32,
    selected: bool,
) {
    let v = ui.visuals();
    let live = line.act.is_some();
    let (fill, ink) = match (line.on, selected, live) {
        (true, ..) => (Some(style::PRESS), style::PRESS_INK),
        (_, true, true) => (Some(v.selection.bg_fill), v.selection.stroke.color),
        (_, _, false) => (None, v.weak_text_color()),
        _ if resp.hovered() => (Some(v.widgets.hovered.weak_bg_fill), v.text_color()),
        _ => (None, v.text_color()),
    };
    if let Some(f) = fill {
        ui.painter().rect_filled(r, 0.0, f);
    }
    if line.on && (selected || resp.hovered()) {
        let edge = egui::Stroke::new(2.0, style::PRESS_INK);
        ui.painter()
            .rect_stroke(r.shrink(2.0), 0.0, edge, egui::StrokeKind::Inside);
    }
    line_text(ui, r, &line.text, &line.note, size, ink);
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, live, line.on, line.text.clone())
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn texts(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| r.text.as_str()).collect()
    }

    #[test]
    fn a_track_list_starts_with_off_and_ends_with_a_file() {
        let list = json!([
            {"type": "video", "id": 1, "selected": true, "codec": "h264"},
            {"type": "audio", "id": 1, "selected": true, "codec": "aac", "lang": "eng", "demux-channel-count": 2},
            {"type": "audio", "id": 2, "selected": false, "codec": "opus", "title": "Commentary", "lang": "eng"},
            {"type": "sub", "id": 1, "selected": false, "codec": "subrip"},
            {"type": "sub", "id": 2, "selected": false, "codec": "ass", "external": true, "title": "cs.ass"},
        ]);
        let a = track_rows(Some(&list), TrackKind::Audio);
        assert_eq!(
            texts(&a),
            ["off", "eng", "eng  Commentary", "load a file ..."]
        );
        assert_eq!((a[0].on, a[1].on, a[2].on), (false, true, false));
        assert_eq!(a[1].note, "aac, 2 ch");
        assert_eq!(a[2].act, Some(Do::Set("aid", "2".into())));
        let s = track_rows(Some(&list), TrackKind::Subs);
        assert_eq!(texts(&s), ["off", "track 1", "cs.ass", "load a file ..."]);
        assert!(s[0].on, "no subtitle is selected");
        assert_eq!(s[2].note, "ass, a file");
        assert_eq!(s[0].act, Some(Do::Set("sid", "no".into())));
        assert_eq!(s[3].act, Some(Do::Load(TrackKind::Subs)));
        // nothing heard from mpv yet: off and a file
        assert_eq!(
            texts(&track_rows(None, TrackKind::Subs)),
            ["off", "load a file ..."]
        );
    }

    #[test]
    fn the_chapters_filter_by_name_and_time_and_keep_their_number() {
        let list = json!([{"title": "Start", "time": 0.0}, {"title": "Middle", "time": 70.0}, {"title": "Finish", "time": 95.0}]);
        let all = chapter_rows(Some(&list), Some(1), "");
        assert_eq!(texts(&all), ["Start", "Middle", "Finish"]);
        assert!(all[1].on && !all[0].on);
        let one = chapter_rows(Some(&list), Some(-1), " FIN");
        assert_eq!(texts(&one), ["Finish"]);
        assert_eq!(one[0].act, Some(Do::Set("chapter", "2".into())));
        assert_eq!(
            texts(&chapter_rows(Some(&list), None, "01:")),
            ["Middle", "Finish"]
        );
    }

    #[test]
    fn the_rest_of_more_reads_mpvs_lists() {
        let eds =
            json!([{"id": 0, "title": "Theatrical", "default": true}, {"id": 1, "default": false}]);
        let e = edition_rows(Some(&eds), Some(1));
        assert_eq!(texts(&e), ["Theatrical", "edition 2"]);
        assert!(e[1].on && !e[0].on);
        let devs =
            json!([{"name": "auto", "description": "Autoselect device"}, {"name": "pipewire/x"}]);
        let d = device_rows(Some(&devs), Some("auto"));
        assert_eq!(texts(&d), ["Autoselect device", "pipewire/x"]);
        assert!(d[0].on);
        assert_eq!(d[1].act, Some(Do::Set("audio-device", "pipewire/x".into())));
        let vid = json!([{"type": "video", "id": 1, "selected": true, "codec": "h264", "demux-w": 1280, "demux-h": 720}]);
        assert_eq!(
            tracks_of(Some(&vid), "video", "vid")[0].note,
            "h264, 1280x720"
        );
        // one of them is no choice; one chapter is a place to go
        assert_eq!(Row::opens("edition ...", List::Editions, 1, 2).act, None);
        assert!(Row::opens("chapters ...", List::Chapters, 1, 1)
            .act
            .is_some());
        for (v, on) in [
            (json!(false), false),
            (json!("no"), false),
            (json!("inf"), true),
            (json!(3), true),
            (json!(null), false),
        ] {
            assert_eq!(loops(Some(&v)), on, "{v}");
        }
        assert!(!loops(None));
    }

    #[test]
    fn the_files_filter_keeps_the_lists_order() {
        let lower =
            palette::lower_names(&["B-Rain.mkv".into(), "a.mkv".into(), "Rain 2.mp4".into()]);
        assert_eq!(holding("", &lower), [0, 1, 2]);
        assert_eq!(holding(" RAIN ", &lower), [0, 2]);
        assert!(holding("snow", &lower).is_empty());
    }
}
