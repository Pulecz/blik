//! What the command line says about itself (T-615, D-512): one table of the flags and the commands, and from it
//! `blik --help` (one screen), `blik --help all` (every flag, by group) and the man page `pkg/blik.1`.
//!
//! A flag added or reworded: `BLIK_WRITE_MANUAL=1 cargo test -p blik usage` writes the man page anew.

use crate::cli;
use std::fmt::Write as _;

/// A flag: how it is typed, what it does, and what only the full help and the man page add.
pub(crate) struct Flag {
    form: &'static str,
    says: &'static str,
    more: &'static str,
    /// On the short help.
    daily: bool,
}

const fn daily(form: &'static str, says: &'static str, more: &'static str) -> Flag {
    Flag {
        form,
        says,
        more,
        daily: true,
    }
}

const fn rare(form: &'static str, says: &'static str, more: &'static str) -> Flag {
    Flag {
        form,
        says,
        more,
        daily: false,
    }
}

const OPENS: [(&str, &str); 6] = [
    (
        "FILE",
        "its whole folder, beginning at that file; several files: only these",
    ),
    (
        "FOLDER",
        "its pictures and videos, from the one you saw last there",
    ),
    (
        "BOOK.cbz",
        "a comic archive (.cbz .cbr .cbt .cb7), page by page",
    ),
    ("http://...", "a picture from the web, held in memory"),
    ("(nothing)", "the last folder again"),
    (
        "-- *",
        "every name in this folder, also one that begins with a dash",
    ),
];

const FLAGS: [(&str, &[Flag]); 6] = [
    (
        "How it opens",
        &[
            daily("--grid", "start with the thumbnail grid", ""),
            daily(
                "-r, --recursive",
                "a folder with its subfolders",
                "its own pictures first, then each subfolder's",
            ),
            daily(
                "--single",
                "only the named file, its folder is not read",
                "fast in a huge folder or on a slow drive",
            ),
            daily(
                "--playlist=FILE",
                "the files and addresses a list names, one a line",
                "a line `#BLIK-VIEW turn=90 mirror=1` before a picture shows it so (turn 0, 90, 180 or 270 clockwise, \
                 mirror 0 or 1, done first); its file stays as it is",
            ),
            daily(
                "--compare-pairs A B ...",
                "compare two pictures side by side, then the next two",
                "A is the reference; an even count of files",
            ),
            daily(
                "--tiles[=LAYOUT]",
                "play the videos side by side: grid, centre, best or mosaic",
                "each tile is a player with a list of its own; `[video] tiles` says how many there are (6), and more files \
                 are dealt over them. With --input-ipc-server and no file the window waits for its tiles",
            ),
            rare(
                "--image-display-duration=SECONDS",
                "start the slideshow, a picture every SECONDS; inf holds",
                "",
            ),
            rare(
                "--http-header-fields='NAME: VALUE,...'",
                "headers, a login say, for the server of the first address",
                "",
            ),
        ],
    ),
    (
        "How it runs",
        &[
            daily("--config PATH", "another config file for this run", ""),
            daily(
                "--keys=mpv",
                "mpv's keys on pictures too, where they fit",
                "> < and Enter change the picture, f and Esc the full screen, Space pauses, Alt+arrows move the picture, F8 and \
                 Shift+Enter open the grid; a right click pauses, a middle click goes back. The other keys stay blik's",
            ),
            daily(
                "--no-gpu",
                "software rendering, without the graphics card",
                "Mesa's lavapipe (package vulkan-swrast): no memory of the card is used, a zoom costs the processor. \
                 `[perf] gpu = false` does it always",
            ),
            daily(
                "-v, --verbose",
                "verbose: print what is opened and shown",
                "",
            ),
            daily(
                "-h, --help [all]",
                "this help; with all, every flag there is",
                "",
            ),
            daily("-V, --version", "the version and what this build can do", ""),
        ],
    ),
    (
        "Videos",
        &[
            rare(
                "--mpv-config=DIR",
                "the mpv folder videos use: mpv.conf, input.conf, scripts",
                "`mpv` in blik's config folder when it is not given",
            ),
            rare("--mpv-profile=NAME", "a profile of that mpv.conf", ""),
            rare(
                "--log-file=PATH",
                "mpv's own log of the video",
                "as detailed as `mpv -v -v`; the tiles of a window write PATH-tile1, PATH-tile2 and so on. The small players \
                 in the grid write none, and blik's own lines stay on stderr",
            ),
            rare(
                "--tile-sound=all|focused",
                "tile sound: from all tiles, or only from the active one",
                "over `[video] tile_sound`",
            ),
            rare(
                "--tiles-bar-hidden",
                "hide the tile toolbar until the pointer comes to its edge",
                "needs `[video] tiles_bar_hide_secs` above 0",
            ),
        ],
    ),
    (
        "Clips side by side, to judge encodes",
        &[
            rare(
                "--clip-screens FILE",
                "2 to 6 labelled clips a screen, one screen after the other",
                "FILE holds PATH<TAB>LABEL lines, a blank line between two screens; the first clip of a screen is the \
                 reference. PageDown and PageUp change the screen, y picks the clip with the frame, = says that none looks \
                 different",
            ),
            rare(
                "--clips-by-time[=SECONDS]",
                "match them by time, not by frame number, from SECONDS on",
                "for whole videos of any frame rate. A line may be PATH<TAB>LABEL<TAB>OFFSET, that clip shown OFFSET seconds \
                 further than the reference, or less when it is below 0",
            ),
            rare(
                "--clip-picks FILE",
                "write each pick into FILE, which must not exist yet",
                "a line is SCREEN<TAB>TILE<TAB>LABEL<TAB>PATH, or SCREEN<TAB>same",
            ),
        ],
    ),
    (
        "For a program that drives blik",
        &[
            rare(
                "--input-ipc-server=PATH",
                "a control socket that speaks mpv's JSON protocol",
                "loadfile, loadlist, playlist-next, observe_property, keybind and more. With nothing named, blik starts empty \
                 and waits",
            ),
            rare(
                "--tile-into=SOCKET",
                "a new tile in the tiles window that answers on SOCKET",
                "the window is started when nothing answers there. The tile's own socket is --input-ipc-server; this call \
                 ends when the tile closes, so it stands in the place of a player",
            ),
            rare(
                "--tile-view",
                "with --tile-into: the tile is a whole blik, not a bare player",
                "",
            ),
            rare(
                "--tile-starter=PID",
                "with --tiles: quit when PID ends before a tile came",
                "--tile-into sets it on the window it starts",
            ),
        ],
    ),
    (
        "Measurements without a window",
        &[
            rare(
                "--selftest FOLDER|FILE",
                "read a folder ahead as the viewer does",
                "",
            ),
            rare("--selftest-thumbs FOLDER [MOST]", "make the thumbnails", ""),
            rare(
                "--selftest-collage FOLDER [COUNT]",
                "two collage pages: time and memory",
                "",
            ),
            rare(
                "--selftest-decode FOLDER",
                "read every picture: how many of each format open",
                "",
            ),
            rare(
                "--selftest-cull FOLDER",
                "move and delete files there and undo it",
                "this one CHANGES the folder, which must hold a file .blik-cull-sandbox",
            ),
        ],
    ),
];

/// A command: its name, what it needs, what it does, and its own help.
struct Task {
    name: &'static str,
    form: &'static str,
    says: &'static str,
    #[cfg_attr(not(test), expect(dead_code, reason = "only the man page prints it"))]
    help: &'static str,
}

const fn task(
    name: &'static str,
    form: &'static str,
    says: &'static str,
    help: &'static str,
) -> Task {
    Task {
        name,
        form,
        says,
        help,
    }
}

/// The commands: a line of the short help each family.
const TASKS: [(&str, &[Task]); 7] = [
    (
        "resized copies, or convert to another format",
        &[
            task(
                "shrink",
                "-o DIR INPUT...",
                "export resized copies",
                cli::USAGE,
            ),
            task(
                "convert",
                "-o DIR --to FORMAT INPUT...",
                "convert to another format",
                cli::USAGE,
            ),
        ],
    ),
    (
        "copies: optimized, without metadata, EXIF rotation applied, JPEG XL",
        &[
            task(
                "optimize",
                "-o DIR INPUT...",
                "optimize without loss (JPEG, PNG)",
                cli::FIX_USAGE,
            ),
            task(
                "strip",
                "-o DIR INPUT...",
                "remove metadata, or only the GPS position",
                cli::FIX_USAGE,
            ),
            task(
                "orient",
                "-o DIR INPUT...",
                "apply the EXIF rotation",
                cli::FIX_USAGE,
            ),
            task(
                "recompress",
                "-o DIR [--restore] INPUT...",
                "JPEG to JPEG XL and back without loss, byte for byte",
                cli::FIX_USAGE,
            ),
        ],
    ),
    (
        "sort by date taken; nothing moves without --apply",
        &[
            task(
                "rename",
                "INPUT...",
                "rename by date taken",
                cli::ORGANIZE_USAGE,
            ),
            task(
                "datefolders",
                "INPUT...",
                "move into folders by date taken",
                cli::ORGANIZE_USAGE,
            ),
            task(
                "fixext",
                "INPUT...",
                "correct wrong file extensions",
                cli::ORGANIZE_USAGE,
            ),
            task(
                "rawsplit",
                "INPUT...",
                "move the RAW files of RAW+JPEG pairs into RAW/",
                cli::ORGANIZE_USAGE,
            ),
            task(
                "undo",
                "[LOG]",
                "undo the last of these four",
                cli::ORGANIZE_USAGE,
            ),
        ],
    ),
    (
        "damaged files, statistics, duplicates; only reads",
        &[
            task(
                "check",
                "INPUT...",
                "find damaged files",
                cli::INSPECT_USAGE,
            ),
            task(
                "stats",
                "INPUT...",
                "statistics of a folder: formats, dates, cameras",
                cli::INSPECT_USAGE,
            ),
            task(
                "dupes",
                "INPUT...",
                "find duplicates and similar pictures",
                cli::INSPECT_USAGE,
            ),
        ],
    ),
    (
        "a folder as a comic archive or a PDF; contact sheets",
        &[
            task(
                "pack",
                "--cbz|--pdf -o DIR INPUT...",
                "each folder as one comic archive or PDF",
                cli::PACK_USAGE,
            ),
            task(
                "sheet",
                "-o DIR INPUT...",
                "contact sheets, also of a video",
                cli::SHEET_USAGE,
            ),
        ],
    ),
    (
        "print a theme's file; write the config file",
        &[
            task(
                "theme",
                "NAME",
                "print a shipped theme's file, to start your own from",
                cli::THEME_USAGE,
            ),
            task(
                "init",
                "",
                "write the config file with every setting in it; one that is there stays",
                "",
            ),
        ],
    ),
    (
        "for the desktop: a web page's link shows a file",
        &[task(
            "link",
            "URL",
            "show the file a blik://show link names, in the file manager",
            cli::LINK_USAGE,
        )],
    ),
];

/// The line under a refusal, in the place of the whole help.
pub(crate) const HINT: &str = "`blik --help` has the everyday flags, `blik --help all` every one";

/// The line under a command's refusal.
pub(crate) fn hint(command: &str) -> String {
    format!("`blik {command} --help` has its flags")
}

const WIDTH: usize = 100;

/// `head`, then `text` in lines that begin at column `at` and end before `WIDTH`.
fn row(out: &mut String, head: &str, text: &str, at: usize) {
    let mut line = format!("  {head}");
    if line.len() + 2 > at {
        let _ = writeln!(out, "{line}");
        line.clear();
    }
    let mut empty = true;
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        if !empty && line.len() + 1 + word.len() > WIDTH {
            let _ = writeln!(out, "{line}");
            line.clear();
            empty = true;
        }
        if empty {
            let _ = write!(line, "{:w$}", "", w = at.saturating_sub(line.len()));
        } else {
            line.push(' ');
        }
        line.push_str(word);
        empty = false;
    }
    let _ = writeln!(out, "{line}");
}

fn head() -> String {
    "blik shows pictures and videos and sorts them into folders.\n\n\
     usage: blik [FLAGS] [FILE | FOLDER | ADDRESS ...]\n\n"
        .to_string()
}

/// `blik --help`.
pub(crate) fn short() -> String {
    const AT: usize = 28;
    let mut out = head();
    for (what, says) in OPENS {
        row(&mut out, what, says, AT);
    }
    out.push_str("\nflags\n");
    for f in FLAGS.iter().flat_map(|(_, flags)| *flags) {
        if f.daily {
            row(&mut out, f.form, f.says, AT);
        }
    }
    out.push_str("\ncommands, without a window; `blik NAME --help` has the flags of each\n");
    for (says, tasks) in TASKS {
        let names: Vec<&str> = tasks.iter().map(|t| t.name).collect();
        row(&mut out, &names.join(" "), says, 46);
    }
    out.push_str("\nIn the window ? lists the keys and : finds a command. More: blik --help all, ");
    out.push_str(if cfg!(any(windows, target_os = "macos")) {
        "MANUAL.md\n"
    } else {
        "man blik\n"
    });
    out
}

/// `blik --help all`.
pub(crate) fn full() -> String {
    const AT: usize = 32;
    let mut out = head();
    for (what, says) in OPENS {
        row(&mut out, what, says, AT);
    }
    for (group, flags) in FLAGS {
        let _ = writeln!(out, "\n{group}");
        for f in flags {
            row(&mut out, f.form, &told(f), AT);
        }
    }
    out.push_str("\nCommands, without a window; `blik NAME --help` has the flags of each\n");
    for t in TASKS.iter().flat_map(|(_, tasks)| *tasks) {
        let form = format!("{} {}", t.name, t.form);
        row(&mut out, form.trim_end(), t.says, 42);
    }
    out
}

/// The short words and the rest, as two parts of one text.
fn told(f: &Flag) -> String {
    if f.more.is_empty() {
        f.says.to_string()
    } else {
        format!("{}; {}", f.says, f.more)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pkg/blik.1");
    const MANUAL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../MANUAL.md");

    fn read(path: &str) -> String {
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    fn flags() -> impl Iterator<Item = &'static Flag> {
        FLAGS.iter().flat_map(|(_, flags)| flags.iter())
    }

    /// The flags alone: `-r, --recursive` is two.
    fn names() -> Vec<&'static str> {
        let words = flags().flat_map(|f| f.form.split([' ', ',', '=', '[']));
        words.filter(|w| w.starts_with('-')).collect()
    }

    #[test]
    fn the_short_help_fits_one_screen() {
        let text = short();
        let widest = text.lines().map(str::len).max().unwrap_or(0);
        assert!(text.lines().count() <= 40, "{}", text.lines().count());
        assert!(widest <= WIDTH, "{widest}");
        assert!(text.contains("--help all"));
    }

    #[test]
    fn the_full_help_has_every_flag_and_command_and_stays_in_its_width() {
        let text = full();
        for f in flags() {
            assert!(text.contains(&format!("\n  {}", f.form)), "{}", f.form);
        }
        for t in TASKS.iter().flat_map(|(_, tasks)| tasks.iter()) {
            assert!(text.contains(&format!("\n  {} ", t.name)), "{}", t.name);
        }
        let wide: Vec<&str> = text.lines().filter(|l| l.len() > WIDTH).collect();
        assert!(wide.is_empty(), "{wide:?}");
    }

    /// The arms of the reader and the table name the same flags.
    #[test]
    fn the_table_has_the_flags_that_are_read_and_no_other() {
        let source = include_str!("app/flags.rs");
        let mut read: Vec<&str> = Vec::new();
        for line in source.lines().map(str::trim_start) {
            let arm = line.starts_with("\"-") || line.starts_with("| \"-");
            if !arm {
                continue;
            }
            let arms = line.split("=>").next().unwrap_or(line);
            let quoted = arms.split('"').skip(1).step_by(2);
            read.extend(quoted.filter(|w| w.starts_with('-') && !w.contains(' ')));
        }
        read.sort_unstable();
        read.dedup();
        let mut told = names();
        told.sort_unstable();
        assert!(read.len() > 30, "{read:?}");
        assert_eq!(read, told);
    }

    #[test]
    fn the_manual_names_every_flag_and_command_of_the_help() {
        let manual = read(MANUAL);
        let tasks = TASKS.iter().flat_map(|(_, tasks)| tasks.iter());
        let names = names().into_iter().map(str::to_string);
        let missing: Vec<String> = names
            .chain(tasks.map(|t| format!("blik {}", t.name)))
            .filter(|n| !manual.contains(&format!("`{n}")))
            .collect();
        assert!(missing.is_empty(), "MANUAL.md names no {missing:?}");
    }

    /// `text` as roff takes it: a backslash, a dash and a line that begins like a request.
    fn roff(text: &str) -> String {
        let plain = text.replace('\\', "\\e").replace('-', "\\-");
        let lines = plain.lines().map(|l| {
            if l.starts_with(['.', '\'']) {
                format!("\\&{l}")
            } else {
                l.to_string()
            }
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    /// Text with `code` in it: bold in the man page.
    fn prose(text: &str) -> String {
        let mut out = String::new();
        for (n, part) in text.split('`').enumerate() {
            if n % 2 == 1 {
                let _ = write!(out, "\\fB{}\\fR", roff(part));
            } else {
                out.push_str(&roff(part));
            }
        }
        out
    }

    /// Chapter 16 of the manual, which blik-core's own test holds to the code.
    fn keys(out: &mut String) {
        let manual = read(MANUAL);
        let part = manual.split_once("<!-- commands -->\n").expect("a mark").1;
        let part = part.split_once("<!-- /commands -->").expect("a mark").0;
        for line in part.lines() {
            if let Some(group) = line.strip_prefix("### ") {
                let _ = writeln!(out, ".SS {}", roff(group));
            } else if let Some(cells) = line.strip_prefix("| `") {
                let (name, rest) = cells.split_once("` | ").expect("a name");
                let (says, keys) = rest.split_once(" | ").expect("what it does");
                let keys = keys.trim_end_matches('|').trim();
                let keys = if keys.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", prose(keys))
                };
                let _ = writeln!(out, ".TP\n.B {}\n{}{keys}", roff(name), prose(says));
            }
        }
    }

    fn man() -> String {
        let mut out = String::from(
            ".\\\" written by crates/blik/src/usage.rs: BLIK_WRITE_MANUAL=1 cargo test -p blik usage\n\
             .TH BLIK 1 \"\" blik \"User Commands\"\n.SH NAME\n\
             blik \\- show pictures and videos and sort them into folders\n.SH SYNOPSIS\n\
             .B blik\n[\\fIFLAGS\\fR] [\\fIFILE\\fR | \\fIFOLDER\\fR | \\fIADDRESS\\fR ...]\n.br\n\
             .B blik\n\\fICOMMAND\\fR [\\fIFLAGS\\fR] \\fIINPUT\\fR...\n.SH DESCRIPTION\nWhat it is given decides what it \
             shows:\n",
        );
        for (what, says) in OPENS {
            let _ = writeln!(out, ".TP\n.B {}\n{}", roff(what), prose(says));
        }
        out.push_str(".SH OPTIONS\n");
        for (group, flags) in FLAGS {
            let _ = writeln!(out, ".SS {}", roff(group));
            for f in flags {
                let _ = writeln!(out, ".TP\n.B {}\n{}", roff(f.form), prose(&told(f)));
            }
        }
        out.push_str(
            ".SH COMMANDS\nThese open no window. None of them writes over an existing file.\n",
        );
        for t in TASKS.iter().flat_map(|(_, tasks)| *tasks) {
            let form = format!("blik {} {}", t.name, t.form);
            let _ = writeln!(out, ".TP\n.B {}\n{}", roff(form.trim_end()), prose(t.says));
        }
        let mut told: Vec<&str> = Vec::new();
        for (_, tasks) in TASKS {
            for help in tasks.iter().map(|t| t.help).filter(|h| !h.is_empty()) {
                if told.contains(&help) {
                    continue;
                }
                told.push(help);
                let same = tasks.iter().filter(|t| t.help == help);
                let names: Vec<&str> = same.map(|t| t.name).collect();
                let help = help
                    .trim_start_matches("usage: ")
                    .replace("\n       blik ", "\nblik ");
                let text = roff(&help);
                let _ = writeln!(out, ".SS {}\n.nf\n{text}\n.fi", names.join(", "));
            }
        }
        out.push_str(
            ".SH KEYS\nEach line is a command by the name that \\fB[keys.*]\\fR in the config takes and \\fB:\\fR finds, \
             what it does, and its keys as they are shipped. A key without a word in front is the viewer's.\n",
        );
        keys(&mut out);
        out.push_str(
            ".SH FILES\n.TP\n.I ~/.config/blik/config.toml\nThe settings; \\fBblik init\\fR writes the file with every one \
             in it and its default.\n.TP\n.I ~/.config/blik/themes/\nYour own themes.\n.TP\n.I ~/.config/blik/mpv/\nWhat \
             videos use in the place of \\fI~/.config/mpv\\fR.\n.TP\n.I ~/.local/state/blik/\nThe last folders, the undo \
             log, the log of events.\n.TP\n.I /usr/share/doc/blik/MANUAL.md\nThe manual, with every setting.\n.SH EXIT \
             STATUS\n.TP\n.B 0\nAll went well.\n.TP\n.B 1\nSome file failed, or a check found damage.\n.TP\n.B 2\nThe \
             command line or the config was refused.\n.SH SEE ALSO\n.BR mpv (1)\n",
        );
        out
    }

    #[test]
    fn the_man_page_is_the_table() {
        let want = man();
        if std::env::var_os("BLIK_WRITE_MANUAL").is_some() {
            std::fs::write(MAN, want).expect("pkg/blik.1");
            return;
        }
        assert!(
            read(MAN) == want,
            "pkg/blik.1 is not what blik has: BLIK_WRITE_MANUAL=1 cargo test -p blik usage"
        );
    }
}
