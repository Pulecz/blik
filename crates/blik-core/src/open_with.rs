//! Open with (T-021, D-046, D-089): hand the shown image to another program - an editor, a
//! screenshot annotator, the desktop's default app. Three sources, in the chooser's order:
//! 1. `[open_with]` in the config: named argv lists with `{path}` (no shell, D-014), optionally
//!    `copy = true` (the program gets `<stem> (edit).<ext>` beside the original instead of the
//!    original itself) or `copy = "png"` (`<stem> (edit).png`, for PNG-only editors such as
//!    satty; T-356, D-354; at the editor's exit the edit goes back to the original's format and the
//!    PNG is deleted, T-362, D-356).
//! 2. The desktop's applications that declare an `image/*` MimeType (freedesktop `.desktop`
//!    files under `$XDG_DATA_HOME` and `$XDG_DATA_DIRS`, flatpak exports included).
//! 3. The default app, for a picture or a video only (D-528): on Linux the program the system has for the kind of file that
//!    its name says ([`settle`], D-531), on macOS what `open` starts.
//!
//! On Windows 2 and 3 are the program that belongs to the kind of file, and Windows' own question which one it shall
//! be (D-514).
//!
//! The program runs detached (stdio to /dev/null, reaped by a thread); the front-end watches the
//! file's mtime and reloads it when the program saves.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// The placeholder an argv element carries for the image path.
pub const PATH: &str = "{path}";

/// One program the image can be opened with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// The command, `{path}` where the image goes (appended when no element has it).
    pub argv: Vec<String>,
    /// The file itself, or a copy beside it.
    pub copy: EditCopy,
}

/// What an entry hands its program (T-021, T-356, D-354).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditCopy {
    /// The file itself (`copy = false`, the default).
    Off,
    /// `<stem> (edit).<ext>`, the bytes copied (`copy = true`).
    Same,
    /// `<stem> (edit).png`, decoded upright and written as PNG (`copy = "png"`): a PNG-only editor
    /// (satty) refuses to save any other name.
    Png,
}

impl Entry {
    /// The argv for `path`: every `{path}` replaced, or the path appended when none is there. The path is absolute,
    /// so a name that begins with `-` is no option of the program (T-563).
    pub fn argv_for(&self, path: &Path) -> Vec<OsString> {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let filled = |a: &String| {
            let mut parts = a.split(PATH);
            let mut out = OsString::from(parts.next().unwrap_or_default());
            for part in parts {
                out.push(&path);
                out.push(part);
            }
            out
        };
        let mut argv: Vec<OsString> = self.argv.iter().map(filled).collect();
        if !self.argv.iter().any(|a| a.contains(PATH)) {
            argv.push(path.into_os_string());
        }
        argv
    }

    /// Whether the entry is the default app, which [`settle`] looks up; one of the user's own with `xdg-open` too.
    pub fn is_default_app(&self) -> bool {
        !cfg!(any(windows, target_os = "macos")) && self.argv.first().is_some_and(|a| a == OPENER)
    }
}

/// How a program comes to the text it reads as commands.
#[derive(Clone, Copy, PartialEq)]
enum Reads {
    /// Behind an option, with more options in between; a word right behind its name is a script instead.
    Shell,
    /// As a shell, but the word behind its name is something else.
    Within,
    /// Right behind an option; a word right behind its name is a script.
    Code,
    /// Its first word that is no option.
    First,
}

/// Programs that read a text as commands, and the letters of the options in front of that text.
const READERS: [(&[&str], &str, Reads); 7] = [
    (
        &[
            "sh", "bash", "dash", "ash", "zsh", "ksh", "mksh", "fish", "csh", "tcsh", "nu",
        ],
        "c",
        Reads::Shell,
    ),
    (&["su", "runuser", "script", "sg"], "c", Reads::Within),
    (&["python", "pypy"], "c", Reads::Code),
    (&["perl", "ruby"], "eE", Reads::Code),
    (
        &["node", "nodejs", "bun", "lua", "luajit"],
        "ep",
        Reads::Code,
    ),
    (&["php"], "rBRE", Reads::Code),
    (&["awk", "gawk", "mawk", "nawk", "sed"], "e", Reads::First),
];

/// Options that many programs have in front of a command or a text of commands.
const TEXTS: [&str; 10] = [
    "-c",
    "/c",
    "/k",
    "-e",
    "-command",
    "-eval",
    "--eval",
    "--command",
    "--execute",
    "--run",
];

/// Whether a shell or another interpreter would read the place of the picture in `argv` as its own text, where a file's
/// name can say more than a name (D-530, D-532). `None` when each file is handed over as a word nobody reads again. The words
/// are read as the programs blik knows read them; what stands in doubt is a fault.
pub fn text_fault(argv: &[String]) -> Option<&'static str> {
    const JOINED: &str = "cmd, PowerShell, ssh, watch and swaymsg read {path} as a part of the command, and a file's name can \
                          hold one: start the program itself, or a script with powershell -File";
    const TEXT: &str = "{path} stands in a text that a shell reads, and a file's name can hold a command: \
                        give it as a word of its own, e.g. [\"sh\", \"-c\", \"tool \\\"$1\\\"\", \"sh\", \"{path}\"]";
    let mut words: std::collections::VecDeque<String> = argv.iter().cloned().collect();
    // as it is started: the picture comes last when no word names it
    if !argv.iter().any(|a| a.contains(PATH)) {
        words.push_back(PATH.to_string());
    }
    // the reader at hand: its letters, whether options may stand before its text, whether this word can be its script, and
    // whether its text comes
    let (mut letters, mut between, mut script, mut waits) = ("", false, false, false);
    // whether a longer word with the picture in it is such a text by now, and whether all words become one
    let (mut longer, mut joined) = (false, false);
    let (mut env, mut env_text, mut cmd, mut power) = (false, false, false, false);
    // whether this word belongs to the option before it
    let mut value = false;
    while let Some(word) = words.pop_front() {
        let has = word.contains(PATH);
        let flag = word.to_ascii_lowercase();
        let option = word.len() > 1 && word.starts_with(['-', '+']);
        let of_option = std::mem::take(&mut value);
        joined |=
            cmd && flag.starts_with('/') && ["/c", "/k", "/r"].iter().any(|o| flag.contains(o));
        if has && (joined || power) {
            return Some(JOINED);
        }
        if power {
            match &*flag {
                _ if of_option => continue,
                "-noprofile" | "-nologo" | "-noninteractive" | "-noexit" | "-sta" | "-mta" => {
                    continue
                }
                "-executionpolicy" | "-windowstyle" => {
                    value = true;
                    continue;
                }
                // what follows a script is not read again
                "-file" => power = false,
                _ => (power, joined) = (false, true),
            }
        }
        let texts = TEXTS.contains(&flag.split('=').next().unwrap_or_default());
        let takes = !letters.is_empty()
            && (texts
                || option
                    && !word.starts_with("--")
                    && word.chars().skip(1).any(|c| letters.contains(c)));
        if has && (waits || env_text || texts || takes || longer && word != PATH) {
            return Some(TEXT);
        }
        if env_text || env && !of_option {
            // `env -S "sh -c"` takes a text apart and goes on with its words
            let long = flag.split('=').next().unwrap_or_default();
            let apart = match word.split_once('S') {
                _ if env_text => Some(&*word),
                Some((front, text)) if option && !front.starts_with("--") => Some(text),
                _ if long.len() > 3 && "--split-string".starts_with(long) => {
                    Some(word.split_once('=').map_or("", |(_, text)| text))
                }
                _ => None,
            };
            if let Some(text) = apart {
                if has {
                    return Some(TEXT);
                }
                env_text = text.is_empty();
                for w in text.split_whitespace().rev() {
                    words.push_front(w.replace(['\'', '"'], ""));
                }
                continue;
            }
            if option {
                value = !word.contains('=') && word.ends_with(['u', 'C', 'a', 't', 'r', '0']);
                continue;
            }
            if word.contains('=') {
                continue;
            }
            env = false;
        }
        if of_option && env {
            continue;
        }
        // `--command=sh` names one too
        let named = if option {
            word.rsplit('=').next()
        } else {
            None
        };
        let name = named.unwrap_or(&word).rsplit(['/', '\\']).next();
        let name = name.unwrap_or_default().to_ascii_lowercase();
        let name = name.strip_suffix(".exe").unwrap_or(&name);
        let name = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
        if let Some((_, of, how)) = READERS.iter().find(|(names, ..)| names.contains(&name)) {
            letters = of;
            between = *how != Reads::Code;
            script = matches!(how, Reads::Shell | Reads::Code) && !option;
            waits = *how == Reads::First;
            longer |= between;
            continue;
        }
        joined |= ["ssh", "mosh", "watch", "swaymsg", "i3-msg", "hyprctl"].contains(&name);
        env = name == "env";
        cmd |= name == "cmd";
        power = name == "powershell" || name.starts_with("pwsh");
        longer |= name == "tmux";
        if std::mem::take(&mut script) && !option {
            (letters, waits) = ("", false);
        } else if !(of_option || between && option) {
            waits = false;
        }
        waits |= takes;
        longer |= takes || texts;
        value = between && option && !word.starts_with("--") && word.contains(['o', 'O']);
    }
    None
}

/// `[open_with]`: each key is an entry name, in file order; the value is the argv list, or a
/// table `{ command = [...], copy = true | "png" }`. Problems become warnings and the entry is
/// skipped.
pub fn parse_config(value: &toml::Value, label: &str, warnings: &mut Vec<String>) -> Vec<Entry> {
    let Some(table) = value.as_table() else {
        warnings.push(format!(
            "config: {label} [open_with] must be a table of name = [argv]"
        ));
        return Vec::new();
    };
    let mut entries = Vec::new();
    for (name, v) in table {
        let (command, copy) = match v {
            toml::Value::Array(_) => (Some(v), EditCopy::Off),
            toml::Value::Table(t) => {
                for key in t
                    .keys()
                    .filter(|k| !matches!(k.as_str(), "command" | "copy"))
                {
                    warnings.push(format!(
                        "config: {label} [open_with] {name}: unknown key '{key}' (command, copy)"
                    ));
                }
                // a copy asked in a form blik does not know skips the entry: falling back to the
                // file itself would let an annotator write over the original
                let copy = match t.get("copy") {
                    None | Some(toml::Value::Boolean(false)) => EditCopy::Off,
                    Some(toml::Value::Boolean(true)) => EditCopy::Same,
                    Some(toml::Value::String(s)) if s == "png" => EditCopy::Png,
                    Some(_) => {
                        warnings.push(format!(
                            "config: {label} [open_with] {name}: copy must be true, false or \"png\" - skipped"
                        ));
                        continue;
                    }
                };
                (t.get("command"), copy)
            }
            _ => (None, EditCopy::Off),
        };
        let argv: Option<Vec<String>> = command
            .and_then(|c| c.as_array())
            .and_then(|a| a.iter().map(|s| s.as_str().map(str::to_string)).collect());
        match argv {
            Some(argv) if !argv.is_empty() && !argv[0].is_empty() => {
                if let Some(why) = text_fault(&argv) {
                    warnings.push(format!(
                        "config: {label} [open_with] {name}: {why} - skipped"
                    ));
                    continue;
                }
                if !argv.iter().any(|a| a.contains(PATH)) {
                    warnings.push(format!(
                        "config: {label} [open_with] {name}: no {PATH} in the command - the path is appended"
                    ));
                }
                entries.push(Entry {
                    name: name.clone(),
                    argv,
                    copy,
                });
            }
            _ => warnings.push(format!(
                "config: {label} [open_with] {name}: wants a list of strings, e.g. [\"gimp\", \"{PATH}\"] \
                 (or {{ command = [...], copy = true }}) - skipped"
            )),
        }
    }
    entries
}

/// The chooser's key for entry `i` (0-based): 1-9, then a-z; `None` past 35 entries.
pub fn pick_key(i: usize) -> Option<char> {
    match i {
        0..=8 => char::from_digit(i as u32 + 1, 10),
        9..=34 => Some((b'a' + (i - 9) as u8) as char),
        _ => None,
    }
}

/// `copy = "png"` (T-356, D-354): `from` decoded upright by blik's own decoders (EXIF orientation
/// applied) and written beside it as `<stem> (edit).png` (then `<stem> (edit) (1).png`, ...;
/// never over a file, D-019), its EXIF and ICC carried with the orientation tag reset. An animation
/// gives its first frame; a vector picture is refused. Slow on a big photo (a 20 MP JPEG makes
/// about 40 MB of PNG in a second or two), so the front-end runs it off the window thread.
pub fn png_copy_for_edit(from: &Path) -> Result<PathBuf, String> {
    let bytes = crate::os::read_file(from).map_err(|e| format!("{}: {e}", from.display()))?;
    let ext = from
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if crate::decode::is_vector(ext.as_deref(), &bytes) {
        return Err("a vector picture gets no PNG copy".to_string());
    }
    let img =
        crate::decode::decode_first(ext.as_deref(), &bytes).map_err(|e| format!("decode: {e}"))?;
    let meta = crate::encode::Meta::read(&bytes);
    let settings = crate::encode::Settings {
        quality: 90,
        avif_speed: 6,
        webp_lossless: false,
    };
    let png = crate::encode::encode(&img, crate::encode::Format::Png, settings, Some(&meta))?;
    let dir = from
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = from
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("no file name: {}", from.display()))?;
    crate::fileops::write_new_retrying(
        dir,
        OsStr::new(&format!("{stem} (edit).png")),
        &png.bytes,
        &[from],
    )
}

/// The qualities a PNG edit is written back at (D-356): JPEG at `[edit] jpeg_fallback_quality`,
/// WebP and AVIF at `[batch]`'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackQuality {
    pub jpeg: u8,
    pub webp: u8,
    pub avif: u8,
    pub avif_speed: u8,
}

/// What became of a PNG edit at its editor's exit (T-362, D-356).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Back {
    /// The original is a PNG: the edit already is in its format and stays.
    Kept,
    /// The edit was written in the original's format as this file, and the PNG deleted.
    Written(PathBuf),
}

/// `copy = "png"`'s way back (T-362, D-356): the saved PNG edit `png` of `original` is written beside
/// it in the original's format as `<png's stem>.<original's extension>` (`photo (edit).jpg`, never
/// over a file, D-019), with the original's EXIF and ICC as a convert carries them (the orientation
/// tag reset: the pixels are upright), then the PNG is deleted - only after the new file is written
/// and synced. A PNG original needs nothing; a format blik cannot write keeps the PNG and says so.
/// Slow on a big photo, so the front-end runs it off the window thread.
pub fn back_from_png(png: &Path, original: &Path, q: BackQuality) -> Result<Back, String> {
    use crate::encode::Format;
    let png_name = png
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let ext = original.extension().and_then(|e| e.to_str()).unwrap_or("");
    let (format, quality) = match ext.to_ascii_lowercase().as_str() {
        "png" => return Ok(Back::Kept),
        "jpg" | "jpeg" | "jpe" | "jfif" => (Format::Jpeg, q.jpeg),
        "webp" => (Format::Webp, q.webp),
        "avif" => (Format::Avif, q.avif),
        "" => {
            return Err(format!(
                "cannot tell the original's format (no extension); the edit stays as {png_name}"
            ))
        }
        _ => {
            return Err(format!(
                "cannot write {}; the edit stays as {png_name}",
                ext.to_ascii_uppercase()
            ))
        }
    };
    let bytes = crate::os::read_file(png).map_err(|e| format!("{png_name}: {e}"))?;
    let frames =
        crate::decode::decode_bytes(Some("png"), &bytes).map_err(|e| format!("decode: {e}"))?;
    let img = frames
        .frames
        .into_iter()
        .next()
        .map(|f| f.image)
        .ok_or_else(|| "decode: no frame".to_string())?;
    // the original's EXIF and ICC (the copy carried them); the PNG's own when the original is gone
    let meta = match crate::os::read_file(original) {
        Ok(orig) => crate::encode::Meta::read(&orig),
        Err(_) => crate::encode::Meta::read(&bytes),
    };
    let settings = crate::encode::Settings {
        quality,
        avif_speed: q.avif_speed,
        webp_lossless: false,
    };
    let out = crate::encode::encode(&img, format, settings, Some(&meta))?;
    let dir = png
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = png
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("no file name: {}", png.display()))?;
    let written = crate::fileops::write_new_retrying(
        dir,
        OsStr::new(&format!("{stem}.{ext}")),
        &out.bytes,
        &[png],
    )?;
    std::fs::remove_file(png).map_err(|e| {
        let name = written.file_name().unwrap_or_default().to_string_lossy();
        format!("{name} written, but {png_name} not deleted: {e}")
    })?;
    Ok(Back::Written(written))
}

/// The entry index a chooser key picks (the inverse of [`pick_key`]).
pub fn pick_index(c: char) -> Option<usize> {
    match c {
        '1'..='9' => Some(c as usize - '1' as usize),
        'a'..='z' => Some(c as usize - 'a' as usize + 9),
        _ => None,
    }
}

/// Not programs: what Windows itself does with a file. No file there can have such a name.
#[cfg(windows)]
const ASKS_WINDOWS: [(&str, fn(&Path) -> Result<(), String>); 2] = [
    ("<open>", crate::os::open_by_kind),
    ("<ask>", crate::os::ask_for_program),
];

/// The program that opens a file with its default app. On Linux it only stands for that app in an entry's words and is never
/// started for a picture: `xdg-open` may go by what is in the file ([`settle`]).
const OPENER: &str = if cfg!(target_os = "macos") {
    "open"
} else {
    "xdg-open"
};

/// What the desktop has for the file, last in the chooser: its default app, on Windows also its list of programs.
pub fn default_apps() -> Vec<Entry> {
    let entry = |name: &str, program: &str| Entry {
        name: name.to_string(),
        argv: vec![program.to_string(), PATH.to_string()],
        copy: EditCopy::Off,
    };
    match cfg!(windows) {
        true => vec![
            entry("default app", "<open>"),
            entry("another app, Windows asks", "<ask>"),
        ],
        false => vec![entry("default app", OPENER)],
    }
}

/// The desktop's data folders, most important first: `$XDG_DATA_HOME` (else
/// ~/.local/share), each of `$XDG_DATA_DIRS` (else /usr/local/share:/usr/share), then the
/// flatpak exports when the session did not list them.
fn data_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".local/share")));
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_string());
    let mut dirs: Vec<PathBuf> = data_home.into_iter().collect();
    dirs.extend(
        data_dirs
            .split(':')
            .filter(|d| !d.is_empty())
            .map(PathBuf::from),
    );
    for flatpak in [
        home.map(|h| h.join(".local/share/flatpak/exports/share")),
        Some(PathBuf::from("/var/lib/flatpak/exports/share")),
    ]
    .into_iter()
    .flatten()
    {
        if !dirs.contains(&flatpak) {
            dirs.push(flatpak);
        }
    }
    dirs
}

/// The `applications` folders to scan, most important first.
pub fn application_dirs() -> Vec<PathBuf> {
    let dirs = data_dirs().into_iter();
    dirs.map(|d| d.join("applications")).collect()
}

/// Every application in `dirs` that opens `image/*` files and can run here, by name. A desktop
/// file id found in an earlier folder hides the same id later (the user's own override wins).
pub fn desktop_apps_in(dirs: &[PathBuf]) -> Vec<Entry> {
    let mut seen = std::collections::HashSet::new();
    let mut apps = Vec::new();
    for dir in dirs {
        let Ok(read) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = read.filter_map(|e| e.ok().map(|e| e.path())).collect();
        files.sort();
        for f in files {
            if f.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(id) = f.file_name().map(|n| n.to_os_string()) else {
                continue;
            };
            if !seen.insert(id) {
                continue;
            }
            let Ok(text) = crate::os::read_text(&f) else {
                continue;
            };
            if let Some(e) = parse_desktop(&text).filter(|e| runnable(&e.argv[0])) {
                apps.push(e);
            }
        }
    }
    apps.sort_by_key(|e| e.name.to_lowercase());
    apps
}

/// [`desktop_apps_in`] over [`application_dirs`].
pub fn desktop_apps() -> Vec<Entry> {
    desktop_apps_in(&application_dirs())
}

/// The chooser's list: the config entries, the desktop's image apps, the default app.
pub fn menu(config: &[Entry]) -> Vec<Entry> {
    let mut all = config.to_vec();
    if cfg!(not(windows)) {
        all.extend(not_yours(desktop_apps(), config));
    }
    all.extend(default_apps());
    all
}

/// `apps` without those that one of the user's own entries starts with the same words: the settings window takes them over from
/// the desktop, and what they get, the file or a copy, is settled there (T-632).
fn not_yours(apps: Vec<Entry>, config: &[Entry]) -> Vec<Entry> {
    let words = |e: &Entry| e.argv_for(Path::new("/"));
    let yours: Vec<_> = config.iter().map(words).collect();
    let mut apps = apps;
    apps.retain(|a| !yours.contains(&words(a)));
    apps
}

/// The keys of a `.desktop` file's `[Desktop Entry]`.
struct Fields(std::collections::HashMap<String, String>);

impl Fields {
    fn is(&self, key: &str) -> bool {
        self.0.get(key).is_some_and(|v| v == "true")
    }
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }
    /// The program and its words: Type=Application, not Hidden, a TryExec that exists, an Exec that parses.
    fn entry(&self) -> Option<Entry> {
        if self.get("Type") != Some("Application") || self.is("Hidden") {
            return None;
        }
        if self.get("TryExec").is_some_and(|t| !runnable(&unescape(t))) {
            return None;
        }
        Some(Entry {
            name: unescape(self.get("Name")?),
            argv: exec_argv(&unescape(self.get("Exec")?))?,
            copy: EditCopy::Off,
        })
    }
}

/// An image application from a `.desktop` file: an `image/*` MimeType, not NoDisplay, and all that [`Fields::entry`] asks.
/// blik itself is left out.
pub(crate) fn parse_desktop(text: &str) -> Option<Entry> {
    let fields = desktop_fields(text);
    let images = |types: &str| types.split(';').any(|m| m.starts_with("image/"));
    if fields.is("NoDisplay") || !fields.get("MimeType").is_some_and(images) {
        return None;
    }
    let entry = fields.entry()?;
    (Path::new(&entry.argv[0]).file_name()? != "blik").then_some(entry)
}

fn desktop_fields(text: &str) -> Fields {
    let mut in_entry = false;
    let mut get = std::collections::HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            // Localized keys (Name[cs]) are not used: the plain key is the fallback every file has.
            get.entry(k.trim().to_string())
                .or_insert_with(|| v.trim().to_string());
        }
    }
    Fields(get)
}

/// The desktop-entry string escapes: `\s` `\n` `\t` `\r` `\\`.
fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// An Exec value as argv: double-quoted arguments (with `\"` `` \` `` `\$` `\\` inside), the file
/// field codes %f %F %u %U -> `{path}`, %i %c %k and the deprecated codes dropped, `%%` -> `%`. `None` where a file code
/// stands inside a longer argument: that is a text for a shell more often than not (`sh -c "tool %f"`), which would run
/// what stands in the file's name (T-583).
fn exec_argv(exec: &str) -> Option<Vec<String>> {
    let mut args: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_arg = false;
    let mut quoted = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                in_arg = true;
            }
            '\\' if quoted => cur.push(chars.next()?),
            c if c.is_whitespace() && !quoted => {
                if in_arg {
                    args.push(std::mem::take(&mut cur));
                    in_arg = false;
                }
            }
            c => {
                cur.push(c);
                in_arg = true;
            }
        }
    }
    if quoted {
        return None;
    }
    if in_arg {
        args.push(cur);
    }
    let mut out = Vec::new();
    for a in args {
        if matches!(
            a.as_str(),
            "%i" | "%c" | "%k" | "%d" | "%D" | "%n" | "%N" | "%v" | "%m"
        ) {
            continue;
        }
        if matches!(a.as_str(), "%f" | "%F" | "%u" | "%U") {
            out.push(PATH.to_string());
            continue;
        }
        let mut s = String::with_capacity(a.len());
        let mut cs = a.chars();
        while let Some(c) = cs.next() {
            if c != '%' {
                s.push(c);
                continue;
            }
            match cs.next() {
                Some('f' | 'F' | 'u' | 'U') => return None,
                Some('%') => s.push('%'),
                _ => {}
            }
        }
        out.push(s);
    }
    (!out.is_empty() && !out[0].is_empty() && text_fault(&out).is_none()).then_some(out)
}

/// `program` names an executable: an absolute / relative path that exists, or a name on `$PATH`.
fn runnable(program: &str) -> bool {
    if program.contains('/') {
        return Path::new(program).is_file();
    }
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|d| d.join(program).is_file()))
}

/// What `entry` starts for `path`: its own program, or for the default app on Linux the one that the system has for this kind
/// of file (D-531). The kind is that of the name's ending. `xdg-open` leaves it to the desktop, and where it knows none (sway,
/// i3) it looks into the file, where a picture's name can stand over a program. It asks another program and may take a
/// moment, so not on the window's thread.
pub fn settle(entry: &Entry, path: &Path) -> Result<Entry, String> {
    if entry.is_default_app() {
        for_default_app(path)?;
        let found = default_app_in(&data_dirs(), path, |kind| {
            let mut ask = crate::os::tool("xdg-mime");
            ask.args(["query", "default", kind]);
            let limit = std::time::Duration::from_secs(5);
            match crate::videotools::answer(&mut ask, limit) {
                Ok(said) => Ok(String::from_utf8_lossy(&said.stdout).into_owned()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(format!(
                    "xdg-mime is missing: {}",
                    crate::os::install("xdg-utils")
                )),
                Err(e) => Err(format!("xdg-mime: {e}")),
            }
        })?;
        return Ok(Entry {
            copy: entry.copy,
            ..found
        });
    }
    Ok(entry.clone())
}

/// The program for `path`'s kind of file, whose `.desktop` name `ask` tells. Unlike in the list, one that shows itself in no
/// menu counts, and so does blik.
fn default_app_in(
    data: &[PathBuf],
    path: &Path,
    ask: impl Fn(&str) -> Result<String, String>,
) -> Result<Entry, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let ext = ext.to_ascii_lowercase();
    let kind = kind_in(data, &ext).ok_or(format!("the system knows no kind of file for .{ext}"))?;
    let said = ask(&kind)?;
    let id = said.lines().map(str::trim).find(|l| !l.is_empty());
    let id = id.ok_or(format!("no program is set for {kind}"))?;
    if !id.ends_with(".desktop") || id.contains('/') {
        return Err(format!("xdg-mime does not name a program for {kind}"));
    }
    // vendor-app.desktop may lie in a folder of the vendor's
    let names = [id.to_string(), id.replacen('-', "/", 1)];
    let text = data.iter().find_map(|d| {
        let there = |n: &String| crate::os::read_text(&d.join("applications").join(n)).ok();
        names.iter().find_map(there)
    });
    let fields = desktop_fields(&text.ok_or(format!("{id}, set for {kind}, is not there"))?);
    let app = fields.entry().filter(|e| runnable(&e.argv[0]));
    let app = app.ok_or(format!("{id}, set for {kind}, cannot be started"))?;
    match fields.is("Terminal") {
        true => Err(format!("{}, set for {kind}, needs a terminal", app.name)),
        false => Ok(app),
    }
}

/// The kind of a picture or a video whose name ends in `.ext`, by the system's own list (`mime/globs2`): the names differ
/// from version to version. A line is `weight:type:*.ext`, and the highest weight counts.
fn kind_in(data: &[PathBuf], ext: &str) -> Option<String> {
    // videos that go by another name
    const VIDEOS: [&str; 3] = [
        "application/vnd.ms-asf",
        "application/vnd.rn-realmedia",
        "application/mxf",
    ];
    let shows = |t: &str| t.starts_with("image/") || t.starts_with("video/") || VIDEOS.contains(&t);
    let mut best: Option<(u32, String)> = None;
    for dir in data {
        let list = crate::os::read_text(&dir.join("mime/globs2")).unwrap_or_default();
        for line in list.lines() {
            let mut parts = line.split(':');
            let (Some(weight), Some(kind), Some(glob)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if glob.strip_prefix("*.") != Some(ext) || !shows(kind) {
                continue;
            }
            let weight = weight.parse().unwrap_or(0);
            if best.as_ref().is_none_or(|(w, _)| weight > *w) {
                best = Some((weight, kind.to_string()));
            }
        }
    }
    best.map(|(_, kind)| kind)
}

/// Opens a text of blik's own, its config, in the program the desktop has for texts.
pub fn edit_text(path: &Path) -> Result<(), String> {
    // the name alone decides what Windows starts: one from `--config` may be anything
    #[cfg(windows)]
    return match path.extension() {
        Some(e) if e.eq_ignore_ascii_case("toml") => crate::os::open_by_kind(path),
        _ => crate::os::tool("notepad.exe")
            .arg(path)
            .spawn()
            .map(drop)
            .map_err(|e| format!("notepad: {e}")),
    };
    #[cfg(not(windows))]
    {
        let opens: &[&str] = if cfg!(target_os = "macos") {
            &["open", "-t"]
        } else {
            &["xdg-open"]
        };
        let mut argv: Vec<OsString> = opens.iter().map(OsString::from).collect();
        argv.push(std::path::absolute(path).map_err(|e| e.to_string())?.into());
        start(&argv).map(drop)
    }
}

/// Whether the desktop may have `path` for its default app: the file's name decides what that is, and for some names it is
/// what runs the file (D-528). macOS goes by the name behind a link.
fn for_default_app(path: &Path) -> Result<(), String> {
    let shows = |p: &Path| {
        crate::scan::is_image(p) || crate::scan::is_video(p) || crate::raw::is_raw_path(p)
    };
    let behind = || match cfg!(target_os = "macos") {
        true => path.canonicalize().is_ok_and(|p| shows(&p)),
        false => true,
    };
    match shows(path) && behind() {
        true => Ok(()),
        false => Err("its name is not that of a picture or a video".into()),
    }
}

/// Starts `argv`, a program and what it gets of the shown file. Only a failure to START is an error; what the program does
/// afterwards is its own business. The receiver hears
/// once, when the program has exited (T-362: a PNG edit goes back to its original's format then);
/// a caller that does not wait for the exit drops it.
pub fn spawn(argv: &[OsString]) -> Result<std::sync::mpsc::Receiver<()>, String> {
    let (program, args) = argv.split_first().ok_or("empty command")?;
    #[cfg(windows)]
    if let Some((_, opens)) = ASKS_WINDOWS.iter().find(|(name, _)| program == name) {
        let path = Path::new(args.first().ok_or("no file")?);
        for_default_app(path)?;
        // Windows does not say when that program ends
        let path = std::path::absolute(path).map_err(|e| e.to_string())?;
        return opens(&path).map(|()| std::sync::mpsc::channel().1);
    }
    if program == OPENER {
        for_default_app(Path::new(args.last().ok_or("no file")?))?;
        if !cfg!(target_os = "macos") {
            return Err("the default app was not looked up".into());
        }
    }
    start(argv)
}

/// Start `argv` detached: no shell, stdio to /dev/null, a thread reaps it.
fn start(argv: &[OsString]) -> Result<std::sync::mpsc::Receiver<()>, String> {
    let (program, args) = argv.split_first().ok_or("empty command")?;
    let mut child = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", program.to_string_lossy()))?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        #[expect(
            let_underscore_drop,
            reason = "reaps the child so it leaves no zombie; the program runs on its own"
        )]
        let _ = child.wait();
        crate::besteffort::send(&tx, ());
    });
    Ok(rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> toml::Value {
        toml::Value::Table(toml::from_str(text).unwrap())
    }

    #[test]
    fn argv_for_replaces_every_placeholder_or_appends() {
        let e = Entry {
            name: "satty".into(),
            argv: vec![
                "satty".into(),
                "--filename".into(),
                PATH.into(),
                "--output-filename".into(),
                PATH.into(),
            ],
            copy: EditCopy::Off,
        };
        assert_eq!(
            e.argv_for(Path::new("/p/a b.png")),
            [
                "satty",
                "--filename",
                "/p/a b.png",
                "--output-filename",
                "/p/a b.png"
            ]
        );
        let e = Entry {
            argv: vec!["gimp".into(), "--new-instance".into()],
            ..e
        };
        assert_eq!(
            e.argv_for(Path::new("/p/x.jpg")),
            ["gimp", "--new-instance", "/p/x.jpg"]
        );
        // an entry of a list or a set names a file of the folder blik was started in (T-563, auditer b0887a8b)
        let argv = e.argv_for(Path::new("--batch=evil.jpg"));
        let here = std::env::current_dir().unwrap();
        assert_eq!(argv[2], here.join("--batch=evil.jpg"));
    }

    #[test]
    fn copy_png_parses_and_an_unknown_copy_skips_the_entry() {
        let mut w = Vec::new();
        let v = table(
            r#"
            satty = { command = ["satty", "--filename", "{path}", "--output-filename", "{path}"], copy = "png" }
            plain = { command = ["x", "{path}"], copy = false }
            typo = { command = ["x", "{path}"], copy = "pgn" }
            num = { command = ["x", "{path}"], copy = 1 }
            "#,
        );
        let e = parse_config(&v, "t", &mut w);
        let got: Vec<(&str, EditCopy)> = e.iter().map(|e| (e.name.as_str(), e.copy)).collect();
        assert_eq!(got, [("satty", EditCopy::Png), ("plain", EditCopy::Off)]);
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(w
            .iter()
            .all(|m| m.contains("copy must be true, false or \"png\" - skipped")));
    }

    #[test]
    fn a_png_copy_is_upright_beside_the_original_and_never_over_a_file() {
        let d = crate::testutil::temp_root().join("openwith-png");
        std::fs::create_dir_all(&d).unwrap();
        // 60 x 40 stored, EXIF orientation 6 (turn right): upright it is 40 x 60
        let img = image::RgbImage::from_pixel(60, 40, image::Rgb([200, 30, 30]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode_image(&img)
            .unwrap();
        let mut turned = jpeg[..2].to_vec();
        turned.extend_from_slice(&crate::raw::orientation_app1(6));
        turned.extend_from_slice(&jpeg[2..]);
        let src = d.join("photo.jpg");
        std::fs::write(&src, &turned).unwrap();
        let a = png_copy_for_edit(&src).unwrap();
        assert_eq!(a, d.join("photo (edit).png"));
        let png = image::open(&a).unwrap();
        assert_eq!((png.width(), png.height()), (40, 60), "the copy is upright");
        assert_eq!(
            crate::exif::read_orientation_bytes(&std::fs::read(&a).unwrap()).unwrap_or(1),
            1,
            "its orientation tag is reset"
        );
        let b = png_copy_for_edit(&src).unwrap();
        assert_eq!(b, d.join("photo (edit) (1).png"), "the first copy is kept");
        assert_eq!(
            std::fs::read(&src).unwrap(),
            turned,
            "the original is untouched"
        );
        let svg = d.join("v.svg");
        std::fs::write(
            &svg,
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"/>"#,
        )
        .unwrap();
        assert!(png_copy_for_edit(&svg).unwrap_err().contains("vector"));
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn config_entries_keep_order_and_warn_on_mistakes() {
        let mut w = Vec::new();
        let v = table(
            r#"
            satty = ["satty", "--filename", "{path}", "--output-filename", "{path}"]
            gimp = { command = ["gimp", "{path}"], copy = true }
            bare = ["krita"]
            broken = "gimp {path}"
            odd = { command = ["x", "{path}"], copy = "yes", shell = true }
            "#,
        );
        let e = parse_config(&v, "t", &mut w);
        let names: Vec<&str> = e.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            ["satty", "gimp", "bare"],
            "odd's copy = \"yes\" skips it"
        );
        assert_eq!(
            e.iter().map(|e| e.copy).collect::<Vec<_>>(),
            [EditCopy::Off, EditCopy::Same, EditCopy::Off]
        );
        assert_eq!(w.len(), 4, "{w:?}");
        assert!(w[0].contains("bare") && w[0].contains("appended"), "{w:?}");
        assert!(w
            .iter()
            .any(|m| m.contains("broken") && m.contains("skipped")));
        assert!(w.iter().any(|m| m.contains("'shell'")));
        assert!(w.iter().any(|m| m.contains("copy must be")));
    }

    #[test]
    fn chooser_keys_run_1_to_9_then_a_to_z() {
        assert_eq!(pick_key(0), Some('1'));
        assert_eq!(pick_key(8), Some('9'));
        assert_eq!(pick_key(9), Some('a'));
        assert_eq!(pick_key(34), Some('z'));
        assert_eq!(pick_key(35), None);
        for i in 0..35 {
            assert_eq!(pick_index(pick_key(i).unwrap()), Some(i));
        }
        assert_eq!(pick_index('0'), None);
    }

    /// auditer ac8c7163 (T-639): a file called `$(command).jpg` is a name, and never a command.
    #[test]
    fn a_shell_never_reads_the_name_of_a_file() {
        let words = |line: &str| line.split('|').map(String::from).collect::<Vec<_>>();
        let read = [
            "sh|-c|tool '{path}'",
            "/usr/bin/bash|-lc|tool {path}",
            "sh|-c|{path}",
            "sh|-c",
            "env|A=1|zsh|-c|{path}",
            "sh|script.sh|--file={path}",
            "python|-c|print('{path}')",
            "perl|-e|print '{path}'",
            "foot|-e|sh|-c|tool {path}",
            "flatpak|run|--command=sh|org.x.App|-c|tool {path}",
            "cmd|/c|start||{path}",
            "cmd|/c|tool|-file|{path}",
            "C:\\Windows\\System32\\CMD.EXE|/K|tool {path}",
            "powershell|-Command|tool|{path}",
            "pwsh.exe|tool|{path}",
            // D-532: options written together, and more of them in front of the text
            "env|bash|-ce|tool '{path}'",
            "sh|-ce|{path}",
            "sh|-c|-e|{path}",
            "sh|-c|--|{path}",
            "sh|-co|errexit|{path}",
            "bash|-o|errexit|-c|{path}",
            "bash|--rcfile|x|-ec|{path}",
            "fish|--command|{path}",
            "su|-c|{path}",
            "su|somebody|-c|{path}",
            "flatpak|run|--command=sh|org.x.App|-c|{path}",
            "python|-c|{path}",
            "python|-Ic|print('{path}')",
            "perl|-ne|print '{path}'",
            "perl|-w|-e|{path}",
            "ruby|-ne|puts '{path}'",
            "node|-p|'{path}'",
            "perl5.40|-e{path}",
            "awk|BEGIN{print \"{path}\"}",
            "sed|-n|w {path}",
            "sed|{path}",
            "gnome-terminal|--command=tool {path}",
            "nix-shell|-p|tool|--run|tool {path}",
            "tmux|new-window|tool {path}",
            // env takes a text apart
            "env|-S|sh -c 'tool {path}'",
            "env|-S|tool {path}",
            "env|-S|sh -c|{path}",
            "env|-S|sh -c",
            "env|-Ssh -c|{path}",
            "env|-vS|sh -c|{path}",
            "env|-i|-u|HOME|-S|A=1 sh -c|{path}",
            "env|--split-string=sh -c|{path}",
            "env|--split|sh -c|{path}",
            "/usr/bin/env|--split-string|tool {path}",
            // cmd and PowerShell, and what else makes one text of all words
            "cmd|/s/c|tool|{path}",
            "cmd|/V:ON/C|tool|{path}",
            "cmd|/r|tool|{path}",
            "cmd|/ctool|{path}",
            "powershell|-Command|Show-Pic|-File|{path}",
            "powershell|Show-Pic|-File|{path}",
            "powershell|-NoProfile|-Command|a|-File|b.ps1|{path}",
            "powershell|{path}",
            "ssh|host|tool|{path}",
            "watch|tool|{path}",
            "swaymsg|exec|tool|{path}",
        ];
        let missed = read.iter().filter(|w| text_fault(&words(w)).is_none());
        assert_eq!(
            missed.collect::<Vec<_>>(),
            [""; 0].iter().collect::<Vec<_>>()
        );
        for yes in [
            "gimp|{path}",
            "gimp",
            "tool|--file={path}",
            "tool|file://{path}#1",
            "satty|-c|{path}",
            "sh|-c|tool \"$1\"|sh|{path}",
            "sh|script.sh|{path}",
            "python|tool.py|--file={path}",
            "powershell|-File|tool.ps1|{path}",
            "swappy|-f|{path}|-o|{path}",
            "env|A=1|GDK_BACKEND=x11|tool|{path}",
            "env|-u|HOME|tool|-S|{path}",
            "env|-S|tool --fast|{path}",
            "sh|script.sh|-cool|{path}",
            "sh|-e|script.sh|{path}",
            "bash|-o|errexit|script.sh|{path}",
            "bash|-ec|tool \"$1\"|x|{path}",
            "perl|tool.pl|-verbose|{path}",
            "perl|-e|print $ARGV[0]|{path}",
            "sed|-n|p|{path}",
            "powershell|-NoProfile|-ExecutionPolicy|Bypass|-File|tool.ps1|{path}",
            "pwsh|-NoLogo|-WindowStyle|Hidden|-file|tool.ps1|-Path|{path}",
            "flatpak|run|--file-forwarding|org.x.App|@@|{path}|@@",
            "foot|-e|tool|{path}",
            "wine|start|/ProgIDOpen|jpegfile|{path}",
        ] {
            assert_eq!(text_fault(&words(yes)), None, "{yes}");
        }
        let v: toml::Value =
            toml::from_str("a = ['sh', '-c', 'tool {path}']\nb = ['tool', '--file={path}']")
                .unwrap();
        let mut said = Vec::new();
        let got = parse_config(&v, "t", &mut said);
        assert_eq!(got.iter().map(|e| &*e.name).collect::<Vec<_>>(), ["b"]);
        assert!(
            said.len() == 1 && said[0].contains("a word of its own"),
            "{said:?}"
        );
    }

    #[test]
    fn exec_field_codes_and_quotes() {
        assert_eq!(exec_argv("gimp-2.10 %U").unwrap(), ["gimp-2.10", PATH]);
        assert_eq!(
            exec_argv(r#"/usr/bin/flatpak run --file-forwarding org.x.App @@ %F @@ %i %c"#)
                .unwrap(),
            [
                "/usr/bin/flatpak",
                "run",
                "--file-forwarding",
                "org.x.App",
                "@@",
                PATH,
                "@@"
            ]
        );
        assert_eq!(
            exec_argv(r#""/opt/my app/run" --title "a \"b\"" --pct=100%% --open "%f""#).unwrap(),
            [
                "/opt/my app/run",
                "--title",
                "a \"b\"",
                "--pct=100%",
                "--open",
                PATH
            ]
        );
        // auditer bac93ae7 (T-583): the name of a file is no part of a shell's text
        for exec in [
            r#"sh -c "tool %f""#,
            r#"sh -c "tool '%U'""#,
            "tool --open=%f",
            "tool file://%u",
            "tool %f%f",
            "sh -c %f",
        ] {
            assert_eq!(exec_argv(exec), None, "{exec}");
        }
        assert_eq!(
            exec_argv(r#"sh -c "tool \"\$1\"" x %f"#).unwrap(),
            ["sh", "-c", "tool \"$1\"", "x", PATH]
        );
        assert_eq!(exec_argv(r#"broken "unterminated"#), None);
        assert_eq!(exec_argv("   "), None);
    }

    /// T-558: blik's own menu entry names a type for every extension blik lists, and blik leaves itself out
    /// of its "Open with...".
    #[test]
    fn own_menu_entry_has_every_kind_of_file() {
        let text = include_str!("../../../pkg/blik.desktop");
        let types: Vec<&str> = text
            .lines()
            .find_map(|l| l.strip_prefix("MimeType="))
            .expect("a MimeType line")
            .split_terminator(';')
            .collect();
        let of = |ext: &str| match ext {
            "jpg" | "jpeg" => "image/jpeg",
            "tif" | "tiff" => "image/tiff",
            "svg" => "image/svg+xml",
            "svgz" => "image/svg+xml-compressed",
            "heic" | "heif" | "hif" => "image/heif",
            "png" => "image/png",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "bmp" => "image/bmp",
            "avif" => "image/avif",
            "jxl" => "image/jxl",
            "cr2" => "image/x-canon-cr2",
            "cr3" => "image/x-canon-cr3",
            "nef" => "image/x-nikon-nef",
            "arw" => "image/x-sony-arw",
            "rw2" => "image/x-panasonic-rw2",
            "orf" => "image/x-olympus-orf",
            "raf" => "image/x-fuji-raf",
            "pef" => "image/x-pentax-pef",
            "dng" => "image/x-adobe-dng",
            "mp4" | "m4v" => "video/mp4",
            "mkv" => "video/matroska",
            "webm" => "video/webm",
            "mov" => "video/quicktime",
            "avi" | "divx" => "video/vnd.avi",
            "wmv" => "video/x-ms-wmv",
            "flv" => "video/x-flv",
            "mpg" | "mpeg" | "vob" => "video/mpeg",
            "ts" | "mts" | "m2ts" => "video/mp2t",
            "3gp" => "video/3gpp",
            "ogv" => "video/ogg",
            "ogm" => "video/x-ogm+ogg",
            "rm" | "rmvb" => "application/vnd.rn-realmedia",
            "asf" => "application/vnd.ms-asf",
            "dv" => "video/dv",
            "mxf" => "application/mxf",
            "cbz" => "application/vnd.comicbook+zip",
            "cbr" => "application/vnd.comicbook-rar",
            "cbt" => "application/x-cbt",
            "cb7" => "application/x-cb7",
            other => panic!("pkg/blik.desktop has no type for .{other}: add it there and here"),
        };
        let lists = [
            crate::scan::IMG_EXTS,
            crate::raw::VIEW_RAW_EXTS,
            crate::scan::VIDEO_EXTS,
            crate::archive::BOOK_EXTS,
        ];
        // an edit list (edl) is mpv's own text file and has no type
        for ext in lists.into_iter().flatten().filter(|e| **e != "edl") {
            assert!(types.contains(&of(ext)), ".{ext}: {}", of(ext));
        }
        assert_eq!(parse_desktop(text), None);
    }

    #[test]
    fn desktop_files_filter_to_runnable_image_apps() {
        let ok = "[Desktop Entry]\nType=Application\nName=Viewer\nName[cs]=Prohlizec\nExec=sh %f\n\
                  MimeType=text/plain;image/png;\n";
        assert_eq!(
            parse_desktop(ok),
            Some(Entry {
                name: "Viewer".into(),
                argv: vec!["sh".into(), PATH.into()],
                copy: EditCopy::Off
            })
        );
        let not_image = ok.replace("image/png;", "");
        assert_eq!(parse_desktop(&not_image), None);
        assert_eq!(parse_desktop(&format!("{ok}NoDisplay=true\n")), None);
        assert_eq!(parse_desktop(&format!("{ok}Hidden=true\n")), None);
        assert_eq!(
            parse_desktop(&format!("{ok}TryExec=/nonexistent/blik-test-tool\n")),
            None
        );
        assert_eq!(
            parse_desktop(&ok.replace("Exec=sh %f", "Exec=blik %F")),
            None
        );
        // A key in another group does not count.
        let action = "[Desktop Entry]\nType=Application\nName=A\nExec=sh %f\n\
                      [Desktop Action new]\nMimeType=image/png;\n";
        assert_eq!(parse_desktop(action), None);
    }

    #[test]
    fn desktop_scan_dedupes_ids_sorts_by_name_and_skips_unrunnable() {
        let root = crate::testutil::temp_root().join("openwith");
        crate::testutil::remove_tree(&root);
        let (a, b) = (root.join("a"), root.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let entry = |name: &str, exec: &str| {
            format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\nMimeType=image/jpeg;\n")
        };
        std::fs::write(a.join("zed.desktop"), entry("Zed Paint", "sh %f")).unwrap();
        std::fs::write(a.join("same.desktop"), entry("Mine", "sh %f")).unwrap();
        std::fs::write(b.join("same.desktop"), entry("System", "sh %f")).unwrap();
        std::fs::write(
            b.join("gone.desktop"),
            entry("Gone", "blik-no-such-program %f"),
        )
        .unwrap();
        std::fs::write(b.join("notes.txt"), "x").unwrap();
        let names: Vec<String> = desktop_apps_in(&[a, b])
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, ["Mine", "Zed Paint"]);
        crate::testutil::remove_tree(&root);
    }

    /// T-632: one taken over from the desktop, as it was or with a copy, stood in the list a second time.
    #[test]
    fn a_program_of_your_own_is_not_offered_again() {
        let one = |name: &str, argv: &[&str], copy| Entry {
            name: name.into(),
            argv: argv.iter().map(|a| a.to_string()).collect(),
            copy,
        };
        let apps = ["alpha", "beta", "gamma"].map(|n| one(n, &[n, PATH], EditCopy::Off));
        let own = [
            one("Alpha", &["alpha"], EditCopy::Same),
            one("beta", &["beta", "--new", PATH], EditCopy::Off),
        ];
        let left = not_yours(apps.to_vec(), &own);
        let names: Vec<_> = left.iter().map(|e| &*e.name).collect();
        assert_eq!(names, ["beta", "gamma"]);
    }

    /// D-528: the default app gets pictures and videos. For another file it can be the program that runs it.
    #[test]
    fn the_default_app_gets_pictures_and_videos_only() {
        for name in ["a.exe", "a.JAR", "a.desktop", "a.command", "a", "a.jpg.sh"] {
            let path = Path::new("/no/such/folder").join(name);
            for entry in default_apps() {
                let start = |e: Entry| spawn(&e.argv_for(&path)).map(drop);
                for e in [
                    settle(&entry, &path).and_then(start).unwrap_err(),
                    start(entry).unwrap_err(),
                ] {
                    assert!(e.contains("not that of a picture"), "{name}: {e}");
                }
            }
        }
        let shown = |name: &str| for_default_app(Path::new(name)).is_ok();
        // macOS asks what lies there
        let there = !cfg!(target_os = "macos");
        assert_eq!(
            ["a.JPG", "a.mkv", "a.nef"].map(shown),
            [there; 3],
            "a picture, a video, a RAW"
        );
    }

    /// auditer bcb312bb (D-531): the ending says what the default app is asked for, and what is in the file says nothing.
    #[test]
    fn the_default_app_goes_by_the_ending() {
        let d = crate::testutil::Scratch::new("openwith", "default");
        let (own, all) = (d.join("own"), d.join("all"));
        for dir in [own.join("applications/vendor"), all.join("applications")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::create_dir_all(all.join("mime")).unwrap();
        let list = "# a comment\n50:image/jpeg:*.jpg\n40:image/old:*.jpg\n60:application/java-archive:*.jpg\n\
                    50:text/x-linguist:*.ts\n50:video/mp2t:*.ts\n50:application/mxf:*.mxf\n50:image/png:*.png\n";
        std::fs::write(all.join("mime/globs2"), list).unwrap();
        let app = |at: &Path, name: &str, more: &str| {
            let text =
                format!("[Desktop Entry]\nType=Application\nName={name}\nExec=sh %f\n{more}\n");
            std::fs::write(at, text).unwrap();
        };
        app(
            &own.join("applications/hidden.desktop"),
            "Hidden one",
            "NoDisplay=true",
        );
        app(&all.join("applications/hidden.desktop"), "Another", "");
        app(
            &own.join("applications/vendor/show.desktop"),
            "Vendor's",
            "",
        );
        app(
            &all.join("applications/term.desktop"),
            "Term",
            "Terminal=true",
        );
        app(
            &all.join("applications/gone.desktop"),
            "Gone",
            "TryExec=/no/such/program",
        );
        app(&all.join("applications/text.desktop"), "Text", "");
        let text = "[Desktop Entry]\nType=Application\nName=Text\nExec=sh -c \"tool %f\"\n";
        std::fs::write(all.join("applications/text.desktop"), text).unwrap();
        // a Java program under a picture's name: nobody looks
        let file = d.join("a.JPG");
        std::fs::write(&file, b"PK\x03\x04META-INF/MANIFEST.MF").unwrap();
        let data = [own, all];
        let asked = std::cell::RefCell::new(Vec::new());
        let get = |path: &Path, said: &str| {
            default_app_in(&data, path, |kind| {
                asked.borrow_mut().push(kind.to_string());
                Ok(said.to_string())
            })
        };
        let found = get(&file, "\nhidden.desktop\n").unwrap();
        assert_eq!(
            (&*found.name, &found.argv[..]),
            ("Hidden one", &["sh".into(), PATH.into()][..])
        );
        assert_eq!(
            get(Path::new("b.ts"), "vendor-show.desktop\n")
                .unwrap()
                .name,
            "Vendor's"
        );
        assert!(get(Path::new("b.mxf"), "hidden.desktop").is_ok());
        assert_eq!(
            *asked.borrow(),
            ["image/jpeg", "video/mp2t", "application/mxf"]
        );
        for (said, why) in [
            ("", "no program is set for image/jpeg"),
            ("java", "does not name a program"),
            ("../../x.desktop", "does not name a program"),
            ("none.desktop", "is not there"),
            ("gone.desktop", "cannot be started"),
            ("text.desktop", "cannot be started"),
            ("term.desktop", "Term, set for image/jpeg, needs a terminal"),
        ] {
            let e = get(&file, said).unwrap_err();
            assert!(e.contains(why), "{said}: {e}");
        }
        let e = get(Path::new("b.edl"), "hidden.desktop").unwrap_err();
        assert!(e.contains("no kind of file for .edl"), "{e}");
    }

    /// D-531: `xdg-open` itself never gets a picture, not from an entry of the user's own either.
    #[test]
    #[cfg(all(unix, not(target_os = "macos")))]
    fn xdg_open_is_never_started_for_a_picture() {
        let own = Entry {
            name: "mine".into(),
            argv: vec![OPENER.into(), PATH.into()],
            copy: EditCopy::Same,
        };
        assert!(own.is_default_app());
        let e = spawn(&own.argv_for(Path::new("/a.jpg"))).unwrap_err();
        assert!(e.contains("not looked up"), "{e}");
        let other = Entry {
            argv: vec!["gimp".into()],
            ..own
        };
        assert_eq!(settle(&other, Path::new("/a.jpg")), Ok(other.clone()));
    }

    #[test]
    fn spawn_reports_a_program_that_cannot_start_and_one_that_exited() {
        assert!(spawn(&["blik-no-such-program-t021".into()])
            .unwrap_err()
            .contains("cannot start"));
        let exit = spawn(&["true".into()]).unwrap();
        assert_eq!(
            exit.recv_timeout(crate::testutil::PATIENCE),
            Ok(()),
            "the exit is heard (T-362)"
        );
    }

    const BACK_Q: BackQuality = BackQuality {
        jpeg: 95,
        webp: 80,
        avif: 70,
        avif_speed: 6,
    };

    /// A JPEG stored 60 x 40 with EXIF orientation 6 (upright 40 x 60) in a fresh folder.
    fn turned_jpeg(tag: &str) -> (PathBuf, PathBuf, Vec<u8>) {
        let d = crate::testutil::temp_root().join(format!("openwith-{tag}"));
        crate::testutil::remove_tree(&d);
        std::fs::create_dir_all(&d).unwrap();
        let img = image::RgbImage::from_pixel(60, 40, image::Rgb([200, 30, 30]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode_image(&img)
            .unwrap();
        let mut turned = jpeg[..2].to_vec();
        turned.extend_from_slice(&crate::raw::orientation_app1(6));
        turned.extend_from_slice(&jpeg[2..]);
        let src = d.join("photo.jpg");
        std::fs::write(&src, &turned).unwrap();
        (d, src, turned)
    }

    #[test]
    fn a_png_edit_goes_back_as_an_upright_jpeg_and_the_png_is_deleted() {
        let (d, src, turned) = turned_jpeg("back");
        let png = png_copy_for_edit(&src).unwrap();
        // a file already under the way back's name is never written over (D-019)
        std::fs::write(d.join("photo (edit).jpg"), b"keep me").unwrap();
        let back = back_from_png(&png, &src, BACK_Q).unwrap();
        let out = d.join("photo (edit) (1).jpg");
        assert_eq!(back, Back::Written(out.clone()));
        let bytes = std::fs::read(&out).unwrap();
        assert_eq!(&bytes[..2], &[0xff, 0xd8], "a JPEG");
        let img = image::load_from_memory(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (40, 60), "upright");
        assert_eq!(
            crate::exif::read_orientation_bytes(&bytes).unwrap_or(1),
            1,
            "its orientation tag is reset"
        );
        assert!(!png.exists(), "the PNG is deleted");
        assert_eq!(
            std::fs::read(d.join("photo (edit).jpg")).unwrap(),
            b"keep me",
            "the file under the name is untouched"
        );
        assert_eq!(
            std::fs::read(&src).unwrap(),
            turned,
            "the original is untouched"
        );
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn a_png_edit_of_a_png_stays_and_an_unwritable_format_keeps_the_png() {
        let (d, src, _) = turned_jpeg("keep");
        let png = png_copy_for_edit(&src).unwrap();
        assert_eq!(
            back_from_png(&png, &d.join("shot.png"), BACK_Q).unwrap(),
            Back::Kept
        );
        assert!(png.exists(), "a PNG original's edit stays");
        let e = back_from_png(&png, &d.join("photo.heic"), BACK_Q).unwrap_err();
        assert!(e.contains("cannot write HEIC"), "{e}");
        assert!(e.contains("photo (edit).png"), "{e}");
        assert!(png.exists(), "the PNG is kept");
        // a PNG that does not decode is never deleted: nothing was written
        std::fs::write(&png, b"not a png").unwrap();
        assert!(back_from_png(&png, &src, BACK_Q).is_err());
        assert!(
            png.exists(),
            "the PNG is kept when the write never happened"
        );
        assert!(!d.join("photo (edit).jpg").exists());
        crate::testutil::remove_tree(&d);
    }
}
