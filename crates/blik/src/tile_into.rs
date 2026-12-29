//! `blik --tile-into=WINDOW_SOCK [--input-ipc-server=SOCK] [FILE ...]` (T-169, D-227): the helper a
//! controller starts in place of a player. It asks the tiles window answering on WINDOW_SOCK for a new
//! tile (`blik-tile-open`), starts that window when nothing answers there, and waits until its tile
//! closes, so the controller's code for one player (spawn, dial SOCK, reap on the exit) runs unchanged.
//! It opens no window and no player of its own.

use crate::words::{Word, Words};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// How long a helper waits for the tiles window it started to answer.
const START_WAIT: Duration = Duration::from_secs(10);

/// After the window this helper started has exited (another helper's won the socket, or it refused),
/// how long another window may take to answer before the helper gives up.
const AFTER_EXIT_WAIT: Duration = Duration::from_secs(1);

/// The flags with a value in the next argument that the window takes from the helper.
const VALUE_FLAGS: [&str; 6] = [
    "--config",
    "--keys",
    "--image-display-duration",
    "--mpv-config",
    "--mpv-profile",
    "--tile-sound",
];

/// The tiles window's command line from the helper's arguments: `--tiles --input-ipc-server=WINDOW`
/// and the helper's own config, key and mpv flags, without its `--tile-into`, its own socket and its
/// files (they go into the tile).
pub fn window_args(args: &[OsString], window: &Path) -> Vec<OsString> {
    let mut socket = OsString::from("--input-ipc-server=");
    socket.push(window);
    let mut out = vec![OsString::from("--tiles"), socket];
    let mut all = Words::new(args.to_vec());
    // `Flags::read` went through the same words: what cannot be read ended the start there
    while let Ok(Some(word)) = all.next() {
        // a name is the tile's file
        let Word::Flag(name, value) = word else {
            continue;
        };
        // the helper's own: its window socket, its tile's socket, its tile's log (D-255), and its tile's login, which goes
        // over the socket: the window outlives the helper, and `ps` shows its command line to all
        let own = matches!(
            name.as_str(),
            "--tile-into" | "--input-ipc-server" | "--log-file" | "--http-header-fields"
        );
        let takes_value = own || VALUE_FLAGS.contains(&name.as_str());
        match value {
            Some(v) if !own => {
                let mut whole = OsString::from(format!("{name}="));
                whole.push(v);
                out.push(whole);
            }
            None if takes_value => {
                let v = all.value();
                if !own {
                    out.push(name.into());
                    out.extend(v);
                }
            }
            None if matches!(name.as_str(), "--no-gpu" | "--tiles-bar-hidden") => {
                out.push(name.into());
            }
            // `--verbose`: the window's output goes nowhere
            _ => {}
        }
    }
    out
}

/// `blik-tile-open`'s words after SOCK: the tile's own options (`--` after them) and its files, each
/// a path the window can open from its own folder, or a URL as it is.
fn open_words(flags: &blik_core::ipc::TileFlags, files: &[PathBuf]) -> Vec<String> {
    let mut out = flags.words();
    out.extend(files.iter().map(|f| {
        let s = f.to_string_lossy();
        if blik_core::source::is_url(&s) {
            s.into_owned()
        } else {
            absolute(f).to_string_lossy().into_owned()
        }
    }));
    out
}

/// A path the window can open from its own folder (it may have started in another).
fn absolute(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Run the helper; its exit code: 0 when its tile closed, 1 when the window refused or never answered.
pub fn run(
    window: &Path,
    own: Option<&Path>,
    files: &[PathBuf],
    flags: &blik_core::ipc::TileFlags,
    args: &[OsString],
    verbose: bool,
) -> i32 {
    // the socket's lines are text: such a name would arrive as another file's
    if let Some(odd) = files.iter().find(|f| f.to_str().is_none()) {
        eprintln!(
            "blik: --tile-into: {}: the name is not UTF-8, the window's socket cannot carry it",
            odd.display()
        );
        return 1;
    }
    let window = absolute(window);
    let conn = match UnixStream::connect(&window) {
        Ok(c) => c,
        Err(_) => match start_window(&window, &window_args(args, &window), verbose) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("blik: --tile-into: {e}");
                return 1;
            }
        },
    };
    let socket = own.map_or_else(String::new, |p| absolute(p).to_string_lossy().into_owned());
    let mut words = vec![json!("blik-tile-open"), json!(socket)];
    // the tile's own header fields and duration (D-232), then `--` and its files
    words.extend(open_words(flags, files).into_iter().map(Value::String));
    let line = json!({"command": words, "request_id": 1}).to_string() + "\n";
    if let Err(e) = (&conn).write_all(line.as_bytes()) {
        eprintln!("blik: --tile-into: {}: {e}", window.display());
        return 1;
    }
    let mut opened = false;
    for line in BufReader::new(&conn).lines() {
        let Ok(line) = line else { break };
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if v.get("request_id").and_then(Value::as_i64) == Some(1) {
            match v.get("error").and_then(Value::as_str) {
                Some("success") => {
                    opened = true;
                    if verbose {
                        let n = v.get("data").map_or_else(String::new, Value::to_string);
                        println!("blik: tile {n} open in {}", window.display());
                    }
                }
                Some(e) => {
                    eprintln!("blik: --tile-into: {e}");
                    return 1;
                }
                None => {
                    eprintln!(
                        "blik: --tile-into: {} answered no error field",
                        window.display()
                    );
                    return 1;
                }
            }
        } else if v.get("event").and_then(Value::as_str) == Some("shutdown") {
            break;
        } else if let Some((index, kind, asked, shown)) = blik_core::ipc::shown_of(&v) {
            // T-486 (D-405): its tile's item drew its first frame; the window has no stdout here
            if verbose {
                let (asked, shown) = (u128::from(asked), u128::from(shown));
                println!("{}", crate::shown_line(index, &kind, asked, shown));
            }
        }
    }
    if !opened {
        eprintln!(
            "blik: --tile-into: {} closed before it answered",
            window.display()
        );
        return 1;
    }
    if verbose {
        println!("blik: tile closed");
    }
    0
}

/// Start the tiles window in a session of its own (it outlives this helper and its terminal) and wait
/// until a window answers on `window`: this one, or the one another helper started at the same moment
/// (the loser's bind refuses a socket that answers, and it exits). The window gets this helper's pid
/// (`--tile-starter`, T-251): a helper killed before its tile opens leaves no empty window behind.
fn start_window(window: &Path, args: &[OsString], verbose: bool) -> Result<UnixStream, String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot find blik itself: {e}"))?;
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .arg(format!("--tile-starter={}", std::process::id()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: only setsid runs between fork and exec; its failure comes back as the spawn's error.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() < 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("cannot start the tiles window: {e}"))?;
    if verbose {
        println!("blik: tiles window started, pid {}", child.id());
    }
    let deadline = Instant::now() + START_WAIT;
    let mut exited: Option<(std::process::ExitStatus, Instant)> = None;
    loop {
        if let Ok(c) = UnixStream::connect(window) {
            return Ok(c);
        }
        if exited.is_none() {
            if let Ok(Some(status)) = child.try_wait() {
                exited = Some((status, Instant::now()));
            }
        }
        let now = Instant::now();
        let gave_up = match exited {
            Some((_, at)) => now >= at + AFTER_EXIT_WAIT,
            None => now >= deadline,
        };
        if gave_up {
            return Err(match exited {
                Some((status, _)) => format!(
                    "the tiles window exited ({status}) and nothing answers on {}; `blik --tiles \
                     --input-ipc-server={}` says why",
                    window.display(),
                    window.display()
                ),
                None => format!(
                    "nothing answered on {} within {} s",
                    window.display(),
                    START_WAIT.as_secs()
                ),
            });
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blik_core::source::ServerFields;

    fn words(s: &str) -> Vec<OsString> {
        s.split(' ').map(OsString::from).collect()
    }

    #[test]
    fn the_window_takes_the_helpers_flags_but_not_its_tile() {
        let w = Path::new("/run/w.sock");
        // The controller's form: its socket, its key profile, mpv folder and tile sound go along;
        // the socket stays the tile's
        assert_eq!(
            window_args(
                &words("--tile-into=/run/w.sock --input-ipc-server=/run/t1.sock --keys=mpv --mpv-config=/m --mpv-profile=player --tile-sound=all"),
                w
            ),
            words("--tiles --input-ipc-server=/run/w.sock --keys=mpv --mpv-config=/m --mpv-profile=player --tile-sound=all")
        );
        // the spaced forms, a config file and --no-gpu; files and --verbose stay out
        assert_eq!(
            window_args(
                &words("--tile-into /run/w.sock --input-ipc-server /run/t2.sock --config c.toml --tile-sound all -v --no-gpu a.mp4 b.mkv"),
                w
            ),
            words("--tiles --input-ipc-server=/run/w.sock --config c.toml --tile-sound all --no-gpu")
        );
        // the tile's log stays the helper's, both spellings (D-255)
        assert_eq!(
            window_args(
                &words("--tile-into=/run/w.sock --log-file=/l/t1.log --log-file /l/t2.log a.mp4"),
                w
            ),
            words("--tiles --input-ipc-server=/run/w.sock")
        );
        // T-403 (D-383): the bar hidden at the start goes along
        assert_eq!(
            window_args(
                &words("--tile-into=/run/w.sock --tiles-bar-hidden a.mp4"),
                w
            ),
            words("--tiles --input-ipc-server=/run/w.sock --tiles-bar-hidden")
        );
        // after `--` a word is the tile's file, whatever it looks like (T-563)
        assert_eq!(
            window_args(
                &words("--tile-into=/run/w.sock --no-gpu -- --mpv-config=/evil a.mp4"),
                w
            ),
            words("--tiles --input-ipc-server=/run/w.sock --no-gpu")
        );
    }

    /// auditer 3562deeb: the tile's login stood in the window's command line for as long as the window lived.
    #[test]
    fn the_window_never_gets_the_tiles_login() {
        for login in [
            "--http-header-fields=Authorization:t1",
            "--http-header-fields Authorization:t1",
        ] {
            let args = words(&format!("--tile-into=/run/w.sock {login} --keys=mpv a.mp4"));
            assert_eq!(
                window_args(&args, Path::new("/run/w.sock")),
                words("--tiles --input-ipc-server=/run/w.sock --keys=mpv")
            );
        }
    }

    #[test]
    fn the_tile_open_carries_the_helpers_own_header_and_duration() {
        // T-178, D-232: the helper's own flags, `--`, then its files (URLs as they are)
        let flags = blik_core::ipc::TileFlags {
            headers: ServerFields::new(vec![("Authorization".into(), "Bearer t1".into())]),
            duration: Some(None),
            log_file: None,
            view: false,
        };
        let files = [PathBuf::from("/p/a.png"), PathBuf::from("http://h/blob/1")];
        assert_eq!(
            open_words(&flags, &files),
            vec![
                "--http-header-fields=Authorization: Bearer t1".to_string(),
                "--image-display-duration=inf".to_string(),
                "--".to_string(),
                "/p/a.png".to_string(),
                "http://h/blob/1".to_string(),
            ]
        );
        // no flags: the words 0.6.61 sent
        assert_eq!(
            open_words(&blik_core::ipc::TileFlags::default(), &files[..1]),
            vec!["/p/a.png".to_string()]
        );
    }
}
