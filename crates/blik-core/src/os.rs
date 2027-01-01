//! What Linux, Windows and macOS do differently, in one place (T-541, DESIGN 47). blik is written for Linux; its Windows
//! and macOS versions are ones to try. What a system cannot answer is said to be unknown here, never made up.

use std::ffi::{OsStr, OsString};
use std::fs::{File, Metadata, OpenOptions};
use std::path::{Path, PathBuf};

/// The user's home folder: `HOME`, on Windows `USERPROFILE`; when that is not set, what the system knows of the user.
pub fn home() -> Option<PathBuf> {
    #[allow(deprecated, reason = "it was, until Rust 1.87")]
    std::env::home_dir().filter(|h| !h.as_os_str().is_empty())
}

/// `~` and `~/...` as the config writes the home folder, on Windows `~\\...` too. None for any other path, and where nobody
/// knows a home folder.
pub fn below_home(path: &str, home: Option<PathBuf>) -> Option<PathBuf> {
    let rest = path.strip_prefix('~')?;
    if rest.is_empty() {
        return home;
    }
    let slash = |c| c == '/' || (cfg!(windows) && c == '\\');
    Some(home?.join(rest.strip_prefix(slash)?))
}

/// A field of a mount table with its octal escapes (`\\040` a space, `\\011` a tab, `\\012` a newline, `\\134` a backslash)
/// turned back into bytes: a disk's name need not be UTF-8.
#[cfg(any(not(target_os = "macos"), test))]
pub fn mount_field(raw: &[u8]) -> PathBuf {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let octal = raw
            .get(i + 1..i + 4)
            .filter(|d| d.iter().all(|c| (b'0'..=b'7').contains(c)));
        match (raw[i], octal) {
            (b'\\', Some(d)) => {
                let value = d
                    .iter()
                    .fold(0u8, |v, c| v.wrapping_mul(8).wrapping_add(c - b'0'));
                out.push(value);
                i += 4;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    name_of(out).map(PathBuf::from).unwrap_or_default()
}

/// A name's bytes. On Linux a name is any bytes; on Windows this is its UTF-8, half a surrogate pair included.
pub fn bytes(name: &OsStr) -> &[u8] {
    name.as_encoded_bytes()
}

/// A name from bytes somebody wrote (a list of paths, a mount table). On Windows bytes that are no UTF-8 name nothing.
#[cfg(unix)]
pub fn name_of(bytes: Vec<u8>) -> Option<OsString> {
    Some(std::os::unix::ffi::OsStringExt::from_vec(bytes))
}

/// A name from bytes somebody wrote (a list of paths, a mount table). On Windows bytes that are no UTF-8 name nothing.
#[cfg(windows)]
pub fn name_of(bytes: Vec<u8>) -> Option<OsString> {
    String::from_utf8(bytes).ok().map(OsString::from)
}

/// Whether a folder keeps this entry out of sight: its name starts with a dot.
#[cfg(unix)]
pub fn hidden(_entry: &std::fs::DirEntry, name: &str) -> bool {
    name.starts_with('.')
}

/// Whether a folder keeps this entry out of sight: its attribute says so, or its name starts with a dot.
#[cfg(windows)]
pub fn hidden(entry: &std::fs::DirEntry, name: &str) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    name.starts_with('.')
        || entry
            .metadata()
            .is_ok_and(|m| m.file_attributes() & HIDDEN != 0)
}

/// Whether two looks at a file saw the same one.
#[cfg(unix)]
pub fn same_file(a: &Metadata, b: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.ino() == b.ino() && a.dev() == b.dev()
}

/// Whether two looks at a file saw the same one. Windows gives a file's number only through its handle, so this
/// compares its birth and its size; a file written between the two looks counts as another one.
#[cfg(windows)]
pub fn same_file(a: &Metadata, b: &Metadata) -> bool {
    a.len() == b.len() && a.created().is_ok_and(|t| b.created().is_ok_and(|u| t == u))
}

/// Whether what lies at `path` itself is still the file that `was` tells of, and unchanged since: asked right before it is
/// deleted because its content is somewhere else by now (T-643). On Unix the time of the last change of any kind counts too,
/// for a program can set the other one back. Between this and the deletion a moment stays, which no system closes for a name.
pub fn unchanged(path: &Path, was: &Metadata) -> bool {
    path.symlink_metadata()
        .is_ok_and(|now| same_file(&now, was) && untouched(&now, was))
}

/// [`unchanged`] for a file that was not held open since: a folder mounted over ssh gets its numbers from the mount, which
/// may give a file another one later, so it is not asked for that. Another file has another time of its last change, except
/// where there is none (T-644, T-645).
pub fn left_alone(path: &Path, was: &Metadata) -> bool {
    path.symlink_metadata()
        .is_ok_and(|now| untouched(&now, was))
}

fn untouched(now: &Metadata, was: &Metadata) -> bool {
    #[cfg(unix)]
    let quiet = {
        use std::os::unix::fs::MetadataExt;
        let written = (now.mtime(), now.mtime_nsec());
        let changed = |m: &Metadata| (m.ctime(), m.ctime_nsec());
        no_change_since(written, changed(now), changed(was))
    };
    #[cfg(windows)]
    let quiet = true;
    now.is_file() && now.len() == was.len() && now.modified().ok() == was.modified().ok() && quiet
}

/// Whether a file that was `written` at the same time as before had no other change either: `changed` and `before` are the times
/// of its last change of any kind. A camera's card and a folder mounted over ssh keep one time and give it for both, the card
/// only once the system has read the file anew. Elsewhere a program that sets the time of writing back leaves the two apart.
#[cfg(unix)]
fn no_change_since(written: (i64, i64), changed: (i64, i64), before: (i64, i64)) -> bool {
    changed == before || changed == written
}

/// A new file only its user can read. On Windows the folder decides, and the user's own are closed to others.
pub fn private(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(options, 0o600);
    options
}

/// The new file `to`, made out of the files `from`: nobody may read it who may not read all of them, and no more than any
/// new file of this user (T-570, D-468). A source that is gone or a URL counts as open to all. On Windows the folder decides.
pub fn create_like(to: &Path, from: &[impl AsRef<Path>]) -> std::io::Result<File> {
    let mut open = OpenOptions::new();
    open.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
        let group = group_in(to.parent());
        let file = open.mode(rights_of(from, group)).open(to)?;
        // a filesystem may have its own way to give a group; nothing stands in the file yet
        let given = file.metadata()?;
        let rights = given.mode() & rights_of(from, Some(given.gid()));
        if given.mode() & 0o777 != rights {
            // one without rights of its own refuses, and its mount decides as the folder does on Windows
            if let Err(e) = file.set_permissions(std::fs::Permissions::from_mode(rights)) {
                eprintln!("blik: {}: open to whom its disk says: {e}", to.display());
            }
        }
        Ok(file)
    }
    #[cfg(windows)]
    {
        let _: &[_] = from;
        open.open(to)
    }
}

/// The group a new file in `dir` gets: the folder's where its setgid bit says so, on macOS always; else the user's own.
#[cfg(unix)]
fn group_in(dir: Option<&Path>) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    let dir = dir.map(|d| {
        if d.as_os_str().is_empty() {
            Path::new(".")
        } else {
            d
        }
    });
    let folder = dir.and_then(|d| std::fs::metadata(d).ok());
    let given = |m: &Metadata| cfg!(target_os = "macos") || m.mode() & 0o2000 != 0;
    let its_own = folder.filter(given).map(|m| m.gid());
    // SAFETY: getegid has no preconditions and cannot fail
    its_own.or_else(|| Some(unsafe { libc::getegid() }))
}

/// The rights all of `from` give a file of `group`, without the bits that make a file a program; its user may always write
/// to a new file.
#[cfg(unix)]
fn rights_of(from: &[impl AsRef<Path>], group: Option<u32>) -> u32 {
    let looks = from.iter().filter_map(|p| std::fs::metadata(p).ok());
    looks.fold(0o666, |all, m| all & rights_in(&m, group)) | 0o600
}

/// The rights of the file `of` is about as they are for a file of `group`. In another group than its own the members were
/// the others there, and its own members are the others here: both keep what both had (T-580).
#[cfg(unix)]
fn rights_in(of: &Metadata, group: Option<u32>) -> u32 {
    use std::os::unix::fs::MetadataExt;
    let mode = of.mode() & 0o777;
    if group == Some(of.gid()) {
        return mode;
    }
    let both = mode >> 3 & mode & 0o7;
    mode & 0o700 | both << 3 | both
}

/// A program blik asks something or lets write a file, by its name. blik on Windows has no terminal, so Windows would
/// open one, a black window, for every such program (D-514).
pub fn tool(program: impl AsRef<OsStr>) -> std::process::Command {
    #[cfg_attr(
        not(windows),
        expect(unused_mut, reason = "only Windows needs more said")
    )]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// The end of a line that says `program` is missing: what to do about it.
pub fn install(package: &str) -> String {
    match cfg!(windows) {
        true => format!("install {package} and put its folder on the PATH"),
        false => format!("install {package}"),
    }
}

/// What the program `cmd` writes into `dir` gets the rights [`create_like`] gives.
pub fn writes_like(cmd: &mut std::process::Command, from: &Path, dir: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let not = !rights_of(&[from], group_in(Some(dir))) & 0o777;
        // SAFETY: only umask runs between fork and exec, which is safe there and cannot fail
        unsafe {
            cmd.pre_exec(move || {
                let own = libc::umask(0o777);
                libc::umask(own | not as libc::mode_t);
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    let _ = (cmd, from, dir);
}

/// `to`, a copy of the file `of` is about, gets its rights as they are in the copy's group; the bits that run a program as
/// somebody else stay behind.
pub fn give_rights(of: &Metadata, to: &File) -> std::io::Result<()> {
    #[cfg(unix)]
    let rights = {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        std::fs::Permissions::from_mode(rights_in(of, Some(to.metadata()?.gid())))
    };
    #[cfg(windows)]
    let rights = of.permissions();
    to.set_permissions(rights)
}

/// Puts `text` in the place of `file`, one of blik's own (where you were, what you undo): whole or not at all, and read by
/// nobody else, its folder neither.
pub fn replace_private(file: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        private_dir(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    put_private(file, text)
}

/// A name for a new file beside `file`: it may stand in a folder where others write, so never a file that is there, nor a
/// name they can make first (T-580).
fn beside(file: &Path) -> PathBuf {
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{:016x}.tmp", unguessable()));
    file.with_file_name(name)
}

/// Puts `text` in the place of `file`, one of the user's own: whole or not at all, with the rights the file has. `still` is
/// asked right before, whether the file is what `text` was made from; `false` when it is not, and nothing is changed.
pub fn replace_own(file: &Path, text: &str, still: impl FnOnce() -> bool) -> std::io::Result<bool> {
    use std::io::Write;
    // one its user closed against writing stays, though its folder would let another take its place
    let was = never_waits(OpenOptions::new().append(true))
        .open(file)?
        .metadata()?;
    let tmp = beside(file);
    let mut to = create_like(&tmp, &[file])?;
    let done = give_rights(&was, &to)
        .and_then(|()| to.write_all(text.as_bytes()))
        .and_then(|()| sync(&to))
        .and_then(|()| {
            let go = still();
            if go {
                std::fs::rename(&tmp, file)?;
            }
            Ok(go)
        });
    if !matches!(done, Ok(true)) {
        crate::besteffort::remove_file(&tmp);
    }
    done
}

fn put_private(file: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    let tmp = beside(file);
    let mut open = OpenOptions::new();
    let mut f = private(open.write(true).create_new(true))
        .open(&tmp)
        .map_err(|e| format!("write {}: {e}", tmp.display()))?;
    let written = f
        .write_all(text.as_bytes())
        .map_err(|e| format!("write {}: {e}", tmp.display()))
        .and_then(|()| {
            std::fs::rename(&tmp, file).map_err(|e| format!("rename to {}: {e}", file.display()))
        });
    if written.is_err() {
        crate::besteffort::remove_file(&tmp);
    }
    written
}

/// A number no other program can tell beforehand: std's hash keys come from the system's own source of them.
fn unguessable() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::hash::RandomState::new().build_hasher().finish()
}

/// Opening never waits: a FIFO named like a picture's sidecar would. Windows keeps its pipes out of folders.
pub fn never_waits(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(options, libc::O_NONBLOCK);
    options
}

/// The most a file of text (a list, a sidecar, a menu entry) may hold.
const TEXT_MOST: u64 = 64 << 20;

/// Opens the regular file `path` names, a link followed, and never waits for it. Every file of a folder blik shows is read
/// through here (T-569, D-467): a FIFO named like a picture would hold its reader for good, a device never ends.
pub fn open_file(path: &Path) -> std::io::Result<File> {
    open_regular(path).map(|(file, _)| file)
}

/// [`open_file`], and what the system says of the file that was opened: a look at its name afterwards may meet another one.
pub(crate) fn open_regular(path: &Path) -> std::io::Result<(File, Metadata)> {
    let opened = never_waits(OpenOptions::new().read(true)).open(path);
    let file = match opened {
        // another program (a Samba server) holds a lease on it and gives it up when asked: this wait ends
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && path.is_file() => {
            OpenOptions::new().read(true).open(path)?
        }
        other => other?,
    };
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    Ok((file, meta))
}

/// [`open_file`] of the file that lies at `path` itself: a link there is an error ([`is_link`]). A look before would be too
/// early, for the name can be given to a link until the file is opened.
#[cfg(unix)]
pub fn open_no_link(path: &Path) -> std::io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut open = OpenOptions::new();
    open.read(true);
    let file = match open
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)
    {
        // as in `open_regular`
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && path.is_file() => {
            open.custom_flags(libc::O_NOFOLLOW).open(path)?
        }
        other => other?,
    };
    match file.metadata()?.is_file() {
        true => Ok(file),
        false => Err(std::io::Error::other("not a regular file")),
    }
}

/// [`open_file`] of the file that lies at `path` itself: a link there is an error ([`is_link`]). A file that a cloud keeps has
/// such a mark as a link has, and only the usual way brings it here: then both have to be the same one.
#[cfg(windows)]
pub fn open_no_link(path: &Path) -> std::io::Result<File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const REPARSE_POINT: u32 = 0x400;
    let mut open = OpenOptions::new();
    let itself = open
        .read(true)
        .custom_flags(OPEN_REPARSE_POINT)
        .open(path)?;
    let meta = itself.metadata()?;
    if meta.is_symlink() {
        return Err(std::io::Error::other(LINK));
    }
    if meta.file_attributes() & REPARSE_POINT == 0 {
        return match meta.is_file() {
            true => Ok(itself),
            false => Err(std::io::Error::other("not a regular file")),
        };
    }
    let (file, seen) = open_regular(path)?;
    match same_file(&meta, &seen) {
        true => Ok(file),
        false => Err(std::io::Error::other(LINK)),
    }
}

#[cfg(windows)]
const LINK: &str = "a link, and not followed";

/// Whether [`open_no_link`] met a link.
pub fn is_link(e: &std::io::Error) -> bool {
    #[cfg(unix)]
    return e.raw_os_error() == Some(libc::ELOOP);
    #[cfg(windows)]
    return e.get_ref().is_some_and(|e| e.to_string() == LINK);
}

/// The whole of a regular file of at most `most` bytes ([`open_file`]).
pub fn read_most(path: &Path, most: u64) -> std::io::Result<Vec<u8>> {
    let (file, meta) = open_regular(path)?;
    read_within(file, meta.len(), most)
}

/// [`read_most`] of a file that said it was `len` bytes long.
fn read_within(file: impl std::io::Read, len: u64, most: u64) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let over = || std::io::Error::other(format!("over {}", crate::units::bytes(most)));
    if len > most {
        return Err(over());
    }
    let mut bytes = Vec::new();
    // the room asked for once; a file that grows meanwhile is read to one byte over the limit (T-579)
    bytes.try_reserve_exact(usize::try_from(len).map_err(|_| over())?)?;
    file.take(most.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > most {
        return Err(over());
    }
    Ok(bytes)
}

/// A picture's file, at most as large as a picture may be in memory (`[perf] decode_max_mb`).
pub fn read_file(path: &Path) -> std::io::Result<Vec<u8>> {
    read_most(path, picture_most())
}

/// [`read_file`] of one that is open already and said it was `len` bytes long.
pub(crate) fn read_opened(file: &File, len: u64) -> std::io::Result<Vec<u8>> {
    read_within(file, len, picture_most())
}

fn picture_most() -> u64 {
    (crate::decode::max_mb() as u64) << 20
}

/// A file of UTF-8 text.
pub fn read_text(path: &Path) -> std::io::Result<String> {
    text_of(read_most(path, TEXT_MOST)?)
}

fn text_of(bytes: Vec<u8>) -> std::io::Result<String> {
    String::from_utf8(bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// [`read_text`] of a list named on the command line. `/dev/stdin`, and `/dev/fd/N`, which a shell writes for `<(command)`,
/// are what the user connected to blik: a pipe there is read to its end, and blik waits for it.
pub fn read_text_given(path: &Path) -> std::io::Result<String> {
    let name = path.to_str().unwrap_or_default();
    let number = ["/dev/fd/", "/proc/self/fd/"]
        .iter()
        .find_map(|d| name.strip_prefix(d));
    let connected = name == "/dev/stdin"
        || number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if !cfg!(unix) || !connected {
        return read_text(path);
    }
    text_of(read_within(File::open(path)?, 0, TEXT_MOST)?)
}

/// Whether another file system is mounted on the folder `dir` (T-583). The kernel says it from what it holds in memory: a
/// server that does not answer is not asked. One before 5.8 never says so. On Windows such a folder is a link.
#[cfg(target_os = "linux")]
pub fn is_mount(dir: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(name) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return false;
    };
    let how = libc::AT_SYMLINK_NOFOLLOW | libc::AT_NO_AUTOMOUNT | libc::AT_STATX_DONT_SYNC;
    // SAFETY: a struct of plain numbers, for which zeros are a value
    let mut got: libc::statx = unsafe { std::mem::zeroed() };
    // SAFETY: a live C string and a live struct, which the call fills
    let rc = unsafe { libc::statx(libc::AT_FDCWD, name.as_ptr(), how, 0, &mut got) };
    rc == 0 && got.stx_attributes & libc::STATX_ATTR_MOUNT_ROOT as u64 != 0
}

/// Whether another file system is mounted on the folder `dir`, by the system's own table: no server is asked.
#[cfg(target_os = "macos")]
pub fn is_mount(dir: &Path) -> bool {
    mounts().iter().any(|m| m == dir)
}

#[cfg(windows)]
pub fn is_mount(_dir: &Path) -> bool {
    false
}

/// The folders that something is mounted on, from what the system holds in memory: a server that is gone is not asked.
#[cfg(target_os = "macos")]
pub fn mounts() -> Vec<PathBuf> {
    // SAFETY: with no buffer it only counts
    let n = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    // room for some that come meanwhile
    let mut all: Vec<libc::statfs> = Vec::with_capacity(usize::try_from(n).unwrap_or(0) + 8);
    let size = std::mem::size_of_val(all.spare_capacity_mut()) as libc::c_int;
    // SAFETY: a buffer of `size` bytes; it fills whole structs and says how many
    unsafe {
        let n = libc::getfsstat(all.as_mut_ptr(), size, libc::MNT_NOWAIT);
        all.set_len(usize::try_from(n).unwrap_or(0).min(all.capacity()));
    }
    let name = |m: &libc::statfs| {
        // SAFETY: the kernel ends the name with a NUL inside its field
        let c = unsafe { std::ffi::CStr::from_ptr(m.f_mntonname.as_ptr()) };
        name_of(c.to_bytes().to_vec()).map(PathBuf::from)
    };
    all.iter().filter_map(name).collect()
}

/// Whether `dir` lies on a disk of this Mac, not on a server or in a FUSE file system.
#[cfg(target_os = "macos")]
pub fn on_this_mac(dir: &Path) -> std::io::Result<bool> {
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::CString::new(dir.as_os_str().as_bytes())?;
    // SAFETY: a struct of plain numbers and letters, for which zeros are a value
    let mut got: libc::statfs = unsafe { std::mem::zeroed() };
    // SAFETY: a live C string and a live struct, which the call fills
    match unsafe { libc::statfs(name.as_ptr(), &mut got) } {
        0 => Ok(got.f_flags & libc::MNT_LOCAL as u32 != 0),
        _ => Err(std::io::Error::last_os_error()),
    }
}

/// The memory this process takes, in bytes, as macOS itself counts it (Activity Monitor's "Memory").
#[cfg(target_os = "macos")]
pub fn footprint() -> Option<u64> {
    // SAFETY: a struct of plain numbers, for which zeros are a value
    let mut got: libc::rusage_info_v0 = unsafe { std::mem::zeroed() };
    // SAFETY: getpid cannot fail; the struct is the one RUSAGE_INFO_V0 names, and the call fills it
    let rc = unsafe {
        libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V0, (&raw mut got).cast())
    };
    (rc == 0).then_some(got.ri_phys_footprint)
}

/// `File::sync_all`, which on macOS asks for more than some servers' disks can do: there what they can.
pub fn sync(file: &std::fs::File) -> std::io::Result<()> {
    let done = file.sync_all();
    #[cfg(target_os = "macos")]
    if let Err(e) = &done {
        use std::os::fd::AsRawFd;
        if matches!(e.raw_os_error(), Some(libc::ENOTSUP | libc::ENOTTY)) {
            // SAFETY: the descriptor of a live file
            return match unsafe { libc::fsync(file.as_raw_fd()) } {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            };
        }
    }
    done
}

/// The computer's memory in bytes.
#[cfg(target_os = "macos")]
pub fn memory() -> Option<u64> {
    let (mut bytes, mut len) = (0u64, size_of::<u64>());
    // SAFETY: a NUL-terminated name, and a number of `len` bytes that the call fills; nothing is set
    let rc = unsafe {
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&raw mut bytes).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    (rc == 0).then_some(bytes)
}

/// Whether a folder between `base` and `dir`, `dir` included, is a link. What blik puts below a folder it shows stays
/// there: a link in a stranger's folder may lead anywhere (T-569).
pub fn link_below(base: &Path, dir: &Path) -> bool {
    dir.ancestors()
        .take_while(|a| *a != base && a.starts_with(base))
        .any(Path::is_symlink)
}

/// Refuses a `dir` that a link below `base` leads to; `base` is the folder the user named, or the picture's own.
pub fn no_link(base: &Path, dir: &Path) -> Result<(), String> {
    if link_below(base, dir) {
        return Err(format!(
            "{} is a link, nothing goes through it",
            dir.display()
        ));
    }
    Ok(())
}

/// Make `dir`, whose name blik found or was given with the pictures, below `base`, and what is missing between them. A link
/// on the way is refused before anything is made, and looked for again when all of it is there (T-588).
pub fn make_below(base: &Path, dir: &Path) -> Result<(), String> {
    no_link(base, dir)?;
    std::fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    no_link(base, dir)
}

/// Where `dir` is once the links on the way are followed; what is missing of it stands as written. None when a link leads
/// nowhere.
pub fn real_place(dir: &Path) -> Option<PathBuf> {
    let there = dir.ancestors().find(|a| a.symlink_metadata().is_ok());
    let there = there.unwrap_or(Path::new(""));
    let real = match there.as_os_str().is_empty() {
        true => std::env::current_dir(),
        false => there.canonicalize(),
    };
    Some(real.ok()?.join(dir.strip_prefix(there).ok()?))
}

/// Does `take` with a file of `dir`, and says where that folder was before it (auditer 651d90c5): a link put there while the
/// file went would be noted as the place it came from.
pub(crate) fn noting<T>(dir: Option<&Path>, take: impl FnOnce() -> T) -> (Option<PathBuf>, T) {
    let was = dir.and_then(real_place);
    (was, take())
}

/// Refuses a `dir` that is another folder now than `was`, which [`real_place`] gave when something was taken out of it. With
/// no place noted nobody can tell, so that is refused too.
pub fn still_at(dir: &Path, was: Option<&Path>) -> Result<(), String> {
    let why = match was {
        Some(was) if real_place(dir).as_deref() == Some(was) => return Ok(()),
        Some(_) => "leads to another folder now",
        None => "is a folder whose place nobody noted",
    };
    Err(format!("{} {why} - left as is", dir.display()))
}

/// Make `dir` and what is missing above it, for its user alone (Windows: as [`private`]).
pub fn private_dir(dir: &Path) -> std::io::Result<()> {
    let mut make = std::fs::DirBuilder::new();
    make.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.create(dir)
}

/// Overwrites `secret` in this process's command line, which `ps` shows to every user of the computer. For its first
/// moment it stands there; what starts blik can hand it over the socket instead.
#[cfg(target_os = "linux")]
pub fn hide_argument(secret: &str) {
    let place = || {
        let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
        // the program's name stands in brackets and may hold blanks; the two addresses are fields 48 and 49
        let (_, rest) = stat.rsplit_once(')')?;
        let mut fields = rest.split_whitespace().skip(45);
        let (start, end): (usize, usize) =
            (fields.next()?.parse().ok()?, fields.next()?.parse().ok()?);
        (start != 0 && !secret.is_empty()).then_some((start, end.checked_sub(start)?))
    };
    let Some((start, len)) = place() else {
        return;
    };
    // SAFETY: the kernel names the bytes of this process's own arguments, writable memory that lives as long as the
    // process; std copies out of them only while `args_os` runs, and this thread is not in it
    let words = unsafe {
        std::slice::from_raw_parts_mut(std::ptr::with_exposed_provenance_mut::<u8>(start), len)
    };
    while let Some(at) = memchr::memmem::find(words, secret.as_bytes()) {
        words[at..at + secret.len()].fill(b'*');
        if secret.bytes().all(|b| b == b'*') {
            return;
        }
    }
}

/// Elsewhere only the user's own programs read it.
#[cfg(not(target_os = "linux"))]
pub fn hide_argument(_secret: &str) {}

/// An empty log at `path` that nobody else reads, for libmpv to write into; its own would be open to all. A link, a pipe
/// or a device that the user named stays what it is.
pub fn private_log(path: &Path) -> Result<(), String> {
    match path.symlink_metadata() {
        Ok(m) if !m.is_file() => Ok(()),
        _ => put_private(path, ""),
    }
}

/// A folder that was not there before, its user's alone: in a place where others can write, one that is there is theirs.
pub fn new_private_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut make = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.create(dir)
}

/// blik's folder for what lives no longer than the session: `$XDG_RUNTIME_DIR/blik`, else one of its own among the
/// temporary files. Nobody else may write there; one that is not this user's alone is an error.
pub fn run_dir() -> std::io::Result<PathBuf> {
    run_dir_below(std::env::var_os("XDG_RUNTIME_DIR"))
}

/// [`run_dir`] for what `$XDG_RUNTIME_DIR` says.
pub fn run_dir_below(run: Option<std::ffi::OsString>) -> std::io::Result<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // SAFETY: geteuid has no preconditions and cannot fail
        let user = unsafe { libc::geteuid() };
        let dir = match run.filter(|v| !v.is_empty()) {
            Some(run) => PathBuf::from(run).join("blik"),
            None => std::env::temp_dir().join(format!("blik-{user}")),
        };
        private_dir(&dir)?;
        let held = std::fs::symlink_metadata(&dir)?;
        if !held.is_dir() || held.uid() != user || held.mode() & 0o022 != 0 {
            let why = format!("{} is not this user's alone", dir.display());
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                why,
            ));
        }
        Ok(dir)
    }
    #[cfg(windows)]
    {
        drop(run);
        let dir = std::env::temp_dir().join("blik");
        private_dir(&dir)?;
        Ok(dir)
    }
}

/// Whether a name that a list in `folder` holds leads to another computer or to a device. Windows logs in at
/// `\\\\server` as soon as anything asks about a file there; the list's own server knows the user already.
pub fn elsewhere(name: &OsStr, folder: &Path) -> bool {
    cfg!(windows) && leads_elsewhere(&name.to_string_lossy(), &folder.to_string_lossy())
}

/// [`elsewhere`] by Windows' rules, which are the same text everywhere.
pub(crate) fn leads_elsewhere(name: &str, folder: &str) -> bool {
    let server = |path: &str| {
        let path = path.replace('/', "\\");
        // `\??\UNC\server` is `\\?\UNC\server` as the system itself writes it
        let rest = path
            .strip_prefix("\\\\")
            .or_else(|| path.strip_prefix("\\?").filter(|r| r.starts_with("?\\")))?;
        Some(rest.split('\\').next()?.to_ascii_lowercase())
    };
    if let Some(s) = server(name) {
        return matches!(s.as_str(), "?" | "." | "") || server(folder) != Some(s);
    }
    // `C:\` is a drive; any other colon is a stream of a file, or a folder only that drive knows
    let of_a_drive = |letter: &str, rest: &str| {
        letter.len() == 1
            && letter.starts_with(|c: char| c.is_ascii_alphabetic())
            && rest.starts_with(['\\', '/'])
    };
    let rest = match name.split_once(':') {
        Some((letter, rest)) if of_a_drive(letter, rest) => rest,
        Some(_) => return true,
        None => name,
    };
    rest.contains(':')
        || rest.split(['\\', '/']).any(|part| {
            let stem = part.split('.').next().unwrap_or_default().trim_end();
            let stem = stem.to_ascii_uppercase();
            let port = |of: &str| {
                let n = stem.strip_prefix(of);
                n.is_some_and(|n| n.chars().count() == 1 && !n.starts_with(char::is_alphabetic))
            };
            matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            ) || port("COM")
                || port("LPT")
        })
}

/// The computer's drives as folders (`C:\\`), read from the system's table; none is looked at, since a network drive
/// whose server is gone would hold the caller. Linux has one root and no drives.
#[cfg(windows)]
pub fn drives() -> Vec<PathBuf> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLogicalDrives() -> u32;
    }
    // SAFETY: GetLogicalDrives takes nothing and returns a bit per letter, 0 on an error
    let bits = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| bits & (1 << i) != 0)
        .map(|i| PathBuf::from(format!("{}:\\", char::from(b'A' + i))))
        .collect()
}

/// Text goes to the terminal blik was started from. A Windows program without a terminal window of its own is not
/// connected to one; started by a double click there is none, and the text goes nowhere ([`end_start`] minds that).
#[cfg(windows)]
pub fn join_terminal() {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process: u32) -> i32;
    }
    const PARENT: u32 = u32::MAX;
    // SAFETY: AttachConsole takes a number; a failure means there is no terminal to join and changes nothing
    let joined = unsafe { AttachConsole(PARENT) } != 0;
    HAS_TERMINAL.store(joined, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(windows)]
static HAS_TERMINAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Ends a start that cannot go on, before blik has a window: the reason goes to the terminal, and on Windows, when there is
/// none (a double click), into a small window.
pub fn end_start(why: &str, code: i32) -> ! {
    eprint_text!("blik: {why}");
    #[cfg(windows)]
    if !HAS_TERMINAL.load(std::sync::atomic::Ordering::Relaxed) {
        say_in_window(why);
    }
    std::process::exit(code)
}

/// A small window with `text`, for a start that fails before blik has one: a double click has no terminal to read.
#[cfg(windows)]
pub fn say_in_window(text: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            owner: *mut core::ffi::c_void,
            text: *const u16,
            title: *const u16,
            kind: u32,
        ) -> i32;
    }
    const ERROR_ICON: u32 = 0x10;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("blik"));
    // SAFETY: both texts end in a zero and live through the call; no owner window is allowed
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            ERROR_ICON,
        )
    };
}

/// Windows' own question which program shall open `path`. Through `rundll32`, as the Explorer of old did it: the verb
/// `openas` is refused by the Windows 11 blik is tested on, and `SHOpenWithDialog` waits until the question is answered.
#[cfg(windows)]
pub fn ask_for_program(path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let root = std::env::var_os("SystemRoot").ok_or("Windows does not say where it is")?;
    let mut line = std::ffi::OsString::from("shell32.dll,OpenAs_RunDLL ");
    line.push(path);
    // the name as it is, without quotes: all that follows the comma's word is taken for it, blanks too
    tool(Path::new(&root).join("System32").join("rundll32.exe"))
        .raw_arg(line)
        .spawn()
        .map(drop)
        .map_err(|e| format!("Windows does not ask: {e}"))
}

/// Opens `path` as a double click in the Explorer does: with the program that belongs to its kind; where there is none,
/// Windows asks.
#[cfg(windows)]
pub fn open_by_kind(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    type H = *mut core::ffi::c_void;
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            owner: H,
            verb: *const u16,
            file: *const u16,
            args: *const u16,
            folder: *const u16,
            show: i32,
        ) -> H;
    }
    const SHOW_NORMAL: i32 = 1;
    let wide = |s: &OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, file) = (wide(OsStr::new("open")), wide(path.as_os_str()));
    let none = std::ptr::null();
    // SAFETY: both texts end in a zero and live through the call; no owner, no arguments and no folder are allowed
    let said = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            none,
            none,
            SHOW_NORMAL,
        )
    } as usize;
    // over 32 is a success; the rest are the few errors shellapi.h names
    match said {
        33.. => Ok(()),
        2 | 3 => Err("Windows does not find the file".into()),
        5 => Err("Windows denies it".into()),
        31 => ask_for_program(path), // no program belongs to this kind of file
        n => Err(format!("Windows says error {n}")),
    }
}

/// What OpenGL this PC has, as its driver says it (`4.6.0 - Build 31.0.101.2115`), asked in a window nobody sees. Videos
/// play through it (T-543); without a driver of its own Windows answers with 1.1, which draws nothing of blik's.
#[cfg(windows)]
pub fn opengl_version() -> Option<String> {
    use core::ffi::{c_char, c_void, CStr};
    type H = *mut c_void;
    /// wingdi.h's PIXELFORMATDESCRIPTOR.
    #[repr(C)]
    #[derive(Default)]
    struct Pixels {
        size: u16,
        version: u16,
        flags: u32,
        kind: u8,
        colour_bits: u8,
        rest: [u8; 16],
        layer: u8,
        reserved: u8,
        masks: [u32; 3],
    }
    const { assert!(size_of::<Pixels>() == 40) };
    #[link(name = "user32")]
    extern "system" {
        #[rustfmt::skip]
        fn CreateWindowExW(
            ex: u32,
            class: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: H,
            menu: H,
            instance: H,
            param: H,
        ) -> H;
        fn DestroyWindow(w: H) -> i32;
        fn GetDC(w: H) -> H;
        fn ReleaseDC(w: H, dc: H) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn ChoosePixelFormat(dc: H, p: *const Pixels) -> i32;
        fn SetPixelFormat(dc: H, format: i32, p: *const Pixels) -> i32;
    }
    #[link(name = "opengl32")]
    extern "system" {
        fn wglCreateContext(dc: H) -> H;
        fn wglMakeCurrent(dc: H, context: H) -> i32;
        fn wglDeleteContext(context: H) -> i32;
        fn glGetString(name: u32) -> *const c_char;
    }
    const DRAW_TO_WINDOW: u32 = 0x4;
    const OPENGL: u32 = 0x20;
    const DOUBLE_BUFFER: u32 = 0x1;
    const VERSION: u32 = 0x1f02;
    let pixels = Pixels {
        size: size_of::<Pixels>() as u16,
        version: 1,
        flags: DRAW_TO_WINDOW | OPENGL | DOUBLE_BUFFER,
        colour_bits: 32,
        ..Default::default()
    };
    let class: Vec<u16> = "STATIC".encode_utf16().chain([0]).collect();
    let no = std::ptr::null_mut();
    let mut version = None;
    // SAFETY: a window of a class Windows itself has, never shown; each handle is looked at before it is used, and given
    // back in the reverse order; the version text is the driver's, NUL-terminated, copied while its context is current
    unsafe {
        let w = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            1,
            1,
            no,
            no,
            no,
            no,
        );
        if w.is_null() {
            return None;
        }
        let dc = GetDC(w);
        let format = ChoosePixelFormat(dc, &pixels);
        if format != 0 && SetPixelFormat(dc, format, &pixels) != 0 {
            let gl = wglCreateContext(dc);
            if !gl.is_null() {
                if wglMakeCurrent(dc, gl) != 0 {
                    let text = glGetString(VERSION);
                    if !text.is_null() {
                        version = Some(CStr::from_ptr(text).to_string_lossy().into_owned());
                    }
                    wglMakeCurrent(no, no);
                }
                wglDeleteContext(gl);
            }
        }
        ReleaseDC(w, dc);
        DestroyWindow(w);
    }
    version
}

/// Keeps a new window out of sight for its first frames (T-556): Windows draws it white until blik's first picture is in it.
/// The desktop's own cloak does it: the window is there and drawn into, just not shown.
#[cfg(windows)]
pub struct Curtain {
    window: *mut core::ffi::c_void,
    frames: u8,
}

#[cfg(windows)]
impl Curtain {
    /// `window` is an HWND of this program.
    pub fn over(window: isize) -> Curtain {
        let c = Curtain {
            window: window as *mut core::ffi::c_void,
            frames: 4,
        };
        c.cloak(true);
        c
    }

    /// A frame was drawn; true once enough were, and the window may be seen.
    pub fn drawn(&mut self) -> bool {
        self.frames = self.frames.saturating_sub(1);
        self.frames == 0
    }

    fn cloak(&self, on: bool) {
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(
                window: *mut core::ffi::c_void,
                what: u32,
                value: *const i32,
                size: u32,
            ) -> i32;
        }
        const CLOAK: u32 = 13;
        let on = i32::from(on);
        // SAFETY: a number for a window and a live BOOL with its size; a window that is gone gives an error, which
        // leaves nothing to hide
        unsafe { DwmSetWindowAttribute(self.window, CLOAK, &on, 4) };
    }
}

#[cfg(windows)]
impl Drop for Curtain {
    fn drop(&mut self) {
        self.cloak(false);
    }
}

/// Whether an OpenGL of this version draws what blik needs: 3.0, for textures that can be drawn into.
pub fn opengl_is_enough(version: &str) -> bool {
    let major = version
        .split('.')
        .next()
        .and_then(|m| m.trim().parse::<u32>().ok());
    major.is_some_and(|m| m >= 3)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-645: on a card that keeps one time, a file that was read anew is the same file; where there are two, a time that was
    /// set back shows.
    #[cfg(unix)]
    #[test]
    fn a_time_of_writing_that_was_set_back_shows_where_the_disk_keeps_two() {
        let (written, copied, later) = ((100, 5), (200, 0), (300, 0));
        assert!(no_change_since(written, copied, copied));
        assert!(no_change_since(written, written, copied));
        assert!(!no_change_since(written, later, copied));
        assert!(!no_change_since(written, later, written));
    }

    #[test]
    fn a_file_that_grows_is_read_to_the_limit() {
        // auditer 5b5ff35c, f41e0e5e (T-579)
        let e = read_within(std::io::repeat(b'x'), 10, 1 << 20).unwrap_err();
        assert_eq!(e.to_string(), "over 1.0 MiB");
        assert_eq!(read_within(&[7u8; 9][..], 4, 9).unwrap(), [7; 9]);
        assert!(read_within(&[7u8; 9][..], 9, 8).is_err());
    }

    /// auditer 651d90c5 (T-591): the place was asked for after the file had gone.
    #[cfg(unix)]
    #[test]
    fn a_place_is_noted_before_the_file_goes() {
        let d = crate::testutil::Scratch::new("os", "noting");
        let (dir, aside, away) = (d.join("in"), d.join("aside"), d.join("away"));
        std::fs::create_dir(&dir).unwrap();
        std::fs::create_dir(&away).unwrap();
        let was = dir.canonicalize().unwrap();
        let (noted, done) = noting(Some(&dir), || {
            std::fs::rename(&dir, &aside).and_then(|()| std::os::unix::fs::symlink(&away, &dir))
        });
        done.unwrap();
        assert_eq!(noted, Some(was.clone()));
        assert!(still_at(&dir, Some(&was)).is_err());
    }

    /// T-570 (auditer kind 8): what is made of a private file is private; blik's own files always are.
    #[cfg(unix)]
    #[test]
    fn a_new_file_opens_no_more_than_what_it_is_made_of() {
        use crate::testutil::{file_with_mode, mode_of, Scratch};
        let d = Scratch::new("os", "rights");
        let (closed, open, group) = (d.join("closed"), d.join("open"), d.join("group"));
        file_with_mode(&closed, 0o600, b"x");
        file_with_mode(&open, 0o4777, b"x");
        file_with_mode(&group, 0o460, b"x");
        let mine = group_in(Some(&d));
        let rights = |of: &[&PathBuf]| rights_of(of, mine);
        assert_eq!(rights(&[&closed]), 0o600);
        assert_eq!(rights(&[&open]), 0o666, "neither a program nor setuid");
        assert_eq!(
            rights(&[&open, &group]),
            0o660,
            "all of them, and its user may write"
        );
        assert_eq!(rights(&[&open, &closed, &group]), 0o600);
        assert_eq!(rights(&[&d.join("gone")]), 0o666);
        // auditer 88438c8e, 485984b6 (T-580): the group's rights are the rights of that group alone
        let look = |p: &Path| std::fs::metadata(p).unwrap();
        let others = Some(u32::MAX);
        assert_eq!(rights_of(&[&group], others), 0o600);
        assert_eq!(rights_of(&[&open], others), 0o666);
        assert_eq!(rights_in(&look(&group), others), 0o400);
        file_with_mode(&d.join("shared"), 0o754, b"x");
        assert_eq!(rights_in(&look(&d.join("shared")), others), 0o744);
        // who was kept out by the group is one of the others now
        file_with_mode(&d.join("not-them"), 0o604, b"x");
        assert_eq!(rights_in(&look(&d.join("not-them")), others), 0o600);
        let copy = create_like(&d.join("copy"), &[&group]).unwrap();
        give_rights(&look(&group), &copy).unwrap();
        assert_eq!(mode_of(&d.join("copy")), 0o460, "the same group");
        assert!(create_like(&d.join("copy"), &[&group]).is_err());

        let mut touch = std::process::Command::new("touch");
        writes_like(&mut touch, &closed, &d);
        assert!(touch
            .arg(d.join("by-a-program"))
            .status()
            .unwrap()
            .success());
        assert_eq!(mode_of(&d.join("by-a-program")), 0o600);

        let state = d.join("state/blik/session.toml");
        replace_private(&state, "a").unwrap();
        replace_private(&state, "b").unwrap();
        assert_eq!(std::fs::read_to_string(&state).unwrap(), "b");
        assert_eq!(mode_of(&state), 0o600);
        assert_eq!(mode_of(state.parent().unwrap()), 0o700);
        assert_eq!(
            std::fs::read_dir(state.parent().unwrap()).unwrap().count(),
            1,
            "no leftover"
        );
        // a file of an older blik, open to all, is closed by the next write
        let old = d.join("state/blik/old.toml");
        file_with_mode(&old, 0o644, b"x");
        replace_private(&old, "y").unwrap();
        assert_eq!(mode_of(&old), 0o600);

        let bin = d.join("bin");
        new_private_dir(&bin).unwrap();
        assert!(
            new_private_dir(&bin).is_err(),
            "one that is there is somebody's"
        );
    }

    /// auditer f31b58ae: a login on the command line stood in `ps` for all as long as blik ran.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_hidden_argument_is_gone_from_the_command_line() {
        const SECRET: &str = "Bearer-s3cret";
        let line = || std::fs::read_to_string("/proc/self/cmdline").unwrap();
        if std::env::var_os("BLIK_TEST_HIDE").is_some() {
            assert_eq!(line().matches(SECRET).count(), 2);
            hide_argument(SECRET);
            hide_argument("not there");
            hide_argument("");
            assert!(!line().contains(SECRET));
            assert!(line().contains("a_hidden_argument"), "the others stay");
            assert_eq!(
                std::env::args()
                    .filter(|a| *a == "*".repeat(SECRET.len()))
                    .count(),
                1
            );
            return;
        }
        // this test again in a process of its own; libtest takes the words as further names of tests
        let mut again = std::process::Command::new(std::env::current_exe().unwrap());
        again.args(["a_hidden_argument_is_gone", SECRET, &format!("x={SECRET}")]);
        let out = again.env("BLIK_TEST_HIDE", "1").output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && said.contains("1 passed"), "{said}");
    }

    /// auditer b73087e1: libmpv's log was open to all.
    #[cfg(unix)]
    #[test]
    fn a_log_is_its_users_alone() {
        use crate::testutil::{fifo, file_with_mode, mode_of, Scratch};
        let d = Scratch::new("os", "log");
        let (new, old, pipe) = (d.join("new.log"), d.join("old.log"), d.join("pipe"));
        file_with_mode(&old, 0o644, b"the last run");
        for log in [&new, &old] {
            private_log(log).unwrap();
            assert_eq!(
                (mode_of(log), std::fs::metadata(log).unwrap().len()),
                (0o600, 0)
            );
        }
        fifo(&pipe);
        private_log(&pipe).unwrap();
        assert!(
            !pipe.symlink_metadata().unwrap().is_file(),
            "what the user made stays"
        );
        assert!(private_log(&d.join("no/such/folder.log")).is_err());
        // auditer c19a3bb5 (T-580): the name blik writes under first was known to all
        let guessed = d.join(format!("new.log.{}.tmp", std::process::id()));
        file_with_mode(&guessed, 0o666, b"not blik's");
        private_log(&new).unwrap();
        assert_eq!(std::fs::read(&guessed).unwrap(), b"not blik's");
        assert_ne!(unguessable(), unguessable());
    }

    #[test]
    fn a_name_from_a_list_leads_nowhere_else() {
        let here = "C:\\Videos";
        for name in [
            "a.mp4",
            "..\\b\\c.mp4",
            "D:\\x\\y.mp4",
            "D:/x.mp4",
            "\\x.mp4",
            "console.mp4",
            "com.mp4",
            "company\\a",
        ] {
            assert!(!leads_elsewhere(name, here), "{name}");
        }
        for name in [
            "\\\\evil\\share\\a.mp4",
            "//evil/share/a.mp4",
            "\\\\?\\UNC\\evil\\a",
            "\\??\\UNC\\evil\\a",
            "/??/C:/a.mp4",
            "\\\\.\\pipe\\x",
            "\\\\",
            "NUL",
            "con.mp4",
            "a\\COM1.txt",
            "lpt9",
            "D:x.mp4",
            "a.mp4:b",
            "C:\\a:b",
        ] {
            assert!(leads_elsewhere(name, here), "{name}");
        }
        assert!(!leads_elsewhere("\\\\NAS\\v\\a.mp4", "\\\\nas\\lists"));
        assert!(leads_elsewhere("\\\\evil\\v\\a.mp4", "\\\\nas\\lists"));
    }

    #[test]
    fn a_file_is_itself_and_no_other() {
        let d = crate::testutil::Scratch::new("os-t", "same");
        std::fs::write(d.join("a"), b"one").unwrap();
        std::fs::write(d.join("b"), b"another").unwrap();
        let look = |n: &str| std::fs::metadata(d.join(n)).unwrap();
        assert!(same_file(&look("a"), &look("a")));
        assert!(!same_file(&look("a"), &look("b")));
    }

    #[test]
    fn windows_own_opengl_is_not_enough() {
        assert!(opengl_is_enough("4.6.0 - Build 31.0.101.2115"));
        assert!(opengl_is_enough("3.0"));
        assert!(!opengl_is_enough("1.1.0"));
        assert!(!opengl_is_enough("2.1 Mesa 20.0"));
        assert!(!opengl_is_enough(""));
    }

    #[cfg(unix)]
    #[test]
    fn a_name_keeps_bytes_that_are_no_text() {
        let odd = vec![b'a', 0xff, b'z'];
        assert_eq!(bytes(&name_of(odd.clone()).unwrap()), odd);
    }

    #[cfg(unix)]
    #[test]
    fn a_private_file_and_folder_are_the_users_alone() {
        use std::os::unix::fs::PermissionsExt;
        let d = crate::testutil::Scratch::new("os-t", "private");
        let mode = |n: &str| std::fs::metadata(d.join(n)).unwrap().permissions().mode() & 0o777;
        private(OpenOptions::new().write(true).create_new(true))
            .open(d.join("f"))
            .unwrap();
        private_dir(&d.join("p/q")).unwrap();
        assert_eq!((mode("f"), mode("p"), mode("p/q")), (0o600, 0o700, 0o700));
    }

    /// auditer 523b1764 and 25 more: a FIFO held its reader for good, a device never ended.
    #[cfg(unix)]
    #[test]
    fn only_a_regular_file_is_read_and_nothing_is_waited_for() {
        let d = crate::testutil::Scratch::new("os-t", "open");
        std::fs::write(d.join("a.png"), b"12345").unwrap();
        crate::testutil::fifo(&d.join("pipe.png"));
        for (name, to) in [
            ("link.png", "a.png"),
            ("zero.png", "/dev/zero"),
            ("lp.png", "pipe.png"),
        ] {
            std::os::unix::fs::symlink(to, d.join(name)).unwrap();
        }
        assert_eq!(read_most(&d.join("a.png"), 5).unwrap(), b"12345");
        assert_eq!(read_file(&d.join("link.png")).unwrap(), b"12345");
        let over = read_most(&d.join("a.png"), 4).unwrap_err();
        assert!(over.to_string().contains("over 4"), "{over}");
        for name in ["pipe.png", "lp.png", "zero.png", "."] {
            let path = d.join(name);
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || tx.send(read_file(&path).map_err(|e| e.to_string())));
            let got = rx
                .recv_timeout(crate::testutil::PATIENCE)
                .expect("it waits");
            assert_eq!(got.unwrap_err(), "not a regular file", "{name}");
        }
        let gone = read_text(&d.join("gone")).unwrap_err();
        assert_eq!(gone.kind(), std::io::ErrorKind::NotFound);
        std::fs::write(d.join("odd"), [0xFF, 0xFE]).unwrap();
        let odd = read_text(&d.join("odd")).unwrap_err();
        assert_eq!(odd.kind(), std::io::ErrorKind::InvalidData);
    }

    /// auditer 93b7df5f (T-639): a pipe somebody left in a folder held blik before its window came.
    #[cfg(unix)]
    #[test]
    fn a_list_comes_from_a_file_or_from_what_the_user_connected() {
        use std::io::Write;
        use std::os::fd::AsRawFd;
        let d = crate::testutil::Scratch::new("os", "given");
        std::fs::write(d.join("list"), "a.jpg\n").unwrap();
        crate::testutil::fifo(&d.join("pipe"));
        assert_eq!(read_text_given(&d.join("list")).unwrap(), "a.jpg\n");
        let pipe = d.join("pipe");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(read_text_given(&pipe).map_err(|e| e.to_string())));
        let got = rx
            .recv_timeout(crate::testutil::PATIENCE)
            .expect("it waits");
        assert_eq!(got.unwrap_err(), "not a regular file");
        let (ours, mut theirs) = std::io::pipe().unwrap();
        theirs.write_all(b"b.jpg\n").unwrap();
        drop(theirs);
        let given = format!("/dev/fd/{}", ours.as_raw_fd());
        assert_eq!(read_text_given(Path::new(&given)).unwrap(), "b.jpg\n");
    }

    /// auditer 27647a4a (T-583): a mount was known only by the list from when the panel opened.
    #[cfg(unix)]
    #[test]
    fn a_mount_is_known_without_a_list() {
        let of_the_system = if cfg!(target_os = "macos") {
            "/dev"
        } else {
            "/proc"
        };
        assert!(is_mount(Path::new(of_the_system)));
        for no in ["/proc/self", "/no/such/folder", ""] {
            assert!(!is_mount(Path::new(no)), "{no}");
        }
        assert!(!is_mount(&crate::testutil::Scratch::new("os-t", "mount")));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_between_two_folders_is_seen() {
        let d = crate::testutil::Scratch::new("os-t", "below");
        std::fs::create_dir_all(d.join("real/in")).unwrap();
        std::os::unix::fs::symlink(d.join("real"), d.join("link")).unwrap();
        assert!(link_below(&d, &d.join("link/in")) && link_below(&d, &d.join("link")));
        assert!(!link_below(&d, &d.join("real/in/new")) && !link_below(&d, &d));
        // the folder the user named may be a link itself
        assert!(!link_below(&d.join("link"), &d.join("link/in")));
    }
}
