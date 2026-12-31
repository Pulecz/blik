//! The link `blik://show?path=PATH` (T-620, D-516): a web page can start no program, so a page that lists files on this
//! computer asks blik to show one in the file manager. The folder opens with the file marked; the file itself is never
//! opened, no window of blik's comes up, and nothing goes back to the page.
//!
//! Any page can ask. So nothing happens until `[links] folders` names the folders a link may lead into, and the order is:
//! the text of the link, then its path against those folders, and only then a look at the disk, since on Windows a look at
//! `\\server` logs in there. What the folder really is, links followed, is held against them again. A refusal names the
//! setting and never what the link said.

use std::ffi::{OsStr, OsString};
use std::io::{Read as _, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// `[links]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Links {
    /// Where a link may lead; none = blik answers no link.
    pub folders: Vec<PathBuf>,
    /// The program that shows the file, [`PATH`] and [`FOLDER`] in the place of the names; empty = the desktop's own way.
    pub program: Vec<String>,
}

/// The file, in `[links] program`.
pub const PATH: &str = "{path}";
/// The folder it lies in: for a file manager that cannot mark a file.
pub const FOLDER: &str = "{folder}";

/// Why a link shows nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum No {
    /// Not a link blik knows.
    Unknown,
    /// `[links] folders` names no folder.
    Off,
    /// It leads out of the folders that are named.
    Elsewhere,
    /// The file or its folder is not there.
    Gone,
    /// The disk says nothing.
    NoAnswer,
    /// No program showed it.
    Failed(String),
    /// config.toml holds an error, so nobody knows which folders are named.
    Config,
}

impl No {
    /// The same for a notice, whose box is small: mako shows five lines of 27 letters, the title among them.
    pub fn notice(&self) -> &'static str {
        match self {
            No::Unknown => "blik does not know it.",
            No::Off => "No folder is allowed yet. See Settings, External programs.",
            No::Elsewhere => "It points outside the folders you allow.",
            No::Gone => "The file is not there.",
            No::NoAnswer => "The disk does not answer.",
            No::Failed(_) => "No file manager took it. See Settings, External programs.",
            No::Config => "config.toml has an error. Start blik to see it.",
        }
    }

    /// What the terminal reads, or none: a link that blik does not know does nothing at all.
    pub fn words(&self) -> Option<&'static str> {
        Some(match self {
            No::Unknown => return None,
            No::Off => "A link asked blik to show a file. blik does that for the folders you name: [links] folders in config.toml",
            No::Elsewhere => {
                "A link asked blik to show a file outside the folders that [links] folders in config.toml names"
            }
            No::Gone => "The file that a link asked blik to show is not there",
            No::NoAnswer => "A link asked blik to show a file, and its disk does not answer",
            No::Failed(_) => {
                "A link asked blik to show a file, and no file manager did: [links] program in config.toml names one"
            }
            No::Config => {
                "A link asked blik to show a file, and config.toml has an error: start blik, it names the line"
            }
        })
    }
}

/// What is wrong with `[links] program`, for the config's check: a name inside a longer word is often a shell's text, where
/// a file's name could say more than a name.
pub fn program_fault(program: &[String]) -> Option<&'static str> {
    let own = |a: &String| a == PATH || a == FOLDER;
    let inside = |a: &String| !own(a) && (a.contains(PATH) || a.contains(FOLDER));
    let file = |a: &String| a.replace(FOLDER, PATH);
    if program.is_empty() {
        None
    } else if program[0].is_empty() || inside(&program[0]) || own(&program[0]) {
        Some("must begin with a program's name")
    } else if program.iter().any(inside) {
        Some("must have {path} or {folder} as a word of its own")
    } else if !program.iter().any(own) {
        Some("must have {path} or {folder} in it")
    } else if crate::open_with::text_fault(&program.iter().map(file).collect::<Vec<_>>()).is_some()
    {
        Some("must not have {path} or {folder} where a shell reads a command")
    } else {
        None
    }
}

/// The path a link names. Everything but `A-Z a-z 0-9 - . _ ~ /` comes as `%XX`; a desktop may have put a letter beyond
/// ASCII back. One parameter; whatever else there is makes it none of blik's.
pub fn path_of(link: &str) -> Option<String> {
    let rest = link.strip_prefix("blik://show")?;
    let value = rest
        .strip_prefix('/')
        .unwrap_or(rest)
        .strip_prefix("?path=")?;
    let mut out = Vec::with_capacity(value.len());
    let mut bytes = value.bytes();
    while let Some(b) = bytes.next() {
        out.push(match b {
            b'%' => {
                let mut digit = || char::from(bytes.next()?).to_digit(16);
                (digit()? * 16 + digit()?) as u8
            }
            b'&' | b'#' | b'?' | b'=' | b'+' | 0..=b' ' | 0x7f => return None,
            b => b,
        });
    }
    let path = String::from_utf8(out).ok()?;
    (!path.is_empty() && !path.chars().any(char::is_control)).then_some(path)
}

/// The named folder that `path` lies below, by their text alone.
fn named<'a>(path: &str, folders: &'a [PathBuf], windows: bool) -> Option<&'a Path> {
    let at = parts(path, windows)?;
    let holds = |folder: &&PathBuf| {
        let Some(text) = folder.to_str() else {
            return false;
        };
        let other = windows && crate::os::leads_elsewhere(path, text);
        !other && parts(text, windows).is_some_and(|of| at.len() > of.len() && at.starts_with(&of))
    };
    folders.iter().find(holds).map(PathBuf::as_path)
}

/// The names in a whole path, for a comparison; none for a path that is not whole, or that goes up (`..`).
fn parts(path: &str, windows: bool) -> Option<Vec<String>> {
    let path = match windows {
        true => path.replace('/', "\\").to_lowercase(),
        false => path.to_string(),
    };
    let sign = if windows { '\\' } else { '/' };
    let whole = match windows {
        true => path.starts_with("\\\\") || path.get(1..3) == Some(":\\"),
        false => path.starts_with('/'),
    };
    let mut names: Vec<String> = path
        .split(sign)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    // Windows takes dots and blanks off a name's end: `.. ` can be `..`
    let odd = |p: &String| p == "." || p == ".." || windows && p.ends_with(['.', ' ']);
    if !whole || names.iter().any(odd) {
        return None;
    }
    if windows && path.starts_with("\\\\") {
        names.insert(0, "\\\\".to_string()); // `\\c:\x` is no drive
    }
    Some(names)
}

/// Whether a link can lead into `folder` at all, for the config's check.
pub fn can_be_named(folder: &Path) -> bool {
    (folder.to_str()).is_some_and(|f| parts(f, cfg!(windows)).is_some())
}

/// Where `path` really lies, when what its folder really is lies in what `folder` really is, and the file is there. This
/// place is shown, not `path`: a link on the way could lead elsewhere by then (D-529). The file may be a link: it is shown,
/// not followed.
fn really_there(path: &Path, folder: &Path) -> Result<PathBuf, No> {
    let real = |p: &Path| std::fs::canonicalize(p).map_err(|_| No::Gone);
    let home = real(path.parent().ok_or(No::Gone)?)?;
    if !home.starts_with(real(folder)?) {
        return Err(No::Elsewhere);
    }
    let file = home.join(path.file_name().ok_or(No::Gone)?);
    match std::fs::symlink_metadata(&file) {
        Ok(_) => Ok(plain(file)),
        Err(_) => Err(No::Gone),
    }
}

/// The Explorer takes no path in the form in which Windows gives a real one, `\\?\C:\` or `\\?\UNC\`.
#[cfg(windows)]
fn plain(real: PathBuf) -> PathBuf {
    let Some(rest) = real.to_str().and_then(|t| t.strip_prefix(r"\\?\")) else {
        return real;
    };
    match rest.strip_prefix(r"UNC\") {
        Some(share) => format!(r"\\{share}").into(),
        None => rest.into(),
    }
}

#[cfg(not(windows))]
fn plain(real: PathBuf) -> PathBuf {
    real
}

/// How long a disk may take: a link that waits for a dead one would leave a process behind at every click.
const DISK: Duration = Duration::from_secs(10);

/// Shows the file `link` names.
pub fn follow(link: &str, links: &Links) -> Result<(), No> {
    let path = path_of(link).ok_or(No::Unknown)?;
    if links.folders.is_empty() {
        return Err(No::Off);
    }
    let folder = named(&path, &links.folders, cfg!(windows)).ok_or(No::Elsewhere)?;
    let (path, folder) = (own_signs(path), folder.to_path_buf());
    let file = within(DISK, move || really_there(&path, &folder)).unwrap_or(Err(No::NoAnswer))?;
    // a page may ask a hundred times: one window a second is enough
    match seldom("link", Duration::from_secs(1)) {
        Some(_turn) => show(&file, &links.program).map_err(No::Failed),
        None => Ok(()),
    }
}

#[cfg(windows)]
fn own_signs(path: String) -> PathBuf {
    path.replace('/', "\\").into()
}

#[cfg(not(windows))]
fn own_signs(path: String) -> PathBuf {
    path.into()
}

/// What `work` says, or nothing after `long`; its thread is left behind then.
fn within<T: Send + 'static>(
    long: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || crate::besteffort::send(&tx, work()));
    rx.recv_timeout(long).ok()
}

/// Given back by hand: a program that another thread starts holds a copy of the file until it runs, and with it the lock.
struct Turn(std::fs::File);

impl Drop for Turn {
    fn drop(&mut self) {
        // closed next anyway
        self.0.unlock().ok();
    }
}

/// The turn for something that comes at most once in `every`, over all of blik's processes: held while it is kept, none
/// while another holds it or when the last one is too fresh. A run folder that cannot be used gives none.
fn seldom(what: &str, every: Duration) -> Option<Turn> {
    seldom_in(&crate::os::run_dir().ok()?, what, every)
}

fn seldom_in(dir: &Path, what: &str, every: Duration) -> Option<Turn> {
    let mut open = std::fs::OpenOptions::new();
    open.read(true).write(true).create(true).truncate(false);
    let file = open.open(dir.join(format!("{what}.last"))).ok()?;
    file.try_lock().ok()?;
    let turn = Turn(file);
    let mut file = &turn.0;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    let mut last = String::new();
    file.read_to_string(&mut last).ok()?;
    let last = Duration::from_millis(last.trim().parse().unwrap_or(0));
    // a clock that was set back does not close the door for years
    if last <= now && now - last < every {
        return None;
    }
    file.set_len(0).ok()?;
    file.rewind().ok()?;
    write!(file, "{}", now.as_millis()).ok()?;
    Some(turn)
}

/// The user's own program for it, or the desktop.
fn show(path: &Path, program: &[String]) -> Result<(), String> {
    if program.is_empty() {
        return by_desktop(path);
    }
    let folder = path.parent().unwrap_or(path);
    let mut argv = program.iter().map(|a| match a.as_str() {
        PATH => path.as_os_str(),
        FOLDER => folder.as_os_str(),
        word => OsStr::new(word),
    });
    let name = argv.next().unwrap_or_default().to_os_string();
    start(&name, argv.map(OsStr::to_os_string).collect())
}

/// Starts a program that may stay: a file manager. A quick end with an error is one.
fn start(program: &OsStr, args: Vec<OsString>) -> Result<(), String> {
    let mut cmd = crate::os::tool(program);
    cmd.args(args);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // the browser's end is not its end
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let name = program.to_string_lossy();
    let mut child = cmd.spawn().map_err(|e| format!("{name}: {e}"))?;
    let ended = within(Duration::from_secs(2), move || child.wait());
    match ended {
        // the Explorer says 1 when all went well
        Some(Ok(status)) if !status.success() && !cfg!(windows) => Err(format!("{name}: {status}")),
        _ => Ok(()),
    }
}

/// The file manager that answers for the desktop (`org.freedesktop.FileManager1`), which marks the file; without one the
/// folder alone, in the program for folders. Never the file: to open one can be to run it.
#[cfg(all(unix, not(target_os = "macos")))]
fn by_desktop(path: &Path) -> Result<(), String> {
    const NAME: &str = "org.freedesktop.FileManager1";
    const PLACE: &str = "/org/freedesktop/FileManager1";
    let uri = uri(path);
    let show = format!("{NAME}.ShowItems");
    let asked = on_the_bus(
        &[
            "--print-reply",
            "--reply-timeout=10000",
            &format!("--dest={NAME}"),
            PLACE,
            &show,
            &format!("array:string:{uri}"),
            "string:",
        ],
        &["--dest", NAME, "--object-path", PLACE, "--method", &show],
        &[&format!("['{uri}']"), "''"],
    );
    if asked {
        return Ok(());
    }
    let folder = path.parent().unwrap_or(path);
    start(OsStr::new("xdg-open"), vec![folder.into()])
}

/// One call on the session's bus, by `dbus-send`, else by `gdbus`: a desktop has one of them. Whether it was answered.
#[cfg(all(unix, not(target_os = "macos")))]
fn on_the_bus(dbus_send: &[&str], gdbus: &[&str], values: &[&str]) -> bool {
    // without a bus the tools would start one of their own, which stays
    let there = std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
        || std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|d| Path::new(&d).join("bus").exists());
    if !there {
        return false;
    }
    let ask = |program: &str, first: &[&str], args: &[&[&str]]| {
        let mut cmd = crate::os::tool(program);
        cmd.args(first).args(args.concat());
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd.status()
    };
    if !dbus_send.is_empty() {
        match ask("dbus-send", &["--session"], &[dbus_send]) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            said => return said.is_ok_and(|s| s.success()),
        }
    }
    let first = ["call", "--session", "--timeout", "10"];
    ask("gdbus", &first, &[gdbus, values]).is_ok_and(|s| s.success())
}

/// `path` as an address. All but the plain signs is written as `%XX`: `dbus-send` takes a list apart at its commas, and
/// `gdbus` a text at its quotes.
#[cfg(all(unix, not(target_os = "macos")))]
fn uri(path: &Path) -> String {
    let mut out = String::from("file://");
    for b in crate::os::bytes(path.as_os_str()) {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(char::from(*b));
            }
            b => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(target_os = "macos")]
fn by_desktop(_path: &Path) -> Result<(), String> {
    Err("blik answers no links on macOS".to_string())
}

/// The Explorer with the file marked, by its own call: a command line for it has rules of its own.
#[cfg(windows)]
fn by_desktop(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt as _;
    type Item = *mut core::ffi::c_void;
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: Item, kind: u32) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn ILCreateFromPathW(path: *const u16) -> Item;
        fn ILFree(item: Item);
        fn SHOpenFolderAndSelectItems(
            item: Item,
            count: u32,
            items: *const Item,
            flags: u32,
        ) -> i32;
    }
    const APARTMENT: u32 = 2;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: COM is started for this thread, which ends with the process; the text ends in a zero and lives through the
    // call; the item is freed once and not used after; with no items the first one is what gets marked in its folder
    let said = unsafe {
        CoInitializeEx(std::ptr::null_mut(), APARTMENT);
        let item = ILCreateFromPathW(wide.as_ptr());
        if item.is_null() {
            return Err("the Explorer does not know the file".to_string());
        }
        let said = SHOpenFolderAndSelectItems(item, 0, std::ptr::null(), 0);
        ILFree(item);
        said
    };
    if said < 0 {
        return Err(format!("the Explorer: error {said:#010x}"));
    }
    Ok(())
}

const TITLE: &str = "blik: link not opened";

/// A short notice on the desktop, at most one in 10 s; on Windows a small window, one at a time.
pub fn tell(no: &No) {
    let words = no.notice();
    let Some(_turn) = seldom("link-notice", Duration::from_secs(10)) else {
        return;
    };
    #[cfg(windows)]
    crate::os::say_in_window(&format!("{TITLE}\n\n{words}"));
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        const NAME: &str = "org.freedesktop.Notifications";
        const PLACE: &str = "/org/freedesktop/Notifications";
        let mut cmd = crate::os::tool("notify-send");
        cmd.args([
            "--app-name=blik",
            "--icon=blik",
            "--expire-time=10000",
            TITLE,
            words,
        ]);
        let said = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !said.is_ok_and(|s| s.success()) {
            on_the_bus(
                &[],
                &[
                    "--dest",
                    NAME,
                    "--object-path",
                    PLACE,
                    "--method",
                    &format!("{NAME}.Notify"),
                ],
                &["blik", "0", "blik", TITLE, words, "[]", "{}", "10000"],
            );
        }
    }
    #[cfg(target_os = "macos")]
    let _ = (TITLE, words);
}

/// Windows learns from the user's own registry which program answers `blik://`: a zip installs nothing, so
/// `blik link on` and `off` write it and take it out.
#[cfg(windows)]
pub mod registry {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt as _;
    use std::path::{Path, PathBuf};

    type Key = *mut core::ffi::c_void;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegSetKeyValueW(
            root: Key,
            key: *const u16,
            name: *const u16,
            kind: u32,
            data: *const u16,
            bytes: u32,
        ) -> i32;
        fn RegGetValueW(
            root: Key,
            key: *const u16,
            name: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut u16,
            bytes: *mut u32,
        ) -> i32;
        fn RegDeleteTreeW(root: Key, key: *const u16) -> i32;
    }
    /// `HKEY_CURRENT_USER`.
    pub(crate) const USER: Key = 0x8000_0001_u32 as i32 as isize as Key;
    /// `HKEY_LOCAL_MACHINE`.
    pub(crate) const ALL: Key = 0x8000_0002_u32 as i32 as isize as Key;
    const ONLY_A_NUMBER: u32 = 0x10;
    const TEXT: u32 = 1;
    const ONLY_TEXT: u32 = 2;
    const NOT_THERE: i32 = 2;
    const OURS: &str = "Software\\Classes\\blik";
    const COMMAND: &str = "Software\\Classes\\blik\\shell\\open\\command";
    /// What follows the program: the link is one word there, and `blik link` takes no second.
    const REST: &str = " link \"%1\"";

    fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
        text.as_ref().encode_wide().chain([0]).collect()
    }

    fn set(key: &str, name: &str, text: impl AsRef<OsStr>) -> Result<(), String> {
        let (key, name, data) = (wide(key), wide(name), wide(text));
        // SAFETY: all three texts end in a zero and live through the call; the length is the data's, its zero too
        let said = unsafe {
            RegSetKeyValueW(
                USER,
                key.as_ptr(),
                name.as_ptr(),
                TEXT,
                data.as_ptr(),
                (data.len() * 2) as u32,
            )
        };
        match said {
            0 => Ok(()),
            e => Err(format!(
                "the registry: {}",
                std::io::Error::from_raw_os_error(e)
            )),
        }
    }

    /// The number `name` in `key`, if there is one.
    pub(crate) fn number(root: Key, key: &str, name: &str) -> Option<u32> {
        let (key, name) = (wide(key), wide(name));
        let (mut data, mut bytes) = (0u32, 4u32);
        // SAFETY: both texts end in a zero; the number has the four bytes the call is told
        let said = unsafe {
            RegGetValueW(
                root,
                key.as_ptr(),
                name.as_ptr(),
                ONLY_A_NUMBER,
                std::ptr::null_mut(),
                (&raw mut data).cast(),
                &mut bytes,
            )
        };
        (said == 0).then_some(data)
    }

    /// The program that answers now, as its command stands there.
    pub fn command() -> Option<String> {
        let (key, name) = (wide(COMMAND), wide(""));
        let mut data = vec![0u16; 33_000];
        let mut bytes = (data.len() * 2) as u32;
        // SAFETY: both texts end in a zero; `bytes` holds the room of `data`, and says how much of it was written
        let said = unsafe {
            RegGetValueW(
                USER,
                key.as_ptr(),
                name.as_ptr(),
                ONLY_TEXT,
                std::ptr::null_mut(),
                data.as_mut_ptr(),
                &mut bytes,
            )
        };
        let end = data.iter().position(|c| *c == 0)?;
        (said == 0).then(|| String::from_utf16_lossy(&data[..end]))
    }

    /// `program` answers from now on.
    pub fn on(program: &Path) -> Result<(), String> {
        let mut command = std::ffi::OsString::from("\"");
        command.push(program);
        command.push("\"");
        command.push(REST);
        set(OURS, "", "URL:blik")?;
        set(OURS, "URL Protocol", "")?;
        set(COMMAND, "", command)
    }

    /// Nobody does. A key that another program wrote stays.
    pub fn off() -> Result<bool, String> {
        match command() {
            None => return Ok(false),
            Some(c) if !c.ends_with(REST) => {
                return Err("another program answers these links".to_string())
            }
            Some(_) => {}
        }
        let key = wide(OURS);
        // SAFETY: the text ends in a zero and lives through the call
        match unsafe { RegDeleteTreeW(USER, key.as_ptr()) } {
            0 => Ok(true),
            NOT_THERE => Ok(false),
            e => Err(format!(
                "the registry: {}",
                std::io::Error::from_raw_os_error(e)
            )),
        }
    }

    /// blik itself, as it runs.
    pub fn this_program() -> Result<PathBuf, String> {
        std::env::current_exe().map_err(|e| format!("Windows does not say where blik is: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::Scratch;

    fn folders(all: &[&str]) -> Vec<PathBuf> {
        all.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn a_link_is_one_path_and_nothing_else() {
        let ok = |l: &str| path_of(&format!("blik://show?path={l}"));
        assert_eq!(ok("/a/b.jpg").as_deref(), Some("/a/b.jpg"));
        assert_eq!(
            ok("/a%20b/x%2Cy%26%23%2B%25.jpg").as_deref(),
            Some("/a b/x,y&#+%.jpg")
        );
        assert_eq!(
            ok("/%C5%BElu%c5%a5.jpg").as_deref(),
            Some("/\u{17e}lu\u{165}.jpg")
        );
        // as KDE hands it on
        assert_eq!(ok("/\u{17e}.jpg").as_deref(), Some("/\u{17e}.jpg"));
        assert_eq!(
            path_of("blik://show/?path=/a").as_deref(),
            Some("/a"),
            "a browser may add the slash"
        );
        for bad in [
            "/a&open=1",
            "/a#x",
            "/a+b",
            "/a b",
            "/a?x",
            "/a=b",
            "",
            "/a%",
            "/a%2",
            "/a%zz",
            "/a%+1",
            "/a%00.jpg",
            "/a%0A.jpg",
            "/a%0d",
            "/a%7F",
            "/a%C2%85",
            "/a%FF",
            "/a%C5",
        ] {
            assert_eq!(ok(bad), None, "{bad}");
        }
        for bad in [
            "blik://open?path=/a",
            "blik://show?file=/a",
            "blik://show?x=1&path=/a",
            "blik://showpath=/a",
            "blik:show?path=/a",
            "BLIK://show?path=/a",
            "file:///a",
            "/a",
            "",
        ] {
            assert_eq!(path_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_path_is_held_against_the_named_folders_by_its_text() {
        let of = folders(&["/srv/pics", "/srv/a b/x/"]);
        let hit = |p: &str| named(p, &of, false).and_then(Path::to_str);
        assert_eq!(hit("/srv/pics/a.jpg"), Some("/srv/pics"));
        assert_eq!(hit("/srv/pics//2026/a.jpg"), Some("/srv/pics"));
        assert_eq!(hit("/srv/a b/x/y"), Some("/srv/a b/x/"));
        for out in [
            "/srv/pics",
            "/srv/pics/",
            "/srv/pics2/a.jpg",
            "/srv/a.jpg",
            "/srv/pics/../b.jpg",
            "/srv/pics/./b.jpg",
            "/srv/pics/sub/..",
            "srv/pics/a.jpg",
            "~/a.jpg",
            "/SRV/pics/a.jpg",
            "/",
        ] {
            assert_eq!(hit(out), None, "{out}");
        }
    }

    #[test]
    fn windows_paths_are_held_by_windows_rules() {
        let of = folders(&["C:\\Pics", "D:/films", "\\\\nas\\photos\\"]);
        let hit = |p: &str| named(p, &of, true).and_then(Path::to_str);
        assert_eq!(hit("C:\\pics\\a.jpg"), Some("C:\\Pics"));
        assert_eq!(hit("c:/Pics/2026/a.jpg"), Some("C:\\Pics"));
        assert_eq!(hit("D:\\Films\\a.mkv"), Some("D:/films"));
        assert_eq!(
            hit("\\\\NAS\\photos\\a.jpg"),
            Some("\\\\nas\\photos\\"),
            "the share that is named"
        );
        for out in [
            "\\\\nas\\other\\a.jpg",
            "\\\\evil\\photos\\a.jpg",
            "//evil/photos/a.jpg",
            "\\\\?\\C:\\Pics\\a.jpg",
            "\\\\.\\C:\\Pics\\a.jpg",
            "\\??\\C:\\Pics\\a.jpg",
            "\\\\c:\\pics\\a.jpg",
            "C:Pics\\a.jpg",
            "\\Pics\\a.jpg",
            "/srv/pics/a.jpg",
            "C:\\Pics\\..\\a.jpg",
            "C:\\Pics\\.. \\a.jpg",
            "C:\\Pics\\...\\a.jpg",
            "C:\\Pics\\a.jpg.",
            "C:\\Pics\\a.jpg:stream",
            "C:\\Pics\\NUL",
            "C:\\Pics\\con.jpg",
            "E:\\Pics\\a.jpg",
        ] {
            assert_eq!(hit(out), None, "{out}");
        }
    }

    #[test]
    #[cfg(unix)]
    fn a_folder_that_leads_out_is_seen_and_a_linked_file_is_only_shown() {
        use std::os::unix::fs::symlink;
        let dir = Scratch::new("link", "really");
        let (pics, out) = (dir.join("pics"), dir.join("out"));
        for d in [&pics, &out] {
            std::fs::create_dir(d).unwrap();
            std::fs::write(d.join("a.jpg"), b"").unwrap();
        }
        symlink(&out, pics.join("away")).unwrap();
        symlink(out.join("a.jpg"), pics.join("linked.jpg")).unwrap();
        symlink("nowhere", pics.join("broken.jpg")).unwrap();
        symlink(&pics, dir.join("door")).unwrap();
        let at = |p: PathBuf| really_there(&p, &pics);
        let real = pics.canonicalize().unwrap();
        for name in ["a.jpg", "linked.jpg", "broken.jpg"] {
            assert_eq!(at(pics.join(name)), Ok(real.join(name)));
        }
        assert_eq!(at(pics.join("away/a.jpg")), Err(No::Elsewhere));
        assert_eq!(at(pics.join("none.jpg")), Err(No::Gone));
        assert_eq!(at(pics.join("none/a.jpg")), Err(No::Gone));
        // the named folder is a link itself
        let door = dir.join("door");
        assert_eq!(
            really_there(&door.join("a.jpg"), &door),
            Ok(real.join("a.jpg")),
            "the place that was looked at"
        );
    }

    #[test]
    fn nothing_is_asked_of_a_disk_before_the_folders_are_named() {
        let l = "blik://show?path=/nowhere/at/all.jpg";
        let mut links = Links::default();
        assert_eq!(follow(l, &links), Err(No::Off));
        links.folders = folders(&["/somewhere"]);
        assert_eq!(follow(l, &links), Err(No::Elsewhere));
        assert_eq!(follow("blik://what", &links), Err(No::Unknown));
        links.folders = folders(&["/nowhere"]);
        let gone = if cfg!(windows) {
            No::Elsewhere
        } else {
            No::Gone
        };
        assert_eq!(follow(l, &links), Err(gone));
        assert_eq!(No::Unknown.words(), None);
    }

    /// The owner's notice daemon cut the first texts off (H-212): what a box of 300 by 100 pixels holds.
    #[test]
    fn a_notice_fits_into_a_small_box() {
        let lines = |text: &str| {
            text.split(' ').fold((1, 0), |(n, at), word| match at {
                0 => (n, word.len()),
                at if at + 1 + word.len() <= 27 => (n, at + 1 + word.len()),
                _ => (n + 1, word.len()),
            })
        };
        let failed = No::Failed(String::new());
        for no in [
            No::Unknown,
            No::Off,
            No::Elsewhere,
            No::Gone,
            No::NoAnswer,
            failed,
            No::Config,
        ] {
            assert!(lines(TITLE).0 + lines(no.notice()).0 <= 4, "{no:?}");
        }
        // the first text had seven
        assert!(lines(No::Off.words().unwrap()).0 > 4);
    }

    #[test]
    fn a_page_that_asks_again_and_again_gets_one_answer() {
        let dir = Scratch::new("link", "seldom");
        let long = Duration::from_secs(3600);
        let first = seldom_in(&dir, "x", long);
        assert!(first.is_some());
        assert!(
            seldom_in(&dir, "x", Duration::ZERO).is_none(),
            "one is at it"
        );
        // a program being started holds a copy of the file
        let copy = first.as_ref().unwrap().0.try_clone().unwrap();
        drop(first);
        assert!(
            seldom_in(&dir, "x", Duration::ZERO).is_some(),
            "the turn is over"
        );
        drop(copy);
        assert!(seldom_in(&dir, "x", long).is_none(), "too soon");
        assert!(seldom_in(&dir, "y", long).is_some(), "another kind");
        assert!(seldom_in(&dir, "x", Duration::ZERO).is_some());
        std::fs::write(dir.join("x.last"), "99999999999999").unwrap();
        assert!(
            seldom_in(&dir, "x", long).is_some(),
            "a clock that was set back"
        );
    }

    #[test]
    fn a_program_gets_the_name_as_a_word_of_its_own() {
        let fault =
            |p: &[&str]| program_fault(&p.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(fault(&[]), None);
        assert_eq!(fault(&["ds", "--reveal", "{path}"]), None);
        assert_eq!(fault(&["pcmanfm", "{folder}"]), None);
        assert!(fault(&["sh", "-c", "ls '{path}'"]).is_some());
        assert!(fault(&["sh", "-c", "ls '{path}'", "{path}"]).is_some());
        assert!(fault(&["sh", "-c", "{folder}"]).is_some());
        assert_eq!(fault(&["sh", "-c", "ls \"$1\"", "sh", "{folder}"]), None);
        assert!(fault(&["ds"]).is_some());
        assert!(fault(&["{path}"]).is_some());
        assert!(fault(&["", "{path}"]).is_some());
    }

    #[test]
    #[cfg(unix)]
    fn the_program_is_told_the_file_and_the_folder() {
        let dir = Scratch::new("link", "program");
        let (file, said) = (dir.join("a 'b, c.jpg"), dir.join("said"));
        let words = |last: &str| {
            let script = "printf '%s|' \"$@\" > \"$0\"";
            let said = said.to_str().unwrap();
            ["sh", "-c", script, said, PATH, FOLDER, last]
                .map(str::to_string)
                .to_vec()
        };
        assert_eq!(show(&file, &words("x")), Ok(()));
        let want = format!("{}|{}|x|", file.display(), dir.display());
        assert_eq!(std::fs::read_to_string(&said).unwrap(), want);
        let no = |argv: &[&str]| {
            show(
                &file,
                &argv.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            )
        };
        assert!(no(&["blik-no-such-program", PATH]).is_err());
        assert!(no(&["false", PATH]).is_err());
    }

    #[test]
    #[cfg(all(unix, not(target_os = "macos")))]
    fn an_address_holds_no_sign_that_a_tool_reads() {
        assert_eq!(
            uri(Path::new("/a b/x,y'z\"$.jpg")),
            "file:///a%20b/x%2Cy%27z%22%24.jpg"
        );
        assert_eq!(uri(Path::new("/\u{17e}~_-")), "file:///%C5%BE~_-");
    }
}
