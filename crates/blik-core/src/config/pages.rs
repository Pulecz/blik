//! The settings of config.toml as people read them (T-627, D-518): each has a plain name, a sentence and a control, and stands
//! in a group on a page. The settings window draws this table and knows no setting of its own. What a setting may be is still
//! said where it is read; the tests below hold the two together.

use super::edit::default_of;
use std::collections::HashMap;
use std::sync::LazyLock;
pub use toml::Value;
use Control::{Beside, Command, Door as Behind, Names, Number, One, Switch, Text, Theme};

/// A word as the file has it, and what a person reads for it.
type Words = &'static [(&'static str, &'static str)];

/// What changes a setting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    /// On and off, by these two words; `true` and `false` stand for the values without quotes.
    Switch(&'static str, &'static str),
    /// One of a few short words, all in sight.
    Beside(Words),
    /// One of these, from a list. An empty word is no line in the file.
    One(Words),
    /// The same with the user's own themes behind them.
    Theme(Words),
    Number(Slider),
    /// A text, and what stands there while it is empty.
    Text(&'static str),
    /// A few names with a comma between them, and what stands there while there is none.
    Names(&'static str),
    /// A program and its words with a blank between them, and what runs without one.
    Command(&'static str),
    /// Not one value: another place has it.
    Door(Door),
}

/// What is behind a row that is not one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    Colors,
    Icon,
    Targets,
    Keys,
    OpenWith,
}

const SWITCH: Control = Switch("true", "false");

/// A number: how far its slider goes, and how far one that is typed may go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slider {
    pub low: f64,
    pub high: f64,
    pub step: f64,
    pub unit: &'static str,
    /// What 0 means, where it is no number.
    pub zero: Option<&'static str>,
    pub least: f64,
    pub most: f64,
    /// Whether it may have a point.
    pub parts: bool,
}

const fn slider(low: f64, high: f64, step: f64, unit: &'static str) -> Slider {
    Slider {
        low,
        high,
        step,
        unit,
        zero: None,
        least: low,
        most: high,
        parts: false,
    }
}

impl Slider {
    const fn zero(mut self, word: &'static str) -> Self {
        self.zero = Some(word);
        self
    }

    const fn typed(mut self, least: f64, most: f64) -> Self {
        (self.least, self.most) = (least, most);
        self
    }

    const fn parts(mut self) -> Self {
        self.parts = true;
        self
    }

    /// One step up or down from `n`, which may lie between two steps or beyond the slider's end.
    pub fn next(&self, n: f64, up: bool) -> f64 {
        let at = (n - self.low) / self.step;
        let near = at.round();
        let on_one = (at - near).abs() < 1e-6;
        let to = match (up, on_one) {
            (true, true) => near + 1.0,
            (true, false) => at.ceil(),
            (false, true) => near - 1.0,
            (false, false) => at.floor(),
        };
        let to = round(self.low + to * self.step).clamp(self.low, self.high);
        // a typed number beyond the end stays where the slider cannot follow
        if (up && to < n) || (!up && to > n) {
            n
        } else {
            to
        }
    }

    /// The step nearest to where the slider was dragged.
    pub fn near(&self, n: f64) -> f64 {
        let at = ((n - self.low) / self.step).round();
        round(self.low + at * self.step).clamp(self.low, self.high)
    }

    pub fn words(&self, n: f64) -> String {
        match self.zero {
            Some(word) if n == 0.0 => word.to_string(),
            _ => format!("{}{}", round(n), self.unit),
        }
    }

    /// What was typed: a number with or without its unit, or the word for 0.
    pub fn read(&self, typed: &str) -> Result<f64, String> {
        let typed = typed.trim();
        if self.zero.is_some_and(|w| w.eq_ignore_ascii_case(typed)) {
            return Ok(0.0);
        }
        let number = typed
            .strip_suffix(self.unit.trim())
            .unwrap_or(typed)
            .trim()
            .replace(',', ".");
        let within = |n: &f64| (self.least..=self.most).contains(n);
        let whole = |n: &f64| self.parts || n.fract() == 0.0;
        number
            .parse::<f64>()
            .ok()
            .filter(|n| within(n) && whole(n))
            .ok_or_else(|| {
                let kind = if self.parts {
                    "a number"
                } else {
                    "a whole number"
                };
                format!("{kind} from {} to {}", self.least, self.most)
            })
    }

    pub fn value(&self, n: f64) -> Value {
        if self.parts {
            Value::Float(round(n))
        } else {
            Value::Integer(n as i64)
        }
    }
}

/// Without the last digits a sum of steps such as 0.1 leaves.
fn round(n: f64) -> f64 {
    (n * 1000.0).round() / 1000.0
}

/// The number in `v`, whole or not.
pub fn number(v: &Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|n| n as f64))
}

/// Whether two values say the same; 4 and 4.0 do.
pub fn same(a: &Value, b: &Value) -> bool {
    match (number(a), number(b)) {
        (Some(a), Some(b)) => a == b,
        _ => a == b,
    }
}

impl Control {
    /// The words to pick from.
    pub fn choices(&self) -> Words {
        match self {
            Beside(w) | One(w) | Theme(w) => w,
            _ => &[],
        }
    }

    /// `word` of the file as a value: `true` and `false` have no quotes there; an empty word is no line.
    pub fn picked(&self, word: &str) -> Option<Value> {
        match (self, word) {
            (Switch("true", _), _) => Some(Value::Boolean(word == "true")),
            (One(_), "") => None,
            _ => Some(Value::from(word)),
        }
    }

    /// Whether a switch is on.
    pub fn is_on(&self, v: Option<&Value>) -> bool {
        match (self, v) {
            (Switch("true", _), Some(v)) => v.as_bool() == Some(true),
            (Switch(on, _), Some(v)) => v.as_str() == Some(on),
            _ => false,
        }
    }

    /// The setting as a text to change: what a field holds.
    pub fn text(&self, v: Option<&Value>) -> String {
        let Some(v) = v else {
            return String::new();
        };
        let list = |apart: fn(char) -> bool, between: &str| {
            let words = v.as_array().into_iter().flatten().filter_map(Value::as_str);
            let quoted = words.map(|w| {
                if w.is_empty() || w.trim() != w || w.contains(|c| apart(c) || c == '"') {
                    format!("\"{}\"", w.replace('"', "\"\""))
                } else {
                    w.to_string()
                }
            });
            quoted.collect::<Vec<_>>().join(between)
        };
        match (self, v) {
            (Names(_), Value::Array(_)) => list(|c| c == ',', ", "),
            (Command(_), Value::Array(_)) => list(char::is_whitespace, " "),
            (_, Value::String(s)) => s.clone(),
            (Number(_), v) => number(v).map_or(v.to_string(), |n| round(n).to_string()),
            (_, v) => v.to_string(),
        }
    }

    /// The setting in words: what stands on the control and what a screen reader says.
    pub fn words(&self, v: Option<&Value>) -> String {
        let text = self.text(v);
        match self {
            Switch(..) => if self.is_on(v) { "on" } else { "off" }.to_string(),
            Number(s) => v.and_then(number).map_or(text, |n| s.words(n)),
            Text(empty) | Names(empty) | Command(empty) if text.is_empty() => empty.to_string(),
            _ => {
                // an empty word stands for no line in the file
                let known = self.choices().iter().find(|(word, _)| *word == text);
                known.map_or(text, |(_, said)| said.to_string())
            }
        }
    }

    /// What was typed into the field as a value for the file.
    pub fn typed(&self, text: &str) -> Result<Value, String> {
        let list = |apart: fn(char) -> bool| {
            split(text, apart).map(|w| Value::Array(w.into_iter().map(Value::from).collect()))
        };
        match self {
            Number(s) => s.read(text).map(|n| s.value(n)),
            Names(_) => list(|c| c == ','),
            Command(_) => list(char::is_whitespace),
            _ => Ok(Value::from(text.trim())),
        }
    }
}

/// The words of `text` between the signs that `apart` names. One in double quotes may hold such a sign, and `""` is a quote in it.
fn split(text: &str, apart: fn(char) -> bool) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut open, mut quoted) = (false, false);
    let mut done = |word: &mut String, quoted: &mut bool| {
        let said = std::mem::take(word);
        if std::mem::take(quoted) {
            words.push(said);
        } else if !said.trim().is_empty() {
            words.push(said.trim().to_string());
        }
    };
    let mut signs = text.chars().peekable();
    while let Some(c) = signs.next() {
        match c {
            '"' if open && signs.next_if_eq(&'"').is_some() => word.push('"'),
            '"' if open => open = false,
            '"' if !quoted && word.trim().is_empty() => {
                word.clear();
                (open, quoted) = (true, true);
            }
            _ if open => word.push(c),
            _ if apart(c) => done(&mut word, &mut quoted),
            // blanks between a quote's end and the comma
            _ if quoted && c.is_whitespace() => {}
            _ => word.push(c),
        }
    }
    if open {
        return Err("a quote in it has no end".into());
    }
    done(&mut word, &mut quoted);
    Ok(words)
}

/// One setting: a line of a page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    /// Its table and its name in the file, `view.sort`; a door has the name of what is behind it.
    pub key: &'static str,
    pub name: &'static str,
    pub says: &'static str,
    pub control: Control,
    /// Read only when blik starts.
    pub next_start: bool,
}

const fn row(key: &'static str, name: &'static str, says: &'static str, control: Control) -> Row {
    Row {
        key,
        name,
        says,
        control,
        next_start: false,
    }
}

impl Row {
    const fn next_start(mut self) -> Self {
        self.next_start = true;
        self
    }

    /// Its table and its name, `None` for a door.
    pub fn place(&self) -> Option<(&'static str, &'static str)> {
        match self.control {
            Behind(_) => None,
            _ => self.key.split_once('.'),
        }
    }

    /// How the file has it: `[view] sort`.
    pub fn in_file(&self) -> String {
        match self.key.split_once('.') {
            Some((table, name)) => format!("[{table}] {name}"),
            None => format!("[{}]", self.key),
        }
    }

    /// What it is without a line in the file.
    pub fn default(&self) -> Option<Value> {
        // each is looked up in the template's 1,200 lines, and a step in the window asks for all of them
        static ALL: LazyLock<HashMap<&str, Value>> = LazyLock::new(|| {
            let of = |row: &Row| {
                let (table, name) = row.place()?;
                Some((row.key, default_of(table, name)?))
            };
            all().filter_map(|p| of(p.row)).collect()
        });
        ALL.get(self.key).cloned()
    }

    /// Whether it does something in this build on this system; `videos`: whether the program plays them.
    pub fn is_here(&self, videos: bool) -> bool {
        let table = self.key.split('.').next().unwrap_or_default();
        let runs_wasm = cfg!(feature = "wasm");
        match (table, self.key) {
            // Windows and macOS: blik does it itself, or by the system's own program
            ("clipboard", _) => cfg!(all(unix, not(target_os = "macos"))),
            ("links", _) => !cfg!(target_os = "macos"),
            ("video", _) | (_, "plugins.video" | "grid.video_slideshow" | "info.video_fields") => {
                videos
            }
            ("ipc", _) | (_, "plugins.ipc") => cfg!(feature = "ipc"),
            ("http", _) | (_, "plugins.http") => cfg!(feature = "http"),
            // built in, without the cage of the others
            (_, "plugins.xmp") => true,
            ("plugins", _) => runs_wasm,
            _ => true,
        }
    }
}

/// A few settings that belong together, under a short heading.
pub struct Group {
    pub name: &'static str,
    pub rows: &'static [Row],
}

pub struct Page {
    pub id: &'static str,
    pub name: &'static str,
    pub groups: &'static [Group],
}

/// Where a setting stands.
#[derive(Clone, Copy)]
pub struct Place {
    pub page: &'static Page,
    pub group: &'static Group,
    pub row: &'static Row,
}

/// Every row with its page and its group, in the order of the window.
pub fn all() -> impl Iterator<Item = Place> {
    PAGES.iter().flat_map(|page| {
        let groups = page.groups.iter();
        groups.flat_map(move |group| group.rows.iter().map(move |row| Place { page, group, row }))
    })
}

/// The rows that hold every word of `typed`: in the name, the one before it, the sentence, the group, the choices or the name in
/// the file.
pub fn find(typed: &str) -> impl Iterator<Item = Place> {
    let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
    all().filter(move |p| {
        let choices = p.row.control.choices().iter();
        let said: Vec<&str> = choices.flat_map(|(word, said)| [*word, *said]).collect();
        let row = p.row;
        let hay = format!(
            "{}\n{}\n{}\n{}\n{}\n{}\n{}",
            row.name,
            row.says,
            p.group.name,
            row.key,
            row.in_file(),
            said.join("\n"),
            crate::names::before_setting(row.key)
        );
        let hay = hay.to_lowercase();
        words.iter().all(|w| hay.contains(w.as_str()))
    })
}

const WHEN: Words = &[
    ("windowed", "In a window"),
    ("fullscreen", "In full screen"),
    ("always", "Always"),
    ("never", "Never"),
];

/// The ways to draw that the reader takes on this system.
const RENDERERS: Words = if cfg!(target_os = "macos") {
    &[
        ("glow", "OpenGL"),
        ("vulkan", "Metal"),
        ("vulkan-performance", "Metal (more memory)"),
    ]
} else if cfg!(windows) {
    &[
        ("glow", "OpenGL"),
        ("vulkan", "Vulkan"),
        ("vulkan-performance", "Vulkan (more memory)"),
        ("dx12", "DirectX 12"),
        ("gl", "OpenGL (wgpu)"),
    ]
} else {
    &[
        ("glow", "OpenGL"),
        ("vulkan", "Vulkan"),
        ("vulkan-performance", "Vulkan (more memory)"),
        ("gl", "OpenGL (wgpu)"),
    ]
};

/// The pages of the settings window. One setting a line, or two where its words are many; formatted it has 1,300 lines.
#[rustfmt::skip]
pub const PAGES: &[Page] = &[
Page { id: "look", name: "Appearance", groups: &[
    Group { name: "Theme", rows: &[
        row("ui.theme", "Theme", "Your own from the folder themes are listed too",
            Theme(&[("dark", "Dark"), ("black", "Black, for OLED screens"), ("grey", "Grey, for judging colour"),
                ("high-contrast", "High contrast")])),
        row("colors", "Custom colours", "Fifteen colours you can change on top of the theme", Behind(Door::Colors)),
        row("view.transparency", "Transparency", "What is behind the transparent parts of a picture",
            Beside(&[("checker", "Checkerboard"), ("background", "Background colour")])),
    ] },
    Group { name: "Window", rows: &[
        row("ui.chrome", "Toolbars", "F10 shows and hides the menu bar at any time",
            One(&[("minimal", "None"), ("menus", "Menu bar"), ("toolbar", "Toolbar"), ("full", "Menu bar and toolbar")])),
        row("icon", "Application icon", "One of three cats, in the menu and the task list", Behind(Door::Icon)),
    ] },
    Group { name: "Controls over the picture", rows: &[
        row("view.picture_strip", "Show controls on hover", "Previous, slideshow, next and the position in the folder",
            SWITCH),
        row("view.strip_height", "Height of the controls", "On pictures and videos; text and icons grow with it",
            Number(slider(24.0, 64.0, 2.0, " px"))),
        row("view.strip_neighbour_preview", "Show preview thumbnail", "Over the buttons for previous and next", SWITCH),
    ] },
] },
Page { id: "pictures", name: "Pictures", groups: &[
    Group { name: "Sorting", rows: &[
        row("view.sort", "Sort by", "Date and size read each file, slow on a network",
            One(&[("natural", "Natural order, 2 before 10"), ("name", "Name"), ("mtime", "Date modified"),
                ("size", "File size")])),
        row("view.sort_reverse", "Reverse order", "The last one first", SWITCH),
        row("view.recursive", "Include subfolders", "For a folder given on the command line", SWITCH),
        row("view.list_end", "After the last picture", "Press the same key again to go there",
            One(&[("folder", "Go to the next folder"), ("first", "Loop folder"), ("stop", "Stop")])),
    ] },
    Group { name: "Zoom", rows: &[
        row("view.fullscreen_fit", "Zoom in full screen", "F11 switches full screen on and off",
            One(&[("fit", "Fit to window"), ("actual", "Actual size"), ("width", "Fit width"), ("height", "Fit height"),
                ("fill", "Fill window")])),
        row("view.strip_detect", "Long strips: fit width, start at the top", "Such as web comics; the wheel scrolls on",
            SWITCH),
        row("view.remember", "Keep zoom of each picture", "When you return to it",
            Beside(&[("session", "Until blik closes"), ("off", "Off")])),
        row("view.loupe", "Magnifying lens", "What shift+z goes through",
            Beside(&[("both", "Both"), ("panel", "Panel"), ("lens", "Lens")])),
    ] },
    Group { name: "Colour management", rows: &[
        row("view.colour_management", "Use colour profiles", "Pictures in Adobe RGB or Display P3 look right", SWITCH),
        row("view.wide_colour", "Wide colour gamut", "On screens that show more than sRGB",
            Beside(&[("auto", "Automatic"), ("on", "On"), ("off", "Off")])).next_start(),
        row("view.hdr", "HDR", "While the screen is in HDR mode",
            Beside(&[("auto", "Automatic"), ("off", "Off")])).next_start(),
    ] },
] },
Page { id: "slideshow", name: "Slideshow", groups: &[
    Group { name: "Playback", rows: &[
        row("view.slideshow_secs", "Delay between pictures", "[ and ] change it while it runs",
            Number(slider(0.5, 60.0, 0.5, " s").typed(0.1, 86400.0).parts())),
        row("view.slideshow_step", "Delay step", "How much [ and ] change the delay",
            Number(slider(0.1, 10.0, 0.1, " s").typed(0.1, 60.0).parts())),
        row("view.slideshow_order", "Order", "Shift+s switches it",
            Beside(&[("in-order", "As sorted"), ("shuffle", "Random")])),
        row("view.slideshow_loop", "Loop slideshow", "Starts again after the last picture", SWITCH),
        row("view.slideshow_hover_pause", "Pause on hover", "Goes on when the pointer leaves the picture", SWITCH),
    ] },
    Group { name: "Transition", rows: &[
        row("view.slideshow_transition", "Transition effect", "Fade blends one picture into the next",
            Beside(&[("none", "None"), ("fade", "Fade")])),
        row("view.slideshow_fade_ms", "Transition duration", "For the fade",
            Number(slider(50.0, 3000.0, 50.0, " ms").typed(50.0, 10000.0))),
        row("view.slideshow_scroll", "Scroll long pictures", "Strips, and comic pages as wide as the window",
            Beside(&[("steps", "In steps"), ("smooth", "Smoothly")])),
        row("view.slideshow_scroll_secs", "Time per screen", "While a long picture scrolls",
            Number(slider(0.5, 30.0, 0.5, " s").typed(0.1, 86400.0).parts())),
    ] },
    Group { name: "Progress bar", rows: &[
        row("view.slideshow_progress", "Show progress bar", "Fills until the next picture comes", One(WHEN)),
        row("view.slideshow_progress_px", "Progress bar height", "On videos too", Number(slider(1.0, 20.0, 1.0, " px"))),
        row("view.slideshow_progress_color", "Progress bar colour", "As #rrggbb or R,G,B; on videos too", Text("white")),
    ] },
    Group { name: "Collage", rows: &[
        row("collage.count", "Pictures per page", "+ and - change it", Number(slider(1.0, 24.0, 1.0, ""))),
        row("collage.layouts", "Layouts", "The key v goes through them in this order", Names("All four")),
        row("collage.slideshow", "Slideshow changes", "The key r switches it",
            Beside(&[("pages", "Whole page"), ("rolling", "One picture")])),
    ] },
] },
Page { id: "info", name: "Information", groups: &[
    Group { name: "Info panel", rows: &[
        row("info.shows", "Info panel shows", "The key i shows and hides it",
            Beside(&[("full", "All details"), ("short", "Short"), ("both", "Short, then all")])),
        row("info.fields", "Fields of the short panel", "Field names from the manual, separated by commas", Names("None")),
        row("info.full_fields", "Fields of the full panel", "Camera, lens and time of a photo are among them",
            Names("None")),
        row("info.video_fields", "Fields for videos", "Shift+i shows mpv's own statistics", Names("None")),
    ] },
    Group { name: "More about the picture", rows: &[
        row("plugins.histogram", "Histogram", "Of red, green and blue", SWITCH),
        row("plugins.colours", "Dominant colours", "Five swatches under the histogram", SWITCH),
        row("plugins.xmp", "Rating and colour label", "From the .xmp sidecar file of a photo", SWITCH),
        row("plugins.assess", "Sharpness, brightness and noise", "Shown as numbers", SWITCH),
        row("plugins.brisque", "Picture quality score", "BRISQUE: 0 is best, 100 is worst", SWITCH),
        row("plugins.shake", "Camera shake warning", "When the shutter was slow for the lens", SWITCH),
        row("plugins.tilt", "Tilted horizon", "By how many degrees; nothing is rotated", SWITCH),
        row("plugins.phone", "Phone processing", "Such as HDR+ made of several frames", SWITCH),
        row("plugins.screenshot", "Detect screenshots", "By flat colours, sharp edges and no camera data", SWITCH),
    ] },
    Group { name: "Messages", rows: &[
        row("view.key_answers", "On-screen messages", "What each key did; warnings are always shown", SWITCH),
    ] },
] },
Page { id: "grid", name: "Grid", groups: &[
    Group { name: "Thumbnails", rows: &[
        row("grid.shape", "View at start", "Grid, rows or details",
            One(&[("", "Last used"), ("folder", "Grid"), ("rows", "Rows"), ("details", "Details")])),
        row("grid.cell", "Thumbnail size", "Of the longer side; + and - change it",
            Number(slider(96.0, 512.0, 8.0, " px"))),
        row("grid.names", "Show file names", "Shift+n switches it", SWITCH),
        row("grid.name_format", "Name template", "{name} {ext} {size} {dims} {date} {time} {rating} {label}",
            Text("File name")),
        row("grid.stars", "Show rating", "Stars in the corner, from the .xmp sidecar file", SWITCH),
        row("grid.line", "Status bar", "Position, name, selection and sort order", SWITCH),
    ] },
    Group { name: "Burst photos", rows: &[
        row("grid.bursts", "Group burst photos", "Three or more in a row; alt+g switches it",
            Beside(&[("line", "Joined"), ("folded", "Collapsed"), ("off", "Off")])),
        row("grid.burst_gap_s", "Longest gap in a burst", "From one photo to the next",
            Number(slider(0.0, 10.0, 1.0, " s"))),
        row("cull.group_gap_s", "Gap between time groups", "When sorted by date; ctrl+right goes to the next group",
            Number(slider(0.0, 120.0, 1.0, " s").typed(0.0, 86400.0))),
    ] },
    Group { name: "Video thumbnails", rows: &[
        row("grid.video_slideshow", "Animated video thumbnails", "Six pictures of each video in turn",
            One(&[("selected", "Current video"), ("hover", "On hover"), ("both", "Current and on hover"),
                ("off", "Off")])),
    ] },
] },
Page { id: "folders", name: "Folders", groups: &[
    Group { name: "Folder tree", rows: &[
        row("tree.open_on_start", "Show folder tree at start", "The key t shows and hides it", SWITCH),
        row("tree.start", "Root of the tree", "Where the tree begins",
            One(&[("places", "Places"), ("root", "Root folder"), ("folder", "Current folder")])),
        row("tree.width", "Tree width", "At start; drag its edge to change it",
            Number(slider(160.0, 800.0, 10.0, " px").typed(160.0, 2000.0))),
        row("tree.show_hidden", "Show hidden folders", "The key . switches it", SWITCH),
        row("tree.counts", "Show file counts", "Only for the folders in sight", SWITCH),
        row("tree.count_below", "Count subfolders of closed folders", "Slow on a network", SWITCH),
    ] },
    Group { name: "Startup and opening", rows: &[
        row("session.resume", "Restore last session", "Opens the last folder and picture at start", SWITCH).next_start(),
        row("session.remember", "Number of remembered folders", "The oldest is dropped first",
            Number(slider(1.0, 500.0, 1.0, "").typed(1.0, 1000.0))),
        row("tree.recent", "Number of recent folders", "Ctrl+r lists them", Number(slider(0.0, 100.0, 1.0, ""))),
        row("view.open_folder_recursive", "Open folders with their subfolders", "For ctrl+shift+o", SWITCH),
        row("advanced.open_folder_limit", "Most files in a folder", "So a whole disk is not opened by mistake",
            Number(slider(0.0, 200000.0, 1000.0, " files").zero("No limit").typed(0.0, 100000000.0))),
        row("ui.picker_path_line", "Show path field in the open dialog", "Ready for typing when the dialog opens", SWITCH),
    ] },
    Group { name: "Refresh", rows: &[
        row("files.watch", "Refresh on file change", "New files appear, deleted ones go", SWITCH),
    ] },
] },
Page { id: "videos", name: "Videos", groups: &[
    Group { name: "Playback", rows: &[
        row("plugins.video", "Video playback", "With mpv's library", SWITCH).next_start(),
        row("video.at_end", "After a video ends", "After the last one blik closes",
            Beside(&[("next", "Play next"), ("stay", "Stop")])),
        row("video.single_ui", "Video controls", "mpv's own scripts need mpv's controls",
            Beside(&[("blik", "blik"), ("uosc", "mpv or uosc")])).next_start(),
        row("video.progress", "Show progress bar", "How much has been played", One(WHEN)),
        row("video.hint", "Show mpv's keys at the first video", "? lists them at any time", Switch("once", "help")),
    ] },
] },
Page { id: "tiles", name: "Video tiles", groups: &[
    Group { name: "Tiles", rows: &[
        row("video.tiles", "Most tiles at once", "Further files take turns",
            Number(slider(1.0, 24.0, 1.0, "").typed(1.0, 99.0))),
        row("video.tiles_layout", "Layout", "Alt+l goes through them",
            One(&[("grid", "Grid"), ("centre", "Large in the centre"), ("best", "Best fit"), ("mosaic", "Mosaic")])),
        row("video.tile_sound", "Sound", "Which videos you hear",
            Beside(&[("focused", "Active tile"), ("all", "All tiles")])),
        row("video.tile_focus", "Activate a tile by", "Tab does it too",
            Beside(&[("pointer", "Hover"), ("click", "Click")])),
        row("video.tile_fill", "Other tiles while one is maximized", "",
            Beside(&[("pause", "Pause"), ("play", "Keep playing")])),
        row("video.tile_outline_secs", "Hide border of the active tile after", "Any key shows it again",
            Number(slider(0.0, 30.0, 1.0, " s").zero("Never").typed(0.0, 86400.0).parts())),
    ] },
    Group { name: "Tile toolbar", rows: &[
        row("video.tiles_bar", "Position", "Layout, pause, sound and close for all tiles",
            One(&[("bottom", "Bottom"), ("top", "Top"), ("left", "Left"), ("right", "Right"), ("off", "Off")])),
        row("video.tiles_bar_hide_secs", "Hide after", "Comes back when the pointer is at its edge",
            Number(slider(0.0, 30.0, 1.0, " s").zero("Never, keeps its place").typed(0.0, 86400.0).parts())),
        row("video.tiles_close_all_confirm", "Confirm closing all tiles", "Alt+q twice closes them", SWITCH),
    ] },
    Group { name: "Compare clips", rows: &[
        row("video.clip_framedrop", "Drop late frames", "Otherwise every frame is shown, even late", Switch("vo", "no")),
        row("video.clip_back_frames_mib", "Video memory for stepping back", "On the graphics card",
            Number(slider(0.0, 8192.0, 256.0, " MB").zero("None").typed(0.0, 1048576.0))),
    ] },
] },
Page { id: "sorting", name: "File handling", groups: &[
    Group { name: "Keys 1 to 9", rows: &[
        row("targets", "Folders for keys 1 to 9", "A key moves the picture there, shift copies it", Behind(Door::Targets)),
        row("cull.arm_on_start", "Keys active at start", "Otherwise press c first", SWITCH),
    ] },
    Group { name: "Companion files", rows: &[
        row("cull.companions", "Companion files", "Raw photo, .xmp and notes of the same name move along", SWITCH),
        row("cull.companion_exts", "Extensions of companion files", "Separated by commas", Names("None")),
    ] },
    Group { name: "Undo", rows: &[
        row("undo.depth", "Undo steps", "Until blik closes", Number(slider(1.0, 1000.0, 1.0, ""))),
        row("edit.undo", "Keep the original for undo", "Before a picture file is changed",
            One(&[("trash", "In the trash"), ("memory", "In memory"), ("off", "No")])),
        row("edit.undo_memory_mb", "Memory for originals", "While they are kept in memory",
            Number(slider(64.0, 8192.0, 64.0, " MB").typed(1.0, 65536.0))),
    ] },
] },
Page { id: "editing", name: "Editing and export", groups: &[
    Group { name: "Rotate", rows: &[
        row("edit.rotate_keeps_mtime", "Keep file date", "So the picture keeps its place when sorted by date", SWITCH),
        row("edit.jpeg_lossy_fallback", "Allow lossy JPEG rotation", "Where lossless is not possible; asks first", SWITCH),
        row("edit.jpeg_fallback_quality", "JPEG quality for rotation", "For lossy rotation; 95 looks like the original",
            Number(slider(1.0, 100.0, 1.0, ""))),
    ] },
    Group { name: "Crop", rows: &[
        row("edit.crop_aspect_ratios", "Aspect ratios", "While shift is held, such as 3:2, upright too", Names("None")),
        row("edit.crop_thirds", "Rule of thirds", "Guide lines inside the crop frame", SWITCH),
    ] },
    Group { name: "Export", rows: &[
        row("batch.export_dir", "Output folder", "For alt+s and alt+x", Text("export, next to the picture")),
        row("batch.shrink_size", "Longest side", "Smaller pictures are not enlarged",
            Number(slider(256.0, 8192.0, 64.0, " px").typed(16.0, 65535.0))),
        row("batch.jpeg_quality", "JPEG quality", "", Number(slider(1.0, 100.0, 1.0, ""))),
        row("batch.webp_quality", "WebP quality", "", Number(slider(1.0, 100.0, 1.0, ""))),
        row("batch.avif_quality", "AVIF quality", "", Number(slider(1.0, 100.0, 1.0, ""))),
        row("batch.avif_speed", "AVIF speed", "1 is slow and small, 10 is fast", Number(slider(1.0, 10.0, 1.0, ""))),
        row("batch.metadata", "Keep metadata", "Camera, location, colour profile and rating", Switch("all", "none")),
        row("batch.jobs", "Number of threads", "Each one needs memory",
            Number(slider(0.0, 32.0, 1.0, "").zero("Automatic").typed(0.0, 64.0))),
    ] },
    Group { name: "Command line", rows: &[
        row("organize.rename_pattern", "Rename pattern", "For blik rename: %Y %m %d %H %M %S {name} {model} {n}", Text("")),
        row("organize.folder_pattern", "Date folder pattern", "For blik datefolders, with the same placeholders", Text("")),
        row("plugins.genre", "{genre} in patterns", "Portrait, landscape and so on, guessed from the photo", SWITCH),
        row("sheet.theme", "Contact sheet theme", "For blik sheet",
            Beside(&[("dark", "Dark"), ("light", "Light"), ("print", "Print")])),
        row("sheet.background", "Contact sheet background", "As #rrggbb or R,G,B", Text("From theme")),
        row("sheet.ink", "Contact sheet text colour", "As #rrggbb or R,G,B", Text("From theme")),
    ] },
] },
Page { id: "keys", name: "Keyboard and mouse", groups: &[
    Group { name: "Keyboard", rows: &[
        row("keys", "Keyboard shortcuts", "All commands and their keys, to view and change", Behind(Door::Keys)),
    ] },
    Group { name: "Mouse", rows: &[
        row("mouse.click_navigates", "Click goes to the next picture", "A right click goes back and opens no menu", SWITCH),
    ] },
    Group { name: "Preview", rows: &[
        row("plugins.lut", "LUT preview", "Shift+l; .cube files, nothing is saved", SWITCH),
        row("plugins.peaking", "Focus peaking", "Shift+f; green is sharp, red is overexposed", SWITCH),
    ] },
] },
Page { id: "others", name: "External programs", groups: &[
    Group { name: "Open with", rows: &[
        row("open_with", "Programs", "The key e starts the first one, o lists all of them", Behind(Door::OpenWith)),
    ] },
    Group { name: "Links", rows: &[
        row("links.folders", "Allowed folders", "A link can only open files in these folders",
            Names("None, links are refused")),
        row("links.program", "File manager", "Shows the file of a link, {path}; spaces between arguments",
            Command("System default")),
    ] },
    Group { name: "Clipboard", rows: &[
        row("clipboard.image_command", "Command to copy a picture", "{mime} is its type; spaces between arguments",
            Command("wl-copy")),
        row("clipboard.text_command", "Command to copy a path", "Spaces between arguments", Command("wl-copy")),
    ] },
    Group { name: "Remote control", rows: &[
        row("ipc.server", "Start remote control with blik", "Through a socket only you can open",
            Switch("auto", "off")).next_start(),
        row("plugins.ipc", "Allow remote control", "On the command line too", SWITCH).next_start(),
    ] },
    Group { name: "URLs", rows: &[
        row("plugins.http", "Open URLs", "With http and https; the pictures stay in memory", SWITCH),
        row("http.max_mb", "Maximum download size", "", Number(slider(1.0, 4096.0, 1.0, " MB"))),
    ] },
    Group { name: "Plugins", rows: &[
        row("plugins.wasm", "Enable plugins", "Those of the page Information, sandboxed", SWITCH),
    ] },
] },
Page { id: "speed", name: "Performance", groups: &[
    Group { name: "Graphics", rows: &[
        row("perf.gpu", "Hardware acceleration", "Videos do not play without it", SWITCH).next_start(),
        row("perf.renderer", "Renderer", "Videos need OpenGL", One(RENDERERS)).next_start(),
        row("advanced.jpeg_scaled_first_paint", "Fast preview of large JPEGs", "Full resolution comes when you zoom",
            SWITCH),
    ] },
    Group { name: "Memory", rows: &[
        row("perf.cache_mb", "Preload cache", "More makes next and previous faster",
            Number(slider(32.0, 4096.0, 32.0, " MB"))),
        row("perf.decode_max_mb", "Maximum picture size", "In memory: width x height x 4 bytes",
            Number(slider(256.0, 65536.0, 256.0, " MB"))),
    ] },
    Group { name: "Thumbnails", rows: &[
        row("perf.thumb_workers", "Thumbnail threads", "Faster, but needs more memory",
            Number(slider(1.0, 64.0, 1.0, ""))).next_start(),
        row("perf.thumb_cache", "Cache thumbnails", "On disk, shared with file managers", SWITCH),
    ] },
    Group { name: "Logging", rows: &[
        row("log.events", "Write log file", "Numbers only, no file or folder names", SWITCH).next_start(),
    ] },
] },
];

#[cfg(test)]
mod tests {
    use super::super::edit::{change, every_setting};
    use super::super::parse;
    use super::*;
    use std::collections::HashSet;

    /// What the reader says of `value` in the setting's place: nothing when it takes it.
    fn said(row: &Row, value: &Value) -> Vec<String> {
        let (table, name) = row.place().unwrap();
        let read = parse(&change("", table, name, Some(value)).unwrap(), "t");
        read.errors.into_iter().chain(read.warnings).collect()
    }

    #[test]
    fn every_setting_blik_reads_stands_on_one_page() {
        let known: Vec<String> = every_setting()
            .filter(|(table, _)| *table != "colors")
            .map(|(table, name)| format!("{table}.{name}"))
            .collect();
        let shown: Vec<&str> = all()
            .filter_map(|p| p.row.place().map(|_| p.row.key))
            .collect();
        let missing: Vec<_> = known
            .iter()
            .filter(|k| !shown.contains(&k.as_str()))
            .collect();
        let unknown: Vec<_> = shown
            .iter()
            .filter(|k| !known.iter().any(|n| n == *k))
            .collect();
        assert!(missing.is_empty(), "on no page: {missing:?}");
        assert!(
            unknown.is_empty(),
            "blik reads no such setting: {unknown:?}"
        );
        let mut seen = HashSet::new();
        for p in all() {
            assert!(seen.insert(p.row.key), "{} stands twice", p.row.key);
        }
    }

    #[test]
    fn names_and_sentences_fit_on_a_line_and_differ_on_a_page() {
        assert!((5..=15).contains(&PAGES.len()));
        for page in PAGES {
            let mut seen = HashSet::new();
            for row in page.groups.iter().flat_map(|g| g.rows) {
                let at = format!("{}: {}", page.name, row.key);
                assert!((1..=44).contains(&row.name.chars().count()), "{at}");
                assert!(row.says.chars().count() <= 62, "{at}");
                assert!(!row.name.ends_with('.') && !row.says.ends_with('.'), "{at}");
                assert!(seen.insert(row.name), "{at}: a name twice");
                // the file's own words are what the window is there to spare people
                assert!(!row.name.contains('_') && !row.says.contains('_'), "{at}");
            }
        }
    }

    /// The control has the values the reader takes: each word, and a number at both ends and no further.
    #[test]
    fn a_control_has_the_values_that_are_read() {
        for row in all().map(|p| p.row).filter(|r| r.place().is_some()) {
            let takes = |v: &Value| said(row, v).is_empty();
            let refused = |v: &Value| !said(row, v).is_empty();
            match row.control {
                Switch(on, off) => {
                    for word in [on, off] {
                        let v = row.control.picked(word).unwrap();
                        assert!(takes(&v), "{} = {v}", row.key);
                        assert_eq!(row.control.is_on(Some(&v)), word == on);
                    }
                }
                Beside(words) | One(words) => {
                    for v in words.iter().filter_map(|(w, _)| row.control.picked(w)) {
                        assert!(takes(&v), "{} = {v}: {:?}", row.key, said(row, &v));
                    }
                    let odd = said(row, &Value::from("no-such-word")).join(" ");
                    // the reader names what it takes; the window offers all of that
                    let said: Vec<&str> = odd.split(" | ").collect();
                    for (i, part) in said.iter().enumerate().filter(|_| said.len() > 1) {
                        let word = if i == 0 {
                            part.split(' ').next_back()
                        } else {
                            part.split([' ', ',', ')']).next()
                        };
                        let word = word.unwrap().trim_matches(['(', '"']);
                        assert!(words.iter().any(|(w, _)| *w == word), "{}: {word}", row.key);
                    }
                    assert!(!odd.is_empty(), "{} takes any word", row.key);
                }
                Number(s) => {
                    for n in [s.low, s.high, s.least, s.most] {
                        assert!(takes(&s.value(n)), "{} = {n}", row.key);
                        assert_eq!(s.read(&s.words(n)), Ok(n), "{}", row.key);
                    }
                    let bit = if s.parts { 0.01 } else { 1.0 };
                    for n in [s.least - bit, s.most + 1.0] {
                        assert!(refused(&s.value(n)), "{} takes {n}", row.key);
                        assert!(s.read(&n.to_string()).is_err(), "{} {n}", row.key);
                    }
                    assert_eq!(s.parts, takes(&Value::Float(s.high - 0.5)), "{}", row.key);
                }
                _ => {}
            }
        }
    }

    #[test]
    fn a_default_is_shown_as_what_it_is() {
        for row in all().map(|p| p.row).filter(|r| r.place().is_some()) {
            let Some(default) = row.default() else {
                // nothing stands for it: the control says what then happens
                assert!(!row.control.words(None).is_empty(), "{}", row.key);
                continue;
            };
            let words = row.control.words(Some(&default));
            match row.control {
                Beside(w) | One(w) | Theme(w) => {
                    assert!(w.iter().any(|(_, s)| *s == words), "{}: {words}", row.key);
                }
                Number(s) => {
                    let n = number(&default).unwrap();
                    assert!((s.low..=s.high).contains(&n), "{}: {n}", row.key);
                    assert!(same(&s.value(n), &default), "{}", row.key);
                }
                Text(_) | Names(_) | Command(_) => {
                    let text = row.control.text(Some(&default));
                    assert_eq!(row.control.typed(&text), Ok(default), "{}", row.key);
                }
                _ => {}
            }
        }
    }

    #[test]
    fn a_slider_goes_by_its_steps_and_leaves_what_lies_beyond() {
        let s = slider(0.5, 60.0, 0.5, " s").typed(0.1, 86_400.0).parts();
        assert_eq!((s.next(4.0, true), s.next(4.0, false)), (4.5, 3.5));
        assert_eq!((s.next(4.2, true), s.next(4.2, false)), (4.5, 4.0));
        assert_eq!((s.next(60.0, true), s.next(0.5, false)), (60.0, 0.5));
        assert_eq!((s.next(300.0, true), s.next(300.0, false)), (300.0, 60.0));
        assert_eq!((s.next(0.1, false), s.next(0.1, true)), (0.1, 0.5));
        let tenth = slider(0.1, 10.0, 0.1, " s").parts();
        assert_eq!(tenth.next(0.2, true), 0.3);
        assert_eq!(tenth.near(0.2999), 0.3);
        assert_eq!(tenth.value(0.1 + 0.2), Value::Float(0.3));
        let secs = slider(0.0, 30.0, 1.0, " s").zero("never").parts();
        assert_eq!(
            (secs.words(0.0), secs.words(2.5)),
            ("never".into(), "2.5 s".into())
        );
        assert_eq!(secs.read("Never"), Ok(0.0));
        assert_eq!(secs.read(" 2,5 s"), Ok(2.5));
        assert_eq!(secs.read("many"), Err("a number from 0 to 30".into()));
        assert_eq!(secs.read("inf"), Err("a number from 0 to 30".into()));
        let whole = slider(1.0, 24.0, 1.0, "");
        assert_eq!(whole.read("2.5"), Err("a whole number from 1 to 24".into()));
        assert_eq!(whole.value(5.0), Value::Integer(5));
    }

    #[test]
    fn names_and_words_come_back_as_they_were() {
        let list = |w: &[&str]| Value::Array(w.iter().map(|w| Value::from(*w)).collect());
        let some = [
            list(&[]),
            list(&["a"]),
            list(&["a", "b c", "C:\\x y\\z"]),
            list(&["/a, b", "say \"hi\"", "\"", "", " x "]),
        ];
        for v in &some {
            for c in [Names(""), Command("")] {
                let text = c.text(Some(v));
                assert_eq!(c.typed(&text).as_ref(), Ok(v), "{c:?}: {text}");
            }
        }
        let c = Command("");
        assert_eq!(
            c.typed("ds  --reveal {path} "),
            Ok(list(&["ds", "--reveal", "{path}"]))
        );
        assert_eq!(c.typed("\"my ds\" {path}"), Ok(list(&["my ds", "{path}"])));
        let n = Names("");
        assert_eq!(
            n.typed(" 3:2 ,1:1,, \"a,b\" , "),
            Ok(list(&["3:2", "1:1", "a,b"]))
        );
        assert_eq!(n.typed("a, \"b"), Err("a quote in it has no end".into()));
        assert_eq!(n.words(Some(&list(&[]))), "");
        assert_eq!(Names("none").words(Some(&list(&[]))), "none");
    }

    #[test]
    fn a_search_goes_over_names_groups_choices_and_the_file() {
        let found = |typed: &str| -> Vec<&str> { find(typed).map(|p| p.row.key).collect() };
        assert_eq!(found("sort_rev"), ["view.sort_reverse"]);
        assert_eq!(found("[view] sort_rev"), ["view.sort_reverse"]);
        assert_eq!(found("SHUFFLED"), ["view.slideshow_order"]);
        assert!(found("more memory graphics").contains(&"perf.renderer"));
        assert!(found("memory").len() > 5);
        assert!(found("no such thing at all").is_empty());
        assert_eq!(found("").len(), all().count());
    }

    #[test]
    fn what_this_build_has_not_is_not_shown() {
        let shown = |videos: bool| -> Vec<&str> {
            all()
                .filter(|p| p.row.is_here(videos))
                .map(|p| p.row.key)
                .collect()
        };
        assert!(shown(true).contains(&"video.tiles"));
        for key in shown(false) {
            assert!(!key.starts_with("video."), "{key}");
        }
        let with = |table: &str| shown(true).iter().filter(|k| k.starts_with(table)).count();
        assert_eq!(with("ipc.") > 0, cfg!(feature = "ipc"));
        assert_eq!(with("http.") > 0, cfg!(feature = "http"));
        assert_eq!(
            shown(true).contains(&"plugins.histogram"),
            cfg!(feature = "wasm")
        );
        assert_eq!(with("clipboard.") > 0, cfg!(target_os = "linux"));
        assert!(shown(true).contains(&"plugins.xmp"));
    }
}
