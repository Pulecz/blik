//! Open with (T-021, D-046, D-089): hand the shown image to another program - an editor, a
//! screenshot annotator, the desktop's default app. Three sources, in the chooser's order:
//! 1. `[open_with]` in the config: named argv lists with `{path}` (no shell, D-014), optionally
//!    `copy = true` (the program gets `<stem> (edit).<ext>` beside the original instead of the
//!    original itself) or `copy = "png"` (`<stem> (edit).png`, for PNG-only editors such as
//!    satty; T-356, D-354).
//! 2. The desktop's applications that declare an `image/*` MimeType (freedesktop `.desktop`
//!    files under `$XDG_DATA_HOME` and `$XDG_DATA_DIRS`, flatpak exports included).
//! 3. `xdg-open`, the desktop's default for the file.
//!
//! The program runs detached (stdio to /dev/null, reaped by a thread); the front-end watches the
//! file's mtime and reloads it when the program saves.

use std::ffi::OsStr;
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
    /// The argv for `path`: every `{path}` replaced, or the path appended when none is there.
    pub fn argv_for(&self, path: &Path) -> Vec<String> {
        let p = path.to_string_lossy();
        let mut argv: Vec<String> = self.argv.iter().map(|a| a.replace(PATH, &p)).collect();
        if !self.argv.iter().any(|a| a.contains(PATH)) {
            argv.push(p.into_owned());
        }
        argv
    }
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
    let bytes = std::fs::read(from).map_err(|e| format!("{}: {e}", from.display()))?;
    let ext = from
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if crate::decode::is_vector(ext.as_deref(), &bytes) {
        return Err("a vector picture gets no PNG copy".to_string());
    }
    let frames =
        crate::decode::decode_bytes(ext.as_deref(), &bytes).map_err(|e| format!("decode: {e}"))?;
    let img = frames
        .frames
        .into_iter()
        .next()
        .map(|f| f.image)
        .ok_or_else(|| "decode: no frame".to_string())?;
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
    crate::fileops::write_new_retrying(dir, OsStr::new(&format!("{stem} (edit).png")), &png.bytes)
}

/// The entry index a chooser key picks (the inverse of [`pick_key`]).
pub fn pick_index(c: char) -> Option<usize> {
    match c {
        '1'..='9' => Some(c as usize - '1' as usize),
        'a'..='z' => Some(c as usize - 'a' as usize + 9),
        _ => None,
    }
}

/// The default app, last in the chooser.
pub fn default_app() -> Entry {
    Entry {
        name: "default app (xdg-open)".to_string(),
        argv: vec!["xdg-open".to_string(), PATH.to_string()],
        copy: EditCopy::Off,
    }
}

/// The `applications` folders to scan, most important first: `$XDG_DATA_HOME` (else
/// ~/.local/share), each of `$XDG_DATA_DIRS` (else /usr/local/share:/usr/share), then the
/// flatpak exports when the session did not list them.
pub fn application_dirs() -> Vec<PathBuf> {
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
    dirs.into_iter().map(|d| d.join("applications")).collect()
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
            let Ok(text) = std::fs::read_to_string(&f) else {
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
    all.extend(desktop_apps());
    all.push(default_app());
    all
}

/// An image application from a `.desktop` file's `[Desktop Entry]`: Type=Application, an
/// `image/*` MimeType, not Hidden / NoDisplay, a TryExec that exists, an Exec that parses. blik
/// itself is left out.
pub(crate) fn parse_desktop(text: &str) -> Option<Entry> {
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
    let is = |k: &str| get.get(k).is_some_and(|v| v == "true");
    if get.get("Type").map(String::as_str) != Some("Application") || is("Hidden") || is("NoDisplay")
    {
        return None;
    }
    if !get
        .get("MimeType")?
        .split(';')
        .any(|m| m.starts_with("image/"))
    {
        return None;
    }
    if let Some(try_exec) = get.get("TryExec") {
        if !runnable(&unescape(try_exec)) {
            return None;
        }
    }
    let argv = exec_argv(&unescape(get.get("Exec")?))?;
    let program = Path::new(&argv[0]).file_name()?.to_str()?;
    if program == "blik" {
        return None;
    }
    Some(Entry {
        name: unescape(get.get("Name")?),
        argv,
        copy: EditCopy::Off,
    })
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
/// field codes %f %F %u %U -> `{path}`, %i %c %k and the deprecated codes dropped, `%%` -> `%`.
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
        let mut s = String::with_capacity(a.len());
        let mut cs = a.chars();
        while let Some(c) = cs.next() {
            if c != '%' {
                s.push(c);
                continue;
            }
            match cs.next() {
                Some('f' | 'F' | 'u' | 'U') => s.push_str(PATH),
                Some('%') => s.push('%'),
                _ => {}
            }
        }
        out.push(s);
    }
    (!out.is_empty() && !out[0].is_empty()).then_some(out)
}

/// `program` names an executable: an absolute / relative path that exists, or a name on `$PATH`.
fn runnable(program: &str) -> bool {
    if program.contains('/') {
        return Path::new(program).is_file();
    }
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|d| d.join(program).is_file()))
}

/// Start `argv` detached: no shell, stdio to /dev/null, a thread reaps it. Only a failure to
/// START is an error; what the program does afterwards is its own business.
pub fn spawn(argv: &[String]) -> Result<(), String> {
    let (program, args) = argv.split_first().ok_or("empty command")?;
    let mut child = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start {program}: {e}"))?;
    std::thread::spawn(move || {
        #[expect(
            let_underscore_drop,
            reason = "reaps the child so it leaves no zombie; the program runs on its own"
        )]
        let _ = child.wait();
    });
    Ok(())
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
        let d = std::env::temp_dir().join(format!("blik-openwith-png-{}", std::process::id()));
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
            exec_argv(r#""/opt/my app/run" --title "a \"b\"" --pct=100%% --open=%f"#).unwrap(),
            [
                "/opt/my app/run",
                "--title",
                "a \"b\"",
                "--pct=100%",
                "--open={path}"
            ]
        );
        assert_eq!(exec_argv(r#"broken "unterminated"#), None);
        assert_eq!(exec_argv("   "), None);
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
        let root = std::env::temp_dir().join(format!("blik-openwith-{}", std::process::id()));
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

    #[test]
    fn spawn_reports_a_program_that_cannot_start() {
        assert!(spawn(&["blik-no-such-program-t021".into()])
            .unwrap_err()
            .contains("cannot start"));
        assert!(spawn(&["true".into()]).is_ok());
    }
}
