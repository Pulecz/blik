//! SVGs are drawn in a process of their own (T-567, D-465). A few hundred bytes of SVG can ask for gigabytes, for
//! hours, or for a stack without end, and what fails inside usvg or resvg then ends the whole program. `svg_cost.rs`
//! counts what it knows of; whatever it misses costs that one picture here, not the window.
//!
//! The helper is blik itself, started with [`ASKED`] in its environment: it reads a picture from its standard input,
//! writes the pixels to its standard output, and goes when the input closes, a minute after the last drawing. A program
//! that does not call [`use_helper`] (this library's own tests) draws in its own process.

use crate::decode::DecodeError;
use crate::DecodedImage;
use std::io::{Read, Write};
#[cfg(target_os = "macos")]
use std::process::Command;
use std::process::{Child, Stdio};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// The variable that makes blik the helper: no file name reaches it, as one could reach an option.
const ASKED: &str = "BLIK_SVG_HELPER";

/// What a drawing gets first; one that ends there is drawn again with the whole ceiling, when the others leave it.
const FIRST_MB: usize = 256;

/// The longest one drawing may take.
const TIME_MOST: Duration = Duration::from_secs(30);

/// A helper that drew nothing for so long is let go.
const IDLE: Duration = Duration::from_secs(60);

static PROGRAM: OnceLock<std::path::PathBuf> = OnceLock::new();
static WAITING: Mutex<Waiting> = Mutex::new(Waiting {
    helpers: Vec::new(),
    watched: false,
});

/// The helpers without work, each since when, and whether a thread looks after them.
struct Waiting {
    helpers: Vec<(Child, Instant)>,
    watched: bool,
}

/// From here on SVGs are drawn by helpers of this program. Called once, at its start.
pub fn use_helper() {
    // the link still leads to this very program after an upgrade has replaced its file
    let link = std::path::Path::new("/proc/self/exe");
    let own = if link.exists() {
        Some(link.to_path_buf())
    } else {
        std::env::current_exe().ok()
    };
    if let Some(program) = own {
        PROGRAM.get_or_init(|| program);
    }
}

/// Whether this process was started as the helper: the program then calls [`serve`] and nothing else.
pub fn asked() -> bool {
    std::env::var_os(ASKED).is_some()
}

/// Draws `bytes` under the ceiling `max_mb`.
pub(crate) fn draw(bytes: &[u8], max_mb: usize) -> Result<DecodedImage, DecodeError> {
    let Some(program) = PROGRAM.get() else {
        return crate::decode::draw_svg(bytes, max_mb);
    };
    // blik gave up on it, which is no fault of the file's
    let bad = |what: &str| DecodeError::Unable(format!("svg: {what}"));
    let mut most = FIRST_MB.min(max_mb);
    loop {
        let whole = max_mb as u64 * 1024 * 1024;
        crate::share::hold(most as u64 * 1024 * 1024, whole);
        match ask(program, bytes, (max_mb, most), TIME_MOST) {
            Answer::Drawn(img) => return Ok(img),
            Answer::Refused(why) => return Err(why),
            Answer::Late => {
                let s = TIME_MOST.as_secs();
                return Err(bad(&format!("drawing it takes more than {s} s")));
            }
            Answer::NoHelper(why) => {
                return Err(bad(&format!("blik cannot start its helper: {why}")))
            }
            Answer::Died if most < max_mb => most = max_mb,
            Answer::Died => {
                return Err(bad(&format!(
                    "drawing it needs more than the {max_mb} MB limit ([perf] decode_max_mb), or is too deep"
                )));
            }
        }
    }
}

enum Answer {
    Drawn(DecodedImage),
    /// The helper's own words.
    Refused(DecodeError),
    Late,
    Died,
    NoHelper(String),
}

/// One drawing by one helper, an idle one or a new one.
fn ask(
    program: &std::path::Path,
    bytes: &[u8],
    (max_mb, most): (usize, usize),
    time: Duration,
) -> Answer {
    let idle = waiting().helpers.pop().map(|(child, _)| child);
    let mut child = match idle.map_or_else(|| start(program, most), Ok) {
        Ok(child) => child,
        Err(e) => return Answer::NoHelper(e.to_string()),
    };
    let (Some(mut to), Some(mut from)) = (child.stdin.take(), child.stdout.take()) else {
        return Answer::NoHelper("no pipes".into());
    };
    let (tx, rx) = std::sync::mpsc::channel();
    // the thread writes and reads, this one holds the clock; ending the helper ends the thread
    let (got, to, from) = std::thread::scope(|s| {
        let talk = s.spawn(move || {
            let got = send(&mut to, bytes, max_mb, most).and_then(|()| receive(&mut from));
            // the other side is there: it waits for this thread below
            tx.send(()).unwrap_or_default();
            (got, to, from)
        });
        let late = rx.recv_timeout(time).is_err();
        if late {
            end(&mut child);
        }
        let (got, to, from) = talk.join().unwrap_or_else(|p| std::panic::resume_unwind(p));
        let got = match got {
            _ if late => Answer::Late,
            Ok(Ok(img)) => Answer::Drawn(img),
            Ok(Err(why)) => Answer::Refused(why),
            Err(_) => Answer::Died,
        };
        (got, to, from)
    });
    // on macOS what a drawing gave back still counts as the helper's memory, so the next one gets a new helper
    let again = cfg!(not(target_os = "macos"));
    if again && matches!(got, Answer::Drawn(_) | Answer::Refused(_)) {
        (child.stdin, child.stdout) = (Some(to), Some(from));
        keep(child);
    } else {
        end(&mut child);
    }
    got
}

fn waiting() -> std::sync::MutexGuard<'static, Waiting> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ends a helper by force and takes its exit, so nothing of it is left. One that has gone is no error.
fn end(child: &mut Child) {
    if child.kill().and_then(|()| child.wait()).is_err() {
        child.try_wait().map(drop).unwrap_or_default();
    }
}

/// Puts a helper back for the next drawing. While there are any, a thread lets go of those with nothing to do.
fn keep(child: Child) {
    let mut now = waiting();
    now.helpers.push((child, Instant::now()));
    if now.watched {
        return;
    }
    let watch = || loop {
        std::thread::sleep(IDLE / 2);
        let mut now = waiting();
        let (old, young) = std::mem::take(&mut now.helpers)
            .into_iter()
            .partition(|(_, since)| since.elapsed() > IDLE);
        now.helpers = young;
        now.watched = !now.helpers.is_empty();
        let last = !now.watched;
        drop(now);
        let old: Vec<(Child, Instant)> = old;
        for (mut child, _) in old {
            // its input closes and it goes by itself
            drop(child.stdin.take());
            child.wait().map(drop).unwrap_or_default();
        }
        if last {
            return;
        }
    };
    let name = "blik-svg-helpers".to_string();
    now.watched = std::thread::Builder::new().name(name).spawn(watch).is_ok();
}

/// Starts a helper. On macOS its first drawing is its only one, so what that may take, `most` MB, is known here.
#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
fn start(program: &std::path::Path, most: usize) -> std::io::Result<Child> {
    #[cfg(not(target_os = "macos"))]
    let mut cmd = crate::os::tool(program);
    #[cfg(target_os = "macos")]
    let mut cmd = limited(program, most);
    cmd.env(ASKED, "1")
        // one thread: each other one would take address space from the drawing
        .env("RAYON_NUM_THREADS", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // ctrl+c in the terminal is for blik; the helper ends with its input
        cmd.process_group(0).current_dir("/");
    }
    let child = cmd.spawn()?;
    #[cfg(target_os = "linux")]
    if let Some(out) = &child.stdout {
        use std::os::fd::AsRawFd;
        // a picture of 64 MB in pieces of 1 MB instead of 64 KB; refused, it only takes longer
        // SAFETY: a live descriptor and a plain number
        unsafe { libc::fcntl(out.as_raw_fd(), libc::F_SETPIPE_SZ, 1 << 20) };
    }
    Ok(child)
}

/// macOS 26 and newer hold a program to its memory when it is started this way: over it, the kernel kills it. `taskpolicy`
/// becomes the program, so the child is the helper itself.
#[cfg(target_os = "macos")]
fn limited(program: &std::path::Path, most: usize) -> Command {
    const TASKPOLICY: &str = "/usr/sbin/taskpolicy";
    /// What the program itself takes, and room for the helper to end itself first.
    const OWN_MB: usize = 16;
    static KNOWS_LIMITS: OnceLock<bool> = OnceLock::new();
    let knows = KNOWS_LIMITS.get_or_init(|| {
        let mut try_it = crate::os::tool(TASKPOLICY);
        try_it.args(["-m", "64", "/usr/bin/true"]);
        try_it.stdin(Stdio::null()).stdout(Stdio::null());
        try_it
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    });
    // a program that is not there is told by its own start; taskpolicy would only end
    if !knows || !program.exists() {
        return crate::os::tool(program);
    }
    let mut cmd = crate::os::tool(TASKPOLICY);
    cmd.args(["-m", &(most + OWN_MB).to_string()]).arg(program);
    cmd
}

fn send(to: &mut impl Write, bytes: &[u8], max_mb: usize, most: usize) -> std::io::Result<()> {
    for n in [bytes.len(), max_mb, most] {
        to.write_all(&(n as u64).to_le_bytes())?;
    }
    to.write_all(bytes)?;
    to.flush()
}

/// The longest reason a helper gives, in bytes.
const REASON_MOST: usize = 1 << 16;

/// The helper's answer: the picture, or its reason (no width; a height when it did not try).
fn receive(from: &mut impl Read) -> std::io::Result<Result<DecodedImage, DecodeError>> {
    let [width, height, len] = numbers(from)?;
    let bad = || std::io::Error::other("not an answer");
    let len = usize::try_from(len).map_err(|_| bad())?;
    if width == 0 {
        // what is not read would be the start of its next answer
        if len > REASON_MOST {
            return Err(bad());
        }
        let mut why = vec![0u8; len];
        from.read_exact(&mut why)?;
        let why = String::from_utf8_lossy(&why).into_owned();
        let kind = match height {
            0 => DecodeError::Format,
            _ => DecodeError::Unable,
        };
        return Ok(Err(kind(why)));
    }
    // the helper draws at most 4096 a side; more is no picture of its
    if width > 1 << 14 || height > 1 << 14 || width * height * 4 != len as u64 {
        return Err(bad());
    }
    let mut rgba = vec![0u8; len];
    from.read_exact(&mut rgba)?;
    Ok(Ok(DecodedImage {
        width: width as u32,
        height: height as u32,
        rgba,
    }))
}

fn numbers(from: &mut impl Read) -> std::io::Result<[u64; 3]> {
    let mut out = [0; 3];
    for n in &mut out {
        let mut b = [0u8; 8];
        from.read_exact(&mut b)?;
        *n = u64::from_le_bytes(b);
    }
    Ok(out)
}

/// The helper's whole life: draws what comes in, one after the other.
pub fn serve() {
    let limits = limits::Limits::new();
    let (mut from, mut to) = (std::io::stdin().lock(), std::io::stdout().lock());
    while let Ok([len, max_mb, most]) = numbers(&mut from) {
        let mut bytes = Vec::new();
        if from.by_ref().take(len).read_to_end(&mut bytes).is_err() || bytes.len() as u64 != len {
            return;
        }
        limits.set(most, TIME_MOST);
        let drawn = crate::decode::guarded(|| crate::decode::draw_svg(&bytes, max_mb as usize));
        let (head, body) = match drawn {
            Ok(img) => ([img.width, img.height], img.rgba),
            Err(e) => {
                let untried = matches!(e, DecodeError::Unable(_));
                let mut why = e.why().into_bytes();
                why.truncate(REASON_MOST);
                ([0, untried.into()], why)
            }
        };
        let head = [head[0].into(), head[1].into(), body.len() as u64];
        let said = head
            .iter()
            .try_for_each(|n: &u64| to.write_all(&n.to_le_bytes()))
            .and_then(|()| to.write_all(&body))
            .and_then(|()| to.flush());
        if said.is_err() {
            return;
        }
        limits.rest();
    }
}

/// What the helper may take. macOS counts reserved address space in RLIMIT_AS, hundreds of gigabytes from the start, so the
/// helper looks at its own memory while it draws, and ends itself. The kernel's limit behind it is set in `limited`.
#[cfg(target_os = "macos")]
mod limits {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    pub struct Limits {
        /// The memory the program itself takes.
        own: u64,
        /// In bytes; 0 while nothing is drawn.
        most: Arc<AtomicU64>,
        watch: std::thread::Thread,
    }

    impl Limits {
        pub fn new() -> Limits {
            // shortcut: before macOS 26 a drawing can go over for as long as a look is away, drop this when those are not supported
            const LOOK: Duration = Duration::from_millis(5);
            let most = Arc::new(AtomicU64::new(0));
            let limit = Arc::clone(&most);
            let watch = std::thread::spawn(move || loop {
                match limit.load(Ordering::Acquire) {
                    0 => std::thread::park(),
                    most if crate::os::footprint().is_none_or(|now| now > most) => {
                        // SAFETY: ends the process at once, whatever its other thread is doing
                        unsafe { libc::_exit(1) }
                    }
                    _ => std::thread::sleep(LOOK),
                }
            });
            Limits {
                own: crate::os::footprint().unwrap_or(0),
                most,
                watch: watch.thread().clone(),
            }
        }

        /// The next drawing gets `mb`, and somewhat more than `time` should nobody be left to end it.
        pub fn set(&self, mb: u64, time: Duration) {
            let most = self.own.saturating_add(mb.saturating_mul(1 << 20));
            self.most.store(most, Ordering::Release);
            self.watch.unpark();
            // SAFETY: a plain call; an alarm without a handler ends the process
            unsafe { libc::alarm(time.as_secs() as u32 + 10) };
        }

        /// The drawing is done: no end is set.
        pub fn rest(&self) {
            self.most.store(0, Ordering::Release);
            // SAFETY: a plain call
            unsafe { libc::alarm(0) };
        }
    }
}

/// What the helper may take, which the system holds it to.
#[cfg(all(unix, not(target_os = "macos")))]
mod limits {
    use std::time::Duration;

    pub struct Limits {
        /// The address space the program itself takes.
        own: u64,
    }

    impl Limits {
        pub fn new() -> Limits {
            // SAFETY: plain calls on this process. Not dumpable: a drawing that ends the helper is no crash to report.
            // One arena: each thread's own would take 64 MB of the address space
            unsafe {
                #[cfg(target_os = "linux")]
                libc::prctl(libc::PR_SET_DUMPABLE, 0);
                #[cfg(target_env = "gnu")]
                libc::mallopt(libc::M_ARENA_MAX, 1);
            }
            let pages = std::fs::read_to_string("/proc/self/statm")
                .ok()
                .and_then(|s| s.split(' ').next()?.parse::<u64>().ok());
            // SAFETY: a plain question
            let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(4096) as u64;
            Limits {
                own: pages.map_or(1 << 30, |n| n * page),
            }
        }

        /// The next drawing gets `mb`, and somewhat more than `time` should nobody be left to end it.
        pub fn set(&self, mb: u64, time: Duration) {
            let most = self.own.saturating_add(mb.saturating_mul(1 << 20));
            let limit = libc::rlimit {
                rlim_cur: most as libc::rlim_t,
                rlim_max: libc::RLIM_INFINITY,
            };
            // SAFETY: a live struct; an alarm without a handler ends the process
            unsafe {
                if libc::setrlimit(libc::RLIMIT_AS, &limit) != 0 {
                    // the hard limit was lower already: up to that
                    let mut now = std::mem::zeroed::<libc::rlimit>();
                    libc::getrlimit(libc::RLIMIT_AS, &mut now);
                    now.rlim_cur = limit.rlim_cur.min(now.rlim_max);
                    libc::setrlimit(libc::RLIMIT_AS, &now);
                }
                libc::alarm(time.as_secs() as u32 + 10);
            }
        }

        /// The drawing is done: no end is set.
        pub fn rest(&self) {
            // SAFETY: a plain call
            unsafe { libc::alarm(0) };
        }
    }
}

/// What the helper may take: a job object with this process in it.
#[cfg(windows)]
mod limits {
    use std::ffi::c_void;
    use std::time::Duration;

    #[repr(C)]
    #[derive(Default)]
    struct Basic {
        process_time: i64,
        job_time: i64,
        flags: u32,
        smallest: usize,
        largest: usize,
        processes: u32,
        affinity: usize,
        priority: u32,
        scheduling: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Extended {
        basic: Basic,
        io: [u64; 6],
        process_memory: usize,
        job_memory: usize,
        peak_process: usize,
        peak_job: usize,
    }

    const EXTENDED: i32 = 9;
    const PROCESS_TIME: u32 = 0x2;
    const PROCESS_MEMORY: u32 = 0x100;
    const DIE_QUIETLY: u32 = 0x400;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(security: *const c_void, name: *const u16) -> *mut c_void;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn SetInformationJobObject(
            job: *mut c_void,
            class: i32,
            info: *const c_void,
            len: u32,
        ) -> i32;
        fn SetErrorMode(mode: u32) -> u32;
    }

    pub struct Limits {
        job: *mut c_void,
        started: std::time::Instant,
    }

    impl Limits {
        pub fn new() -> Limits {
            // SAFETY: plain calls; the job lives until the process ends. No error box for a drawing that ends it
            unsafe {
                SetErrorMode(0x1 | 0x2);
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if !job.is_null() {
                    AssignProcessToJobObject(job, GetCurrentProcess());
                }
                Limits {
                    job,
                    started: std::time::Instant::now(),
                }
            }
        }

        /// The next drawing gets `mb` beside the 64 MB of the program, and the processor for `time` and a little.
        pub fn set(&self, mb: u64, time: Duration) {
            if self.job.is_null() {
                return;
            }
            let all = self.started.elapsed() + time + Duration::from_secs(10);
            let info = Extended {
                basic: Basic {
                    process_time: (all.as_nanos() / 100) as i64,
                    flags: PROCESS_TIME | PROCESS_MEMORY | DIE_QUIETLY,
                    ..Basic::default()
                },
                process_memory: usize::try_from((mb + 64) << 20).unwrap_or(usize::MAX),
                ..Extended::default()
            };
            let len = std::mem::size_of::<Extended>() as u32;
            // SAFETY: a live job and a struct of the size given, laid out as winnt.h has it
            unsafe {
                SetInformationJobObject(self.job, EXTENDED, std::ptr::from_ref(&info).cast(), len);
            }
        }

        /// The processor's time stands still while the helper waits.
        pub fn rest(&self) {}
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::OpenOptionsExt;

    /// A program in the helper's place.
    fn script(dir: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
        let path = dir.join(name);
        let mut file = std::fs::OpenOptions::new();
        let file = file.write(true).create_new(true).mode(0o755).open(&path);
        file.unwrap()
            .write_all(format!("#!/bin/sh\n{body}\n").as_bytes())
            .unwrap();
        path
    }

    /// auditer 56069c72 (T-584): the rest of a long reason was read as the next picture's answer.
    #[test]
    fn a_reason_is_read_whole_or_its_helper_ends() {
        let answer = |len: usize, sent: usize| {
            let mut all = Vec::new();
            for n in [0, 0, len as u64] {
                all.extend_from_slice(&n.to_le_bytes());
            }
            all.resize(all.len() + sent, b'x');
            let mut from = &all[..];
            (receive(&mut from), from.len())
        };
        let (got, left) = answer(REASON_MOST, REASON_MOST);
        let Ok(Err(why)) = got.map(|g| g.map_err(DecodeError::why)) else {
            panic!("no reason came");
        };
        assert!(why.len() == REASON_MOST && left == 0);
        assert!(answer(REASON_MOST + 1, REASON_MOST + 1).0.is_err());
        assert!(answer(9, 5).0.is_err(), "it died in the middle");
    }

    /// Perl reads its program from the standard input, and does not look at its own memory.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_kernel_ends_a_helper_over_its_memory() {
        use std::os::unix::process::ExitStatusExt;
        let perl = std::path::Path::new("/usr/bin/perl");
        if limited(perl, 8).get_program() == perl {
            return; // macOS 15 and older
        }
        let ended_by = |most: usize| {
            let mut child = start(perl, most).unwrap();
            let mut to = child.stdin.take().unwrap();
            to.write_all(b"my $x = 'a' x 200_000_000;").unwrap();
            drop(to);
            child.wait().unwrap().signal()
        };
        assert_eq!(ended_by(8), Some(libc::SIGKILL));
        assert_eq!(ended_by(1024), None);
    }

    #[test]
    fn a_helper_that_hangs_or_babbles_costs_one_picture() {
        let dir = std::env::temp_dir().join(format!("blik-svg-helper-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ask = |program: &std::path::Path, ms: u64| {
            ask(program, b"<svg/>", (64, 64), Duration::from_millis(ms))
        };
        let hangs = script(&dir, "hangs", "exec sleep 60");
        let start = Instant::now();
        assert!(matches!(ask(&hangs, 50), Answer::Late));
        assert!(start.elapsed() < Duration::from_secs(20));
        // a claim of 2^60 bytes is no answer, and nothing is made ready for it
        let babbles = script(
            &dir,
            "babbles",
            r"head -c 30 >/dev/null; printf '\001\0\0\0\0\0\0\0\001\0\0\0\0\0\0\0\0\0\0\0\0\0\0\020'",
        );
        assert!(matches!(ask(&babbles, 20_000), Answer::Died));
        assert!(matches!(
            ask(&dir.join("none"), 20_000),
            Answer::NoHelper(_)
        ));
        crate::testutil::remove_tree(&dir);
    }
}
