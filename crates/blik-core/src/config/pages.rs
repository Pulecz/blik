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

/// The rows that hold every word of `typed`: in the name, the sentence, the group, the choices or the name in the file.
pub fn find(typed: &str) -> impl Iterator<Item = Place> {
    let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
    all().filter(move |p| {
        let choices = p.row.control.choices().iter();
        let said: Vec<&str> = choices.flat_map(|(word, said)| [*word, *said]).collect();
        let row = p.row;
        let hay = format!(
            "{}\n{}\n{}\n{}\n{}\n{}",
            row.name,
            row.says,
            p.group.name,
            row.key,
            row.in_file(),
            said.join("\n")
        );
        let hay = hay.to_lowercase();
        words.iter().all(|w| hay.contains(w.as_str()))
    })
}

const WHEN: Words = &[
    ("windowed", "in the window"),
    ("fullscreen", "in full screen"),
    ("always", "always"),
    ("never", "never"),
];

/// The ways to draw that the reader takes on this system.
const RENDERERS: Words = if cfg!(target_os = "macos") {
    &[
        ("glow", "OpenGL"),
        ("vulkan", "Metal, least memory"),
        ("vulkan-performance", "Metal, big blocks"),
    ]
} else if cfg!(windows) {
    &[
        ("glow", "OpenGL"),
        ("vulkan", "Vulkan, least memory"),
        ("vulkan-performance", "Vulkan, big blocks"),
        ("dx12", "DirectX 12"),
        ("gl", "OpenGL by wgpu"),
    ]
} else {
    &[
        ("glow", "OpenGL"),
        ("vulkan", "Vulkan, least memory"),
        ("vulkan-performance", "Vulkan, big blocks"),
        ("gl", "OpenGL by wgpu"),
    ]
};

/// The pages of the settings window. One setting a line, or two where its words are many; formatted it has 1,300 lines.
#[rustfmt::skip]
pub const PAGES: &[Page] = &[
Page { id: "look", name: "Look", groups: &[
    Group { name: "Colours", rows: &[
        row("ui.theme", "Theme", "Yours from the folder themes are in the list too",
            Theme(&[("dark", "Dark"), ("black", "Black, for OLED screens"), ("grey", "Grey, for judging colour"),
                ("high-contrast", "High contrast")])),
        row("colors", "Single colours", "Fifteen of them, each laid over the theme", Behind(Door::Colors)),
        row("view.transparency", "Behind see-through pictures", "A picture without a ground of its own",
            Beside(&[("checker", "Checkerboard"), ("background", "Plain")])),
    ] },
    Group { name: "Around the picture", rows: &[
        row("ui.chrome", "Bars", "F10 shows and hides the menu bar at any time",
            One(&[("minimal", "none"), ("menus", "a menu bar"), ("toolbar", "a toolbar"), ("full", "both")])),
        row("icon", "blik's icon", "One of three cats, in the menu and the task list", Behind(Door::Icon)),
    ] },
    Group { name: "Bar over a picture", rows: &[
        row("view.picture_strip", "Show it when the pointer is near", "Previous, slideshow, next and the place in the folder",
            SWITCH),
        row("view.strip_height", "Its height", "On pictures and videos; words and icons grow with it",
            Number(slider(24.0, 64.0, 2.0, " px"))),
        row("view.strip_neighbour_preview", "Small picture over < and >", "Shows what the button would go to", SWITCH),
    ] },
] },
Page { id: "pictures", name: "Pictures", groups: &[
    Group { name: "Order", rows: &[
        row("view.sort", "Sort by", "Time and size read each file, slow on a network",
            One(&[("natural", "name, 2 before 10"), ("name", "name, letter by letter"), ("mtime", "time of the file"),
                ("size", "size")])),
        row("view.sort_reverse", "Backwards", "The last one first", SWITCH),
        row("view.recursive", "With all folders below", "For a folder given on the command line", SWITCH),
        row("view.list_end", "After the last picture", "The same key a second time goes there",
            One(&[("folder", "the next folder"), ("first", "the first one again"), ("stop", "nowhere")])),
    ] },
    Group { name: "Size in the window", rows: &[
        row("view.fullscreen_fit", "In full screen", "F11 switches to it",
            One(&[("fit", "all of it in sight"), ("actual", "its real size"), ("width", "as wide as the screen"),
                ("height", "as high as the screen"), ("fill", "no edge left free")])),
        row("view.strip_detect", "Long strips open at their top", "As wide as the window, and the wheel reads on", SWITCH),
        row("view.remember", "Zoom of a picture you return to", "Kept until blik ends",
            Beside(&[("session", "As you left it"), ("off", "Fitted")])),
        row("view.loupe", "The loupe is", "What shift+z steps through",
            Beside(&[("both", "Both"), ("panel", "A panel"), ("lens", "A lens")])),
    ] },
    Group { name: "Colour", rows: &[
        row("view.colour_management", "Follow a picture's colour profile", "Adobe RGB or Display P3 look as they were meant",
            SWITCH),
        row("view.wide_colour", "Colours past sRGB", "On a screen that can show them",
            Beside(&[("auto", "Automatic"), ("on", "Always"), ("off", "Never")])).next_start(),
        row("view.hdr", "Real brightness of HDR", "While the screen is in HDR",
            Beside(&[("auto", "Automatic"), ("off", "Never")])).next_start(),
    ] },
] },
Page { id: "slideshow", name: "Slideshow", groups: &[
    Group { name: "Time and order", rows: &[
        row("view.slideshow_secs", "Seconds for a picture", "[ and ] change it while it runs",
            Number(slider(0.5, 60.0, 0.5, " s").typed(0.1, 86400.0).parts())),
        row("view.slideshow_step", "[ and ] change it by", "In the slideshow and on its bar",
            Number(slider(0.1, 10.0, 0.1, " s").typed(0.1, 60.0).parts())),
        row("view.slideshow_order", "Order", "Shift+s switches it",
            Beside(&[("in-order", "As listed"), ("shuffle", "Shuffled")])),
        row("view.slideshow_loop", "Begin again after the last one", "Else it ends there", SWITCH),
        row("view.slideshow_hover_pause", "Wait while the pointer is over it", "And go on when it leaves", SWITCH),
    ] },
    Group { name: "From one to the next", rows: &[
        row("view.slideshow_transition", "Change", "Fade lays one picture over the other",
            Beside(&[("none", "At once"), ("fade", "Fade")])),
        row("view.slideshow_fade_ms", "A fade takes", "While the change is a fade",
            Number(slider(50.0, 3000.0, 50.0, " ms").typed(50.0, 10000.0))),
        row("view.slideshow_scroll", "Long pictures are read", "A strip, or a comic's page as wide as the window",
            Beside(&[("steps", "In steps"), ("smooth", "Evenly")])),
        row("view.slideshow_scroll_secs", "One screen of them takes", "The last one waits as long as any picture",
            Number(slider(0.5, 30.0, 0.5, " s").typed(0.1, 86400.0).parts())),
    ] },
    Group { name: "Line at the bottom edge", rows: &[
        row("view.slideshow_progress", "Show it", "How much of a picture's time is gone", One(WHEN)),
        row("view.slideshow_progress_px", "How thick", "On videos too", Number(slider(1.0, 20.0, 1.0, " px"))),
        row("view.slideshow_progress_color", "Its colour", "As #rrggbb or R,G,B; on videos too", Text("white")),
    ] },
    Group { name: "Collage", rows: &[
        row("collage.count", "Pictures on a page", "+ and - change it", Number(slider(1.0, 24.0, 1.0, ""))),
        row("collage.layouts", "Layouts, in this order", "v goes through them", Names("all four")),
        row("collage.slideshow", "The slideshow there changes", "r switches it",
            Beside(&[("pages", "The page"), ("rolling", "One picture")])),
    ] },
] },
Page { id: "info", name: "Information", groups: &[
    Group { name: "Panel on i", rows: &[
        row("info.shows", "i shows", "And i again hides it",
            Beside(&[("full", "Everything"), ("short", "The short one"), ("both", "Short, then all")])),
        row("info.fields", "In the short one", "Names from the manual, a comma between them", Names("nothing")),
        row("info.full_fields", "In the full one", "Camera, lens and time of a photo are among them", Names("nothing")),
        row("info.video_fields", "On a video", "Shift+i shows mpv's own page", Names("nothing")),
    ] },
    Group { name: "What it adds to a picture", rows: &[
        row("plugins.histogram", "Histogram", "Of red, green and blue", SWITCH),
        row("plugins.colours", "Five main colours", "As swatches under the histogram", SWITCH),
        row("plugins.xmp", "Stars and label", "From the .xmp file beside a photo", SWITCH),
        row("plugins.assess", "Sharpness, brightness and noise", "As plain numbers", SWITCH),
        row("plugins.brisque", "Quality as one number", "BRISQUE: 0 is best, 100 is worst", SWITCH),
        row("plugins.shake", "Risk of a shaken photo", "A slow shutter for the lens that was used", SWITCH),
        row("plugins.tilt", "Tilted photos", "By how many degrees; nothing is turned", SWITCH),
        row("plugins.phone", "What a phone did to its photo", "Such as HDR+ of several frames", SWITCH),
        row("plugins.screenshot", "Screenshots are named", "Flat colours, sharp edges and no camera", SWITCH),
    ] },
    Group { name: "At the bottom of the window", rows: &[
        row("view.key_answers", "Each key says what it did", "Else only warnings and what was done to a file", SWITCH),
    ] },
] },
Page { id: "grid", name: "Grid", groups: &[
    Group { name: "Cells", rows: &[
        row("grid.shape", "View at the start", "One shape, rows or a list",
            One(&[("", "the one used last"), ("folder", "one shape for all"), ("rows", "rows, no gaps"),
                ("details", "a list with sizes and dates")])),
        row("grid.cell", "Size of a cell", "Its longer side; + and - change it", Number(slider(96.0, 512.0, 8.0, " px"))),
        row("grid.names", "Names under the pictures", "Shift+n switches them", SWITCH),
        row("grid.name_format", "What stands there", "{name} {ext} {size} {dims} {date} {time} {rating} {label}",
            Text("the name")),
        row("grid.stars", "Stars in the corner", "From the .xmp file beside a photo", SWITCH),
        row("grid.line", "Line under the grid", "The place, the name, what is marked, the order", SWITCH),
    ] },
    Group { name: "Photos taken in a row", rows: &[
        row("grid.bursts", "Three or more of them", "Alt+g folds and opens them",
            Beside(&[("line", "Joined"), ("folded", "One cell"), ("off", "As any")])),
        row("grid.burst_gap_s", "At most so far apart", "From one photo to the next", Number(slider(0.0, 10.0, 1.0, " s"))),
        row("cull.group_gap_s", "A new group after a pause of", "Ordered by time; ctrl+right goes to the next group",
            Number(slider(0.0, 120.0, 1.0, " s").typed(0.0, 86400.0))),
    ] },
    Group { name: "Videos in the grid", rows: &[
        row("grid.video_slideshow", "Flip through their pictures", "Six of each video, by turns",
            One(&[("selected", "under the cursor"), ("hover", "under the pointer"), ("both", "under both"),
                ("off", "never")])),
    ] },
] },
Page { id: "folders", name: "Folders", groups: &[
    Group { name: "Folder tree", rows: &[
        row("tree.open_on_start", "Show it at the start", "t shows and hides it", SWITCH),
        row("tree.start", "It begins with", "The first rows of the tree",
            One(&[("places", "your places"), ("root", "the whole disk"), ("folder", "the open folder")])),
        row("tree.width", "Its width", "At the start; its edge can be dragged",
            Number(slider(160.0, 800.0, 10.0, " px").typed(160.0, 2000.0))),
        row("tree.show_hidden", "Show hidden folders", ". switches it", SWITCH),
        row("tree.counts", "Count the files of each folder", "Only of those in sight", SWITCH),
        row("tree.count_below", "Count below closed folders too", "Slow on a network", SWITCH),
    ] },
    Group { name: "Opening", rows: &[
        row("session.resume", "Go on where you were", "The folder and the picture of last time", SWITCH).next_start(),
        row("session.remember", "Folders it remembers", "The oldest is forgotten",
            Number(slider(1.0, 500.0, 1.0, "").typed(1.0, 1000.0))),
        row("tree.recent", "Folders in the list of recent ones", "Ctrl+r opens it", Number(slider(0.0, 100.0, 1.0, ""))),
        row("view.open_folder_recursive", "Open folder takes those below too", "Ctrl+shift+o", SWITCH),
        row("advanced.open_folder_limit", "Refuse a folder with more than", "A slip on a whole disk would take minutes",
            Number(slider(0.0, 200000.0, 1000.0, " files").zero("never refuse").typed(0.0, 100000000.0))),
        row("ui.picker_path_line", "Type the path at once", "In the box for opening a file", SWITCH),
    ] },
    Group { name: "While a folder is open", rows: &[
        row("files.watch", "Follow what others change in it", "New files come into the list, deleted ones leave", SWITCH),
    ] },
] },
Page { id: "videos", name: "Videos", groups: &[
    Group { name: "Playing", rows: &[
        row("plugins.video", "Play videos", "Through mpv's library", SWITCH).next_start(),
        row("video.at_end", "At a video's end", "Next goes on by itself, and ends blik after the last",
            Beside(&[("next", "Next file"), ("stay", "Stay there")])),
        row("video.single_ui", "Buttons on it", "mpv's own scripts run with mpv's only",
            Beside(&[("blik", "blik's"), ("uosc", "mpv's or uosc's")])).next_start(),
        row("video.progress", "Line at the bottom edge", "How much has been played", One(WHEN)),
        row("video.hint", "Say mpv's keys at the first video", "? lists them at any time", Switch("once", "help")),
    ] },
] },
Page { id: "tiles", name: "Video tiles", groups: &[
    Group { name: "Several videos at once", rows: &[
        row("video.tiles", "At most", "More files take turns", Number(slider(1.0, 24.0, 1.0, "").typed(1.0, 99.0))),
        row("video.tiles_layout", "Layout", "Alt+l goes through them",
            One(&[("grid", "all alike"), ("centre", "a big one in the middle"), ("best", "the largest possible"),
                ("mosaic", "no black between them")])),
        row("video.tile_sound", "Sound", "Of the one with the keys, or of every one",
            Beside(&[("focused", "One"), ("all", "All of them")])),
        row("video.tile_focus", "The keys go to a tile by", "Tab does it too",
            Beside(&[("pointer", "The pointer"), ("click", "A click")])),
        row("video.tile_fill", "When one fills the window", "The others meanwhile",
            Beside(&[("pause", "Pause"), ("play", "Play on")])),
        row("video.tile_outline_secs", "Hide the frame of the active one after", "Any key shows it again",
            Number(slider(0.0, 30.0, 1.0, " s").zero("never").typed(0.0, 86400.0).parts())),
    ] },
    Group { name: "Bar of the window", rows: &[
        row("video.tiles_bar", "Where", "Layouts, pause, sound and close for all",
            One(&[("bottom", "at the bottom"), ("top", "at the top"), ("left", "at the left"), ("right", "at the right"),
                ("off", "no bar")])),
        row("video.tiles_bar_hide_secs", "Hide it after", "It comes back at its edge",
            Number(slider(0.0, 30.0, 1.0, " s").zero("never, own place").typed(0.0, 86400.0).parts())),
        row("video.tiles_close_all_confirm", "Ask before all are closed", "Alt+q twice closes them", SWITCH),
    ] },
    Group { name: "Comparing short clips", rows: &[
        row("video.clip_framedrop", "Skip pictures that come late", "Else they are shown late, all of them",
            Switch("vo", "no")),
        row("video.clip_back_frames_mib", "Memory for steps back", "Of the graphics card",
            Number(slider(0.0, 8192.0, 256.0, " MB").zero("none").typed(0.0, 1048576.0))),
    ] },
] },
Page { id: "sorting", name: "Move and undo", groups: &[
    Group { name: "Keys 1 to 9", rows: &[
        row("targets", "Folders behind them", "Each key moves the picture there, shift copies it", Behind(Door::Targets)),
        row("cull.arm_on_start", "Ready at the start", "Else c has to be pressed first", SWITCH),
    ] },
    Group { name: "What goes with a picture", rows: &[
        row("cull.companions", "Files that belong to it", "The raw photo, stars and notes under the same name", SWITCH),
        row("cull.companion_exts", "By these endings", "A comma between them", Names("none")),
    ] },
    Group { name: "Taking back", rows: &[
        row("undo.depth", "Steps that u can take back", "Until blik ends", Number(slider(1.0, 1000.0, 1.0, ""))),
        row("edit.undo", "Before a picture is changed", "Where the old one is kept for u",
            One(&[("trash", "old one to the trash"), ("memory", "old one in memory"), ("off", "keep nothing")])),
        row("edit.undo_memory_mb", "Memory for old ones", "While they are kept in memory",
            Number(slider(64.0, 8192.0, 64.0, " MB").typed(1.0, 65536.0))),
    ] },
] },
Page { id: "editing", name: "Edit and export", groups: &[
    Group { name: "Turning a file", rows: &[
        row("edit.rotate_keeps_mtime", "Keep the file's time", "So it stays where it is in the order", SWITCH),
        row("edit.jpeg_lossy_fallback", "Turn a JPEG with a small loss", "Where it cannot be done without; asks first",
            SWITCH),
        row("edit.jpeg_fallback_quality", "Its quality then", "95 looks like the first one",
            Number(slider(1.0, 100.0, 1.0, ""))),
    ] },
    Group { name: "Cutting out", rows: &[
        row("edit.crop_aspect_ratios", "Shapes that shift holds", "Such as 3:2, each turned too", Names("none")),
        row("edit.crop_thirds", "Lines at the thirds", "Two each way inside the frame", SWITCH),
    ] },
    Group { name: "Copies made smaller or converted", rows: &[
        row("batch.export_dir", "Into the folder", "Alt+s and alt+x write there", Text("export, beside the picture")),
        row("batch.shrink_size", "Longer side of a small copy", "Never larger than the picture",
            Number(slider(256.0, 8192.0, 64.0, " px").typed(16.0, 65535.0))),
        row("batch.jpeg_quality", "Quality of JPEG", "", Number(slider(1.0, 100.0, 1.0, ""))),
        row("batch.webp_quality", "Quality of WebP", "", Number(slider(1.0, 100.0, 1.0, ""))),
        row("batch.avif_quality", "Quality of AVIF", "", Number(slider(1.0, 100.0, 1.0, ""))),
        row("batch.avif_speed", "Effort for AVIF", "1 is slow and small, 10 is fast", Number(slider(1.0, 10.0, 1.0, ""))),
        row("batch.metadata", "Keep what the photo says of itself", "Camera, place, colours, stars", Switch("all", "none")),
        row("batch.jobs", "Pictures at the same time", "Each takes memory",
            Number(slider(0.0, 32.0, 1.0, "").zero("by the processor").typed(0.0, 64.0))),
    ] },
    Group { name: "Commands in the terminal", rows: &[
        row("organize.rename_pattern", "blik rename names a photo", "%Y %m %d %H %M %S {name} {model} {n}", Text("")),
        row("organize.folder_pattern", "blik datefolders sorts into", "The same signs", Text("")),
        row("plugins.genre", "{genre} in those names", "Portrait, landscape and so on, guessed from the photo", SWITCH),
        row("sheet.theme", "blik sheet looks like", "A page with many small pictures",
            Beside(&[("dark", "Dark"), ("light", "Light"), ("print", "Paper")])),
        row("sheet.background", "Its ground", "As #rrggbb or R,G,B", Text("the theme's")),
        row("sheet.ink", "Its letters", "As #rrggbb or R,G,B", Text("the theme's")),
    ] },
] },
Page { id: "keys", name: "Keys and mouse", groups: &[
    Group { name: "Keys", rows: &[
        row("keys", "All keys", "What each one does, and one of your own for it", Behind(Door::Keys)),
    ] },
    Group { name: "Mouse", rows: &[
        row("mouse.click_navigates", "A click goes to the next picture", "The right button to the one before, not to the menu",
            SWITCH),
    ] },
    Group { name: "Looking closely", rows: &[
        row("plugins.lut", "Look through a colour table", "Shift+l; .cube files, nothing is saved", SWITCH),
        row("plugins.peaking", "Mark what is sharp", "Shift+f; green for sharp, red for too bright", SWITCH),
    ] },
] },
Page { id: "others", name: "Other programs", groups: &[
    Group { name: "Open with", rows: &[
        row("open_with", "Your programs", "e starts the first, o lists them", Behind(Door::OpenWith)),
    ] },
    Group { name: "Links from other programs", rows: &[
        row("links.folders", "Folders a link may point into", "A page can then show you a file there",
            Names("no link is followed")),
        row("links.program", "Show the file with", "{path} is the file; a blank between the words",
            Command("your file manager")),
    ] },
    Group { name: "Copying", rows: &[
        row("clipboard.image_command", "Program that takes a picture", "{mime} is its kind; a blank between the words",
            Command("wl-copy")),
        row("clipboard.text_command", "Program that takes a path", "A blank between the words", Command("wl-copy")),
    ] },
    Group { name: "Steering blik", rows: &[
        row("ipc.server", "Other programs may steer it", "Through a socket only you can open",
            Switch("auto", "off")).next_start(),
        row("plugins.ipc", "Allow such a socket at all", "On the command line too", SWITCH).next_start(),
    ] },
    Group { name: "Pictures from the web", rows: &[
        row("plugins.http", "Open http and https", "They stay in memory", SWITCH),
        row("http.max_mb", "Largest one", "", Number(slider(1.0, 4096.0, 1.0, " MB"))),
    ] },
    Group { name: "Small programs inside blik", rows: &[
        row("plugins.wasm", "Run plugins", "Those of the page Information, in a cage of their own", SWITCH),
    ] },
] },
Page { id: "speed", name: "Speed and memory", groups: &[
    Group { name: "Drawing", rows: &[
        row("perf.gpu", "Draw with the graphics card", "Else with the processor, and videos do not play",
            SWITCH).next_start(),
        row("perf.renderer", "In this way", "Videos need OpenGL", One(RENDERERS)).next_start(),
        row("advanced.jpeg_scaled_first_paint", "Large JPEGs small first", "Seen sooner; the full one comes when you zoom",
            SWITCH),
    ] },
    Group { name: "Memory", rows: &[
        row("perf.cache_mb", "For pictures read ahead", "More makes next and previous faster",
            Number(slider(32.0, 4096.0, 32.0, " MB"))),
        row("perf.decode_max_mb", "Largest single picture", "Width x height x 4 bytes",
            Number(slider(256.0, 65536.0, 256.0, " MB"))),
    ] },
    Group { name: "Small pictures of the grid", rows: &[
        row("perf.thumb_workers", "Made at the same time", "Faster, and more memory",
            Number(slider(1.0, 64.0, 1.0, ""))).next_start(),
        row("perf.thumb_cache", "Keep them on the disk", "Shared with file managers; pays on a slow folder", SWITCH),
    ] },
    Group { name: "When something is wrong", rows: &[
        row("log.events", "Write down what happens", "Numbers only, no names and no folders", SWITCH).next_start(),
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
        assert!(found("memory drawing").contains(&"perf.renderer"));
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
