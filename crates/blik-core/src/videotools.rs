//! The video file tools (T-118, T-120, T-121, T-122; DESIGN 22, D-197): alt+x on a video cuts the
//! A-B range (fast or exact), saves it as an animated WebP or GIF, turns the rotation flag, swaps
//! MKV and MP4, drops the audio, or makes a contact sheet.
//!
//! Every tool but the sheet is the `ffmpeg` program run as an argv vector, never a shell (D-182),
//! with `-n` so it never writes over a file; blik refuses a taken name before it starts (D-019).
//! The output goes beside the video, under a name made from the video's own. The sheet's frames
//! come from libmpv in the front-end; this module only names it and spaces its frames.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::fileops;

/// The encoder program, found on PATH (installed with mpv, D-182).
pub const FFMPEG: &str = "ffmpeg";
/// Its prober, in the same package: the fast cut's keyframe.
pub const FFPROBE: &str = "ffprobe";

/// The chooser's line (alt+x on a video).
/// Each key stands beside its own word: "r / R rotate right / left" read as if R turned right
/// (the owner, H-82).
pub const CHOOSER_HINT: &str = "video:  c cut A-B   C exact cut   w webp   g gif   r rotate right   \
                                R rotate left   m mkv <-> mp4   a no audio   s sheet   (Esc cancels)";

/// The A-B tools' refusal before mpv's `l` set both points.
pub const NEED_AB: &str = "set A and B with l first (l at the start, l at the end)";

/// An animated WebP / GIF: frames per second and the longest side, in pixels (D-197).
pub const ANIM_FPS: u32 = 15;
pub const ANIM_MAX_PX: u32 = 640;

/// The contact sheet's frames (alt+x `s`), and the most `blik sheet --every` may ask for.
pub const SHEET_FRAMES: usize = 16;
pub const SHEET_MAX_FRAMES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// The A-B range copied as it is: it starts at the keyframe before A (T-118).
    CutFast,
    /// The A-B range re-encoded (H.264 + AAC in an MP4), exact to the frame (T-118).
    CutExact,
    /// The A-B range as an animated WebP (T-122).
    Webp,
    /// The A-B range as a GIF (T-122).
    Gif,
    /// The rotation flag turned 90 degrees clockwise (T-121).
    RotateRight,
    /// The rotation flag turned 90 degrees counter-clockwise (T-121).
    RotateLeft,
    /// MP4 / M4V / MOV -> MKV, anything else -> MP4; video and audio streams copied (T-121).
    Remux,
    /// A copy with every stream but the audio (T-121).
    NoAudio,
    /// A contact sheet of [`SHEET_FRAMES`] frames (T-120).
    Sheet,
}

impl Tool {
    /// The status line's verb.
    pub fn name(self) -> &'static str {
        match self {
            Tool::CutFast => "cut",
            Tool::CutExact => "exact cut",
            Tool::Webp => "webp",
            Tool::Gif => "gif",
            Tool::RotateRight => "rotate right",
            Tool::RotateLeft => "rotate left",
            Tool::Remux => "remux",
            Tool::NoAudio => "drop audio",
            Tool::Sheet => "sheet",
        }
    }

    /// Whether the tool copies the streams as they are (no decode): the ones RealMedia refuses.
    pub fn copies(self) -> bool {
        matches!(
            self,
            Tool::CutFast | Tool::RotateRight | Tool::RotateLeft | Tool::Remux | Tool::NoAudio
        )
    }

    /// Whether the tool works on mpv's A-B range.
    pub fn needs_ab(self) -> bool {
        matches!(
            self,
            Tool::CutFast | Tool::CutExact | Tool::Webp | Tool::Gif
        )
    }
}

/// What a chooser key picks (`C` = shift+c, `R` = shift+r); `None` for any other key.
pub fn chooser_pick(key: char, shift: bool) -> Option<Tool> {
    match (key, shift) {
        ('c', false) => Some(Tool::CutFast),
        ('c', true) => Some(Tool::CutExact),
        ('w', false) => Some(Tool::Webp),
        ('g', false) => Some(Tool::Gif),
        ('r', false) => Some(Tool::RotateRight),
        ('r', true) => Some(Tool::RotateLeft),
        ('m', false) => Some(Tool::Remux),
        ('a', false) => Some(Tool::NoAudio),
        ('s', false) => Some(Tool::Sheet),
        _ => None,
    }
}

/// mpv's A-B loop points, in seconds from the start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub a: f64,
    pub b: f64,
}

impl Range {
    /// `a` and `b` as libmpv reports `ab-loop-a` / `ab-loop-b` (a number, or "no" = `None`). Both
    /// must be set; a B before A is taken the other way round, as mpv loops it.
    pub fn from_points(a: Option<f64>, b: Option<f64>) -> Result<Range, String> {
        let (Some(a), Some(b)) = (a, b) else {
            return Err(NEED_AB.to_string());
        };
        if !a.is_finite() || !b.is_finite() || a < 0.0 || b < 0.0 {
            return Err(format!("A-B points out of range ({a}, {b})"));
        }
        let (a, b) = if b < a { (b, a) } else { (a, b) };
        if b - a < 0.1 {
            return Err(format!("A and B are {:.2} s apart - nothing to cut", b - a));
        }
        Ok(Range { a, b })
    }

    pub fn duration(&self) -> f64 {
        self.b - self.a
    }
}

/// A clockwise rotation in degrees (libmpv's `video-params/rotate`) turned by a tool, 0-359.
pub fn turned(current_cw: u32, tool: Tool) -> u32 {
    match tool {
        Tool::RotateRight => (current_cw % 360 + 90) % 360,
        Tool::RotateLeft => (current_cw % 360 + 270) % 360,
        _ => current_cw % 360,
    }
}

fn is_mp4(ext: &str) -> bool {
    matches!(ext, "mp4" | "m4v" | "mov")
}

/// The containers whose turn flag ffmpeg writes on a copy: an avi, wmv, flv, mpg, ts or ogv
/// copy came out unturned, with no word (2026-10-29, T-155), so their turned copy is an MKV.
fn keeps_turn(ext: &str) -> bool {
    matches!(ext, "mp4" | "m4v" | "mov" | "mkv" | "webm" | "3gp")
}

/// The muxer for a container ffmpeg cannot name from the file's extension (T-155).
fn muxer_for(ext: &str) -> Option<&'static str> {
    match ext {
        "divx" => Some("avi"),
        "ogm" => Some("ogg"),
        _ => None,
    }
}

/// Why the copying tools refuse RealMedia: ffmpeg's copy of RealVideo 4 and Cook into RealMedia
/// gives a file nothing plays, and MKV and MP4 refuse those streams (T-155, journal 0195).
pub const REALMEDIA: &str =
    "RealMedia cannot be copied as it is - C (exact cut), w, g and s re-encode it";

/// Where a tool writes, beside `src` (DESIGN 22's names). A turned copy is named by the turn
/// pressed, relative to how the video showed (`-rot-right` / `-rot-left`), never by the new
/// flag's absolute angle: `-rot270` for a left turn read as another action (H-82). Refuses a
/// name that is taken (D-019), a symlink included.
pub fn output(src: &Path, tool: Tool, range: Option<Range>) -> Result<PathBuf, String> {
    let stem = src
        .file_stem()
        .ok_or_else(|| format!("{}: no file name", src.display()))?
        .to_string_lossy()
        .into_owned();
    let ext = src
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|| "mkv".to_string());
    if ext == "edl" {
        return Err(crate::edl::NOT_A_FILE.to_string());
    }
    if tool.copies() && matches!(ext.as_str(), "rm" | "rmvb") {
        return Err(REALMEDIA.to_string());
    }
    let turn_ext = if keeps_turn(&ext) {
        ext.as_str()
    } else {
        "mkv"
    };
    let clip = |ext: &str| -> Result<String, String> {
        let r = range.ok_or_else(|| NEED_AB.to_string())?;
        Ok(format!("{stem}-clip-{:.1}-{:.1}.{ext}", r.a, r.b))
    };
    let name = match tool {
        Tool::CutFast => clip(&ext)?,
        Tool::CutExact => clip("mp4")?,
        Tool::Webp => clip("webp")?,
        Tool::Gif => clip("gif")?,
        Tool::RotateRight => format!("{stem}-rot-right.{turn_ext}"),
        Tool::RotateLeft => format!("{stem}-rot-left.{turn_ext}"),
        Tool::Remux => format!("{stem}.{}", if is_mp4(&ext) { "mkv" } else { "mp4" }),
        Tool::NoAudio => format!("{stem}-noaudio.{ext}"),
        Tool::Sheet => format!("{stem}-sheet.jpg"),
    };
    let dest = src.with_file_name(name);
    if dest.symlink_metadata().is_ok() {
        return Err(format!(
            "{} exists - not written over",
            dest.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    Ok(dest)
}

fn secs(s: f64) -> String {
    format!("{s:.3}")
}

/// The scale that keeps the picture's shape with its longest side at most [`ANIM_MAX_PX`] (a
/// smaller video keeps its size); the commas inside `min()` are quoted for ffmpeg's filter parser.
fn anim_filters() -> String {
    format!(
        "fps={ANIM_FPS},scale='min({ANIM_MAX_PX},iw)':'min({ANIM_MAX_PX},ih)':force_original_aspect_ratio=decrease"
    )
}

/// The ffmpeg arguments for `tool` (every tool but the sheet), from `src` into `dest`.
/// `rotation_cw` is the NEW clockwise rotation for the rotate tools; `webp_quality` 0-100;
/// `copy_from` the fast cut's start from [`fast_cut_start`] (`None`: A; ffmpeg moves its own
/// seek 3/23 s earlier when the video has B-frames, so an A just after a keyframe would start
/// the copy a whole keyframe interval earlier).
pub fn argv(
    src: &Path,
    dest: &Path,
    tool: Tool,
    range: Option<Range>,
    rotation_cw: u32,
    webp_quality: u8,
    copy_from: Option<CutStart>,
) -> Result<Vec<OsString>, String> {
    fn push(a: &mut Vec<OsString>, items: &[&str]) {
        a.extend(items.iter().map(OsString::from));
    }
    let mut a = Vec::new();
    // `-progress pipe:1`: key=value lines on stdout about twice a second, read by [`run`]
    push(
        &mut a,
        &[
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-n",
            "-progress",
            "pipe:1",
            "-nostats",
        ],
    );
    let range = if tool.needs_ab() {
        Some(range.ok_or_else(|| NEED_AB.to_string())?)
    } else {
        None
    };
    match tool {
        Tool::Sheet => return Err("the sheet is not an ffmpeg job".into()),
        // ffmpeg's flag is counter-clockwise and absolute; it goes before the input. An MPEG
        // program stream into an MKV needs its missing timestamps made (a VOB stopped at "Can't
        // write packet with unknown timestamp", T-155).
        Tool::RotateRight | Tool::RotateLeft => push(
            &mut a,
            &[
                "-fflags",
                "+genpts",
                "-display_rotation:v:0",
                &((360 - rotation_cw % 360) % 360).to_string(),
            ],
        ),
        _ => {}
    }
    // the seek before the input: a keyframe cut for a copy, a fast seek for a re-encode
    let copy_from = copy_from.filter(|_| tool == Tool::CutFast);
    if let Some(r) = range {
        push(&mut a, &["-ss", &secs(copy_from.map_or(r.a, |c| c.seek))]);
        // the GIF's length bounds the input: palettegen gives out its palette only when its
        // input ends, and an output `-t` trims after the graph, so the decoder ran from A to the
        // end of the file (a 22 min episode: minutes, and the palette of the rest; T-136)
        if tool == Tool::Gif {
            push(&mut a, &["-t", &secs(r.duration())]);
        }
    }
    a.extend(crate::playable::ffmpeg_input(src));
    match (range, copy_from) {
        (Some(_), _) if tool == Tool::Gif => {}
        // `-ss 0` after the input drops what the demuxer read before the start (its seek lands
        // on an earlier keyframe), so the copy begins on the probed keyframe; `-t` counts decode
        // times from the seek, which run the reorder delay behind the display times: B minus the
        // keyframe's display time ends the copy at B
        (Some(r), Some(from)) => push(&mut a, &["-ss", "0", "-t", &secs(r.b - from.at)]),
        (Some(r), None) => push(&mut a, &["-t", &secs(r.duration())]),
        _ => {}
    }
    let mut push = |items: &[&str]| push(&mut a, items);
    let mp4_out = dest
        .extension()
        .is_some_and(|e| is_mp4(&e.to_string_lossy().to_ascii_lowercase()));
    match tool {
        Tool::CutFast => push(&[
            "-map",
            "0:v",
            "-map",
            "0:a?",
            "-c",
            "copy",
            "-avoid_negative_ts",
            "make_zero",
        ]),
        Tool::CutExact => push(&[
            "-map", "0:v:0", "-map", "0:a?", "-c:v", "libx264", "-crf", "18", "-preset", "medium",
            "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k",
        ]),
        Tool::Webp => push(&[
            "-an",
            "-vf",
            &anim_filters(),
            "-c:v",
            "libwebp_anim",
            "-quality",
            &webp_quality.min(100).to_string(),
            // ffmpeg's default; 6 (the slowest) took 55.5 s against 2.4 s for 18 s of a 1080p60
            // clip, for a file 3 % smaller (journal 0180)
            "-compression_level",
            "4",
            "-loop",
            "0",
            // the encoder holds every frame until the end (out_time stays N/A): its frames in
            // are the progress
            "-stats_enc_pre:v:0",
            "pipe:1",
            "-stats_enc_pre_fmt:v:0",
            "frame_t={t}",
        ]),
        // a third branch of the split goes to a null output (below): palettegen holds every
        // frame until the range is read, so frames read are the first half of the progress
        Tool::Gif => push(&[
            "-an",
            "-filter_complex",
            &format!(
                "[0:v]{},split=3[a][b][read];[a]palettegen[p];[b][p]paletteuse=diff_mode=rectangle[gif]",
                anim_filters()
            ),
            "-map",
            "[gif]",
            "-loop",
            "0",
            "-stats_enc_pre:v:0",
            "pipe:1",
            "-stats_enc_pre_fmt:v:0",
            "frame_t={t}",
        ]),
        Tool::RotateRight | Tool::RotateLeft => push(&["-map", "0", "-c", "copy"]),
        Tool::Remux => push(&["-map", "0:v", "-map", "0:a?", "-c", "copy"]),
        Tool::NoAudio => push(&["-map", "0", "-map", "-0:a", "-c", "copy"]),
        Tool::Sheet => unreachable!("refused above"),
    }
    if mp4_out {
        push(&["-movflags", "+faststart"]);
    }
    if let Some(f) = dest
        .extension()
        .and_then(|e| muxer_for(&e.to_string_lossy().to_ascii_lowercase()))
    {
        push(&["-f", f]);
    }
    a.push(crate::playable::ffmpeg_file(dest));
    if tool == Tool::Gif {
        a.extend(
            [
                "-map",
                "[read]",
                "-c:v",
                "wrapped_avframe",
                "-stats_enc_pre:v:0",
                "pipe:1",
                "-stats_enc_pre_fmt:v:0",
                "read_t={t}",
                "-f",
                "null",
                "-",
            ]
            .map(OsString::from),
        );
    }
    Ok(a)
}

/// Where a fast cut starts (from [`fast_cut_start`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutStart {
    /// The input seek: just before the keyframe's decode time (before its display time when
    /// the stream has B-frames).
    pub seek: f64,
    /// The keyframe's display time: the cut runs from here to B.
    pub at: f64,
}

/// Where the fast cut starts: the last keyframe at or before `a` (a stream copy can only start
/// on one). ffprobe reads the packets of the two minutes before A, or from the start when those
/// hold no keyframe.
pub fn fast_cut_start(src: &Path, a: f64) -> Result<CutStart, String> {
    let packets = |from: f64| -> Result<String, String> {
        let mut probe = crate::os::tool(FFPROBE);
        probe
            .args(["-v", "error", "-select_streams", "v:0", "-read_intervals"])
            .arg(format!("{}%{}", secs(from), secs(a + 0.05)))
            .args([
                "-show_entries",
                "packet=pts_time,dts_time,flags",
                "-of",
                "csv=p=0",
            ])
            .args(crate::playable::ffmpeg_input(src));
        // from the start of a long video on a network disk this reads all of it
        let out = answer(&mut probe, Duration::from_secs(300))
            .map_err(|e| format!("run {FFPROBE}: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("{FFPROBE} failed ({}): {}", out.status, err.trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let window = (a - 120.0).max(0.0);
    let mut found = keyframe_at_or_before(&packets(window)?, a);
    if found.is_none() && window > 0.0 {
        found = keyframe_at_or_before(&packets(0.0)?, a);
    }
    let (pts, dts) = found.ok_or_else(|| format!("no keyframe at or before {a:.1} s"))?;
    Ok(CutStart {
        seek: (dts - 0.001).max(0.0),
        at: pts,
    })
}

/// Width and height of the video at `path` as it is shown, turned as its file says; `None` where ffprobe does not tell.
pub fn shown_size(path: &Path) -> Option<(u32, u32)> {
    let mut probe = crate::os::tool(FFPROBE);
    probe
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries"])
        .args(["stream=width,height:stream_side_data=rotation", "-of"])
        .arg("default=nw=1")
        .args(crate::playable::ffmpeg_input(path));
    let out = answer(&mut probe, Duration::from_secs(10)).ok()?;
    size_said(&String::from_utf8_lossy(&out.stdout))
}

/// The size in ffprobe's `width=`, `height=` and `rotation=` lines.
fn size_said(lines: &str) -> Option<(u32, u32)> {
    let of = |key: &str| {
        let mut all = lines.lines().filter_map(|l| l.trim().split_once('='));
        all.find(|(k, _)| *k == key)?.1.parse::<i64>().ok()
    };
    let side = |key| u32::try_from(of(key)?).ok().filter(|n| *n > 0);
    let (w, h) = (side("width")?, side("height")?);
    let on_its_side = of("rotation").is_some_and(|deg| deg.rem_euclid(180) == 90);
    Some(if on_its_side { (h, w) } else { (w, h) })
}

/// What a program says, its errors with it, within `limit`: past that, or past 64 MB, it is ended. For programs that
/// read a file a stranger made (T-565).
pub(crate) fn answer(program: &mut Command, limit: Duration) -> std::io::Result<Output> {
    const MOST: u64 = 64 << 20;
    let said = |from: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut out = Vec::new();
            let read = from.map(|f| f.take(MOST).read_to_end(&mut out));
            read.transpose().map(|_| out)
        })
    };
    let mut child = program
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let out = said(child.stdout.take().map(|p| Box::new(p) as _));
    let err = said(child.stderr.take().map(|p| Box::new(p) as _));
    let end = Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() > end {
            child.kill()?;
            child.wait()?;
            let why = format!("no answer in {} s", limit.as_secs());
            return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, why));
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    let read = |t: std::thread::JoinHandle<std::io::Result<Vec<u8>>>| {
        t.join()
            .unwrap_or_else(|_| Err(std::io::Error::other("the reader died")))
    };
    Ok(Output {
        status,
        stdout: read(out)?,
        stderr: read(err)?,
    })
}

/// The last keyframe at or before `a` in ffprobe's `pts_time,dts_time,flags` lines, as (pts,
/// dts); a missing dts (N/A) is the pts.
fn keyframe_at_or_before(csv: &str, a: f64) -> Option<(f64, f64)> {
    csv.lines()
        .filter_map(|l| {
            let mut f = l.split(',');
            let pts = f.next()?.trim().parse::<f64>().ok()?;
            let dts = f.next()?.trim().parse::<f64>().unwrap_or(pts);
            f.next()?.contains('K').then_some((pts, dts.min(pts)))
        })
        .filter(|&(pts, _)| pts <= a + 0.0005)
        .max_by(|x, y| x.0.total_cmp(&y.0))
}

/// Whether `ffmpeg` runs; `Err` = why not.
pub fn tool_available() -> Result<(), String> {
    match crate::os::tool(FFMPEG).arg("-version").output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(format!("'{FFMPEG} -version' failed ({})", o.status)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(format!(
            "'{FFMPEG}' not found - {}",
            crate::os::install("ffmpeg")
        )),
        Err(e) => Err(format!("cannot run '{FFMPEG}': {e}")),
    }
}

/// The seconds of output a tool writes, the whole of its progress: the A-B range (the fast cut
/// from its keyframe), else the video's `duration` (`None` when unknown).
pub fn expected_secs(
    tool: Tool,
    range: Option<Range>,
    from: Option<CutStart>,
    duration: Option<f64>,
) -> Option<f64> {
    match (tool, range) {
        (Tool::CutFast, Some(r)) => Some(r.b - from.map_or(r.a, |c| c.at)),
        (_, Some(r)) => Some(r.duration()),
        _ => duration.filter(|d| d.is_finite() && *d > 0.0),
    }
}

/// How far a tool's ffmpeg is, from its lines on stdout ([`run`]): `out_time_us=` (`-progress`,
/// the output written), and blik's own `frame_t=` / `read_t=` (`-stats_enc_pre`: frames into the
/// encoder, frames read), each in seconds of the video.
#[derive(Debug, Clone)]
pub struct Progress {
    tool: Tool,
    whole: Option<f64>,
    out: f64,
    read: f64,
    frame: f64,
}

impl Progress {
    /// `whole` from [`expected_secs`]; `None` gives no share at all.
    pub fn new(tool: Tool, whole: Option<f64>) -> Progress {
        Progress {
            tool,
            whole: whole.filter(|w| *w > 0.0),
            out: 0.0,
            read: 0.0,
            frame: 0.0,
        }
    }

    /// Take one line; the share done (0..1) when it was one of the three, `None` otherwise (and
    /// for `N/A`, before the first frame). WebP's encoder holds every frame to the end, so its
    /// frames in count; a GIF's palette holds them until the range is read, so frames read are
    /// the first half and frames encoded the second; the others count the output written.
    pub fn line(&mut self, line: &str) -> Option<f64> {
        let (key, value) = line.trim().split_once('=')?;
        match key {
            "out_time_us" => {
                let us: i64 = value.parse().ok()?;
                self.out = (us >= 0).then_some(us as f64 / 1e6)?;
            }
            "frame_t" => self.frame = value.parse::<f64>().ok().filter(|s| s.is_finite())?,
            "read_t" => self.read = value.parse::<f64>().ok().filter(|s| s.is_finite())?,
            _ => return None,
        }
        let done = match self.tool {
            Tool::Gif => (self.read + self.frame) / 2.0,
            Tool::Webp => self.frame,
            _ => self.out,
        };
        Some((done / self.whole?).clamp(0.0, 1.0))
    }
}

/// One ffmpeg of [`run`] and the folder it writes in.
struct Running {
    child: std::process::Child,
    dir: PathBuf,
}

/// The ffmpegs under way, so the end of blik can stop them ([`stop`]).
static RUNNING: Mutex<Vec<Running>> = Mutex::new(Vec::new());

fn running() -> std::sync::MutexGuard<'static, Vec<Running>> {
    RUNNING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Stops every ffmpeg of [`run`] and removes what it had written.
pub fn stop() {
    stop_where(|_| true);
}

fn stop_where(which: impl Fn(&Path) -> bool) {
    let these: Vec<Running> = running().extract_if(.., |r| which(&r.dir)).collect();
    for mut r in these {
        r.child.kill().ok();
        r.child.wait().ok();
        std::fs::remove_dir_all(&r.dir).ok();
    }
}

/// Run ffmpeg with `args` (from [`argv`]); `on_line` gets each line of its stdout, the progress
/// for [`Progress`]. `Err` carries its last stderr line. ffmpeg writes in a folder of this run's own beside
/// `dest`, `.blik-...`, and only a whole file gets the name `dest`, if that is still free (T-575): so what a
/// failed run removes is its own, and no half video looks like a whole one. `dest` gets the rights of `src`.
pub fn run(
    args: &[OsString],
    src: &Path,
    dest: &Path,
    on_line: &mut dyn FnMut(&str),
) -> Result<(), String> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let name = dest.file_name().unwrap_or_default();
    let taken = || format!("{} exists - not written over", name.to_string_lossy());
    if dest.symlink_metadata().is_ok() {
        return Err(taken());
    }
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let dir = dest.with_file_name(format!(".blik-{}-{n}", std::process::id()));
    crate::os::new_private_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let made = dir.join(name);
    let whole = write_in(&dir, args, (dest, &made), src, on_line)
        .and_then(|()| fileops::rename_noclobber(&made, dest).map_err(|_| taken()));
    std::fs::remove_dir_all(&dir).ok();
    whole
}

/// [`run`]'s ffmpeg: `args` with the second of `names` for the first.
fn write_in(
    dir: &Path,
    args: &[OsString],
    names: (&Path, &Path),
    src: &Path,
    on_line: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let (dest, made) = (
        crate::playable::ffmpeg_file(names.0),
        crate::playable::ffmpeg_file(names.1),
    );
    let args = args.iter().map(|a| if *a == dest { &made } else { a });
    let mut ffmpeg = crate::os::tool(FFMPEG);
    crate::os::writes_like(&mut ffmpeg, src, dir);
    let mut child = ffmpeg
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("run {FFMPEG}: {e}"))?;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    running().push(Running {
        child,
        dir: dir.to_path_buf(),
    });
    // stderr drains on its own thread: a long error stream would fill its pipe and stop ffmpeg
    // while this thread waits on stdout
    let errs = err.map(|e| std::thread::spawn(move || last_of(e, 1 << 16)));
    if let Some(out) = out {
        for line in BufReader::new(out).lines() {
            let Ok(line) = line else { break };
            on_line(&line);
        }
    }
    let stderr = errs
        .map(|h| h.join().unwrap_or_default())
        .unwrap_or_default();
    let stderr = String::from_utf8_lossy(&stderr);
    // both its pipes are shut: it ended, or is about to
    let ended = {
        let mut all = running();
        let at = all.iter().position(|r| r.dir == dir);
        at.map(|i| all.swap_remove(i))
    };
    let mut ended = ended.ok_or("stopped")?;
    let status = ended
        .child
        .wait()
        .map_err(|e| format!("wait for {FFMPEG}: {e}"))?;
    if status.success() {
        return Ok(());
    }
    Err(format!(
        "{FFMPEG} failed ({status}): {}",
        reason_in(&stderr)
    ))
}

/// Why ffmpeg failed, of all it said: its last line, but an encoder it was built without is named further up. Homebrew's
/// has none for WebP (T-628).
fn reason_in(stderr: &str) -> &str {
    let mut lines = stderr.lines().rev().map(str::trim);
    let last = lines.clone().find(|l| !l.is_empty());
    let encoder = lines.find(|l| l.contains("Unknown encoder"));
    encoder.or(last).unwrap_or("")
}

/// The last `most` bytes at least of what `from` says, twice that at most, read to its end: a broken video can make
/// ffmpeg complain without one (T-579).
fn last_of(mut from: impl std::io::Read, most: usize) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut block = [0u8; 8192];
    loop {
        match from.read(&mut block) {
            Ok(0) => return kept,
            Ok(n) => kept.extend_from_slice(&block[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => {
                let why = format!("\n(the rest of ffmpeg's errors unreadable: {e})");
                kept.extend_from_slice(why.as_bytes());
                return kept;
            }
        }
        if kept.len() > most * 2 {
            kept.drain(..kept.len() - most);
        }
    }
}

/// The times of the sheet's frames: `n` evenly spaced, each in the middle of its slice of the
/// video. `every` (the CLI's `--every SECONDS`) takes one frame every so many seconds instead,
/// from 0; at most [`SHEET_MAX_FRAMES`] and one, which says there would be more.
pub fn sheet_times(duration: f64, n: usize, every: Option<f64>) -> Vec<f64> {
    if !duration.is_finite() || duration <= 0.0 {
        return Vec::new();
    }
    match every {
        // none in the last quarter second: the sound often runs a little past the last frame
        Some(step) if step.is_finite() && step > 0.0 => (0..)
            .map(|i| i as f64 * step)
            .take_while(|&t| t == 0.0 || t < duration - 0.25)
            // one more than a sheet takes tells the caller; `--every 1e-9` asked for all of them (T-566)
            .take(SHEET_MAX_FRAMES + 1)
            .collect(),
        _ => (0..n)
            .map(|i| duration * (i as f64 + 0.5) / n as f64)
            .collect(),
    }
}

/// The sheet's frame labels: `m:ss`, or `h:mm:ss` from an hour on; with tenths (`0:01.5`) when
/// two frames are under a second apart, so no two labels read the same.
pub fn time_labels(times: &[f64]) -> Vec<String> {
    let tenths = times.windows(2).any(|w| w[1] - w[0] < 1.0);
    times.iter().map(|&t| time_label(t, tenths)).collect()
}

fn time_label(secs: f64, tenths: bool) -> String {
    let secs = secs.max(0.0);
    // whole tenths first, so 1.96 reads 0:01.9, never 0:01.10
    let d = (secs * 10.0).floor() as u64;
    let t = d / 10;
    let (h, m, s) = (t / 3600, t / 60 % 60, t % 60);
    let whole = if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    };
    if tenths {
        format!("{whole}.{}", d % 10)
    } else {
        whole
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_videos_size_is_read_from_ffprobes_lines_and_turned() {
        let of = |s: &str| size_said(s);
        assert_eq!(of("width=1920\nheight=1080\n"), Some((1920, 1080)));
        let on_its_side = "width=1920\nheight=1080\nrotation=-90\n";
        assert_eq!(of(on_its_side), Some((1080, 1920)));
        let on_its_head = "width=1920\r\nheight=1080\r\nrotation=180\r\n";
        assert_eq!(of(on_its_head), Some((1920, 1080)));
        for bad in [
            "",
            "width=1920\n",
            "width=0\nheight=0\n",
            "width=N/A\nheight=9\n",
        ] {
            assert_eq!(of(bad), None, "{bad:?}");
        }
    }

    /// auditer 7a4a9c04 (T-579).
    #[test]
    fn of_endless_complaints_the_last_ones_stay() {
        let line = b"one more thing that is wrong\n";
        let endless = line.repeat(200_000);
        let kept = super::last_of(&endless[..], 1 << 16);
        assert!((1 << 16..=1 << 17).contains(&kept.len()), "{}", kept.len());
        assert!(kept.ends_with(line));
        assert_eq!(super::last_of(&b"short"[..], 1 << 16), b"short");
    }

    use super::*;

    /// The words without what `playable` puts around a file's name (tested below and there).
    fn strs(a: &[OsString]) -> Vec<String> {
        let around = ["-protocol_whitelist", "-format_whitelist"];
        let mut out: Vec<String> = Vec::new();
        let mut words = a.iter().map(|x| x.to_string_lossy().into_owned());
        while let Some(w) = words.next() {
            if around.contains(&w.as_str()) {
                words.next();
            } else {
                out.push(w.strip_prefix("file:").map(str::to_string).unwrap_or(w));
            }
        }
        out
    }

    /// auditer a8c6d171, 991377e3, bbf2246f: ffmpeg took a name for a protocol, and a list in the file for its input.
    #[test]
    fn a_file_reaches_ffmpeg_as_a_file_and_never_as_a_list() {
        let (src, dest) = (Path::new("concat:a.mkv"), Path::new("x:o.mkv"));
        let a = argv(src, dest, Tool::Remux, None, 0, 75, None).unwrap();
        let input = crate::playable::ffmpeg_input(src);
        assert!(a.windows(input.len()).any(|w| w == input), "{a:?}");
        let here = std::env::current_dir().unwrap();
        let named = format!("file:{}", here.join("x:o.mkv").display());
        assert_eq!(a.last().unwrap(), &*named);
        if tool_available().is_err() {
            return;
        }
        let d = scratch("aslist");
        std::fs::write(d.join("in.txt"), "file in.srt\n").unwrap();
        std::fs::write(d.join("in.srt"), "1\n00:00:00,100 --> 00:00:01,000\nhi\n").unwrap();
        let list = d.join("list.mkv");
        std::fs::write(&list, "ffconcat version 1.0\nfile in.srt\n").unwrap();
        let read = |args: Vec<OsString>| {
            let mut probe = Command::new(FFPROBE);
            answer(
                probe.args(["-v", "error"]).args(args),
                Duration::from_secs(60),
            )
            .unwrap()
        };
        assert!(
            read(vec!["-i".into(), list.clone().into()])
                .status
                .success(),
            "ffprobe alone follows it"
        );
        let held = read(crate::playable::ffmpeg_input(&list));
        assert!(!held.status.success());
        assert!(String::from_utf8_lossy(&held.stderr).contains("whitelist"));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_program_that_does_not_answer_is_ended() {
        let t = Instant::now();
        let e = answer(Command::new("sleep").arg("60"), Duration::from_millis(50)).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::TimedOut);
        assert!(t.elapsed() < Duration::from_secs(30));
        let said = answer(Command::new("echo").arg("a"), Duration::from_secs(60)).unwrap();
        assert_eq!(said.stdout, b"a\n");
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("blik-videotools-{}-{name}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn every_chooser_key_and_no_other() {
        let picks = [
            ('c', false, Tool::CutFast),
            ('c', true, Tool::CutExact),
            ('w', false, Tool::Webp),
            ('g', false, Tool::Gif),
            ('r', false, Tool::RotateRight),
            ('r', true, Tool::RotateLeft),
            ('m', false, Tool::Remux),
            ('a', false, Tool::NoAudio),
            ('s', false, Tool::Sheet),
        ];
        for (k, shift, tool) in picks {
            assert_eq!(chooser_pick(k, shift), Some(tool), "{k} shift {shift}");
        }
        for (k, shift) in [('x', false), ('w', true), ('j', false), ('q', false)] {
            assert_eq!(chooser_pick(k, shift), None, "{k} shift {shift}");
        }
        for word in [
            "c cut",
            "C exact",
            "w webp",
            "g gif",
            "r rotate right",
            "R rotate left",
            "m mkv",
            "a no audio",
            "s sheet",
        ] {
            assert!(CHOOSER_HINT.contains(word), "{word}");
        }
    }

    #[test]
    fn progress_lines_and_the_whole() {
        // a copy: the output written, out of 30 s
        let mut p = Progress::new(Tool::Remux, Some(30.0));
        assert_eq!(p.line("out_time_us=15000000"), Some(0.5));
        assert_eq!(p.line("out_time_us=3000000\n"), Some(0.1));
        // before the first frame, a negative start, and every other key
        assert_eq!(p.line("out_time_us=N/A"), None);
        assert_eq!(p.line("out_time_us=-9223372036854775807"), None);
        assert_eq!(p.line("out_time=00:00:01.500000"), None);
        assert_eq!(p.line("frame=12"), None);
        assert_eq!(p.line("progress=end"), None);
        assert_eq!(
            p.line("out_time_us=45000000"),
            Some(1.0),
            "never past the end"
        );
        // WebP: frames into its encoder (out_time is N/A until the end)
        let mut p = Progress::new(Tool::Webp, Some(18.0));
        assert_eq!(p.line("out_time_us=N/A"), None);
        assert_eq!(p.line("frame_t=9"), Some(0.5));
        // GIF: frames read are the first half, frames encoded the second
        let mut p = Progress::new(Tool::Gif, Some(18.0));
        assert_eq!(p.line("read_t=18"), Some(0.5));
        assert_eq!(p.line("frame_t=9"), Some(0.75));
        assert_eq!(p.line("read_t=nan"), None);
        // no whole known: no share
        assert_eq!(
            Progress::new(Tool::NoAudio, None).line("out_time_us=1"),
            None
        );

        let r = Some(Range { a: 2.5, b: 5.5 });
        let kf = Some(CutStart {
            seek: 1.966,
            at: 2.0,
        });
        assert_eq!(expected_secs(Tool::CutFast, r, kf, Some(30.0)), Some(3.5));
        assert_eq!(expected_secs(Tool::CutFast, r, None, None), Some(3.0));
        assert_eq!(expected_secs(Tool::Gif, r, kf, Some(30.0)), Some(3.0));
        assert_eq!(
            expected_secs(Tool::Remux, None, None, Some(30.0)),
            Some(30.0)
        );
        assert_eq!(expected_secs(Tool::NoAudio, None, None, None), None);
        assert_eq!(
            expected_secs(Tool::RotateLeft, None, None, Some(f64::NAN)),
            None
        );
    }

    #[test]
    fn a_b_unset_or_empty_is_refused() {
        assert_eq!(
            Range::from_points(None, Some(5.0)),
            Err(NEED_AB.to_string())
        );
        assert_eq!(
            Range::from_points(Some(2.0), None),
            Err(NEED_AB.to_string())
        );
        assert!(Range::from_points(Some(2.0), Some(2.05)).is_err());
        assert!(Range::from_points(Some(f64::NAN), Some(2.0)).is_err());
        // B before A: mpv loops it the other way round
        assert_eq!(
            Range::from_points(Some(5.0), Some(2.0)),
            Ok(Range { a: 2.0, b: 5.0 })
        );
        let src = Path::new("/v/clip.mkv");
        let dest = Path::new("/v/out.mkv");
        for tool in [Tool::CutFast, Tool::CutExact, Tool::Webp, Tool::Gif] {
            assert_eq!(
                argv(src, dest, tool, None, 0, 80, None),
                Err(NEED_AB.to_string())
            );
        }
    }

    #[test]
    fn rotation_turns_from_the_current_one() {
        assert_eq!(turned(0, Tool::RotateRight), 90);
        assert_eq!(turned(270, Tool::RotateRight), 0);
        assert_eq!(turned(0, Tool::RotateLeft), 270);
        assert_eq!(turned(90, Tool::RotateLeft), 0);
        assert_eq!(turned(450, Tool::RotateRight), 180);
    }

    #[test]
    fn names_beside_the_video() {
        let d = scratch("names");
        let src = d.join("trip.MKV");
        let r = Some(Range { a: 2.0, b: 5.25 });
        let name = |tool| {
            output(&src, tool, r)
                .unwrap()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        };
        assert_eq!(name(Tool::CutFast), "trip-clip-2.0-5.2.mkv");
        assert_eq!(name(Tool::CutExact), "trip-clip-2.0-5.2.mp4");
        assert_eq!(name(Tool::Webp), "trip-clip-2.0-5.2.webp");
        assert_eq!(name(Tool::Gif), "trip-clip-2.0-5.2.gif");
        // by the turn pressed, whatever the file's flag was (H-82)
        assert_eq!(name(Tool::RotateRight), "trip-rot-right.mkv");
        assert_eq!(name(Tool::RotateLeft), "trip-rot-left.mkv");
        assert_eq!(name(Tool::Remux), "trip.mp4");
        assert_eq!(name(Tool::NoAudio), "trip-noaudio.mkv");
        assert_eq!(name(Tool::Sheet), "trip-sheet.jpg");
        let phone = d.join("phone.mp4");
        assert_eq!(
            output(&phone, Tool::Remux, None).unwrap(),
            d.join("phone.mkv")
        );
        assert_eq!(output(&src, Tool::CutFast, None), Err(NEED_AB.to_string()));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn older_containers_turn_into_an_mkv_and_realmedia_copies_refuse() {
        let d = scratch("containers");
        let r = Some(Range { a: 2.0, b: 5.0 });
        let name = |file: &str, tool| {
            output(&d.join(file), tool, r)
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        };
        // no turn flag in these: the turned copy is an MKV (it was an unturned avi, T-155)
        for ext in [
            "avi", "wmv", "flv", "mpg", "ts", "m2ts", "ogv", "asf", "vob", "dv", "mxf",
        ] {
            assert_eq!(
                name(&format!("v.{ext}"), Tool::RotateRight).unwrap(),
                "v-rot-right.mkv",
                "{ext}"
            );
            assert_eq!(
                name(&format!("v.{ext}"), Tool::NoAudio).unwrap(),
                format!("v-noaudio.{ext}")
            );
        }
        for ext in ["mp4", "mov", "mkv", "webm", "3gp"] {
            assert_eq!(
                name(&format!("v.{ext}"), Tool::RotateLeft).unwrap(),
                format!("v-rot-left.{ext}")
            );
        }
        for file in ["v.rmvb", "v.RM"] {
            for tool in [
                Tool::CutFast,
                Tool::RotateRight,
                Tool::RotateLeft,
                Tool::Remux,
                Tool::NoAudio,
            ] {
                assert_eq!(
                    name(file, tool),
                    Err(REALMEDIA.to_string()),
                    "{file} {tool:?}"
                );
            }
            assert_eq!(name(file, Tool::CutExact).unwrap(), "v-clip-2.0-5.0.mp4");
            assert!(name(file, Tool::Webp).is_ok() && name(file, Tool::Gif).is_ok());
            assert_eq!(name(file, Tool::Sheet).unwrap(), "v-sheet.jpg");
        }
        // ffmpeg cannot name the muxer from .divx / .ogm
        let flag = |file: &str| {
            let src = d.join(file);
            let dest = output(&src, Tool::NoAudio, None).unwrap();
            let a = argv(&src, &dest, Tool::NoAudio, None, 0, 80, None).unwrap();
            let i = a.iter().position(|x| x == "-f");
            i.map(|i| a[i + 1].to_string_lossy().into_owned())
        };
        assert_eq!(flag("v.divx").as_deref(), Some("avi"));
        assert_eq!(flag("v.ogm").as_deref(), Some("ogg"));
        assert_eq!(flag("v.avi"), None);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_taken_name_is_refused_a_dangling_link_too() {
        let d = scratch("taken");
        let src = d.join("v.mkv");
        std::fs::write(d.join("v-noaudio.mkv"), b"theirs").unwrap();
        let e = output(&src, Tool::NoAudio, None).unwrap_err();
        assert!(e.contains("v-noaudio.mkv exists"), "{e}");
        std::os::unix::fs::symlink(d.join("nowhere"), d.join("v.mp4")).unwrap();
        assert!(output(&src, Tool::Remux, None).is_err());
        assert_eq!(std::fs::read(d.join("v-noaudio.mkv")).unwrap(), b"theirs");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn argv_per_tool() {
        let src = Path::new("/v/a clip.mkv");
        let r = Some(Range { a: 2.0, b: 5.0 });
        let run = |tool, dest: &str, rot| {
            strs(&argv(src, Path::new(dest), tool, r, rot, 75, None).unwrap())
        };
        let head = [
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-n",
            "-progress",
            "pipe:1",
            "-nostats",
        ];
        let n = head.len();

        let fast = run(Tool::CutFast, "/v/o.mkv", 0);
        assert_eq!(fast[..n], head);
        // the seek before the input: a keyframe cut (LosslessCut's form)
        assert_eq!(
            fast[n..],
            [
                "-ss",
                "2.000",
                "-i",
                "/v/a clip.mkv",
                "-t",
                "3.000",
                "-map",
                "0:v",
                "-map",
                "0:a?",
                "-c",
                "copy",
                "-avoid_negative_ts",
                "make_zero",
                "/v/o.mkv"
            ]
        );
        // from the probed keyframe: the seek to just before it, then `-ss 0` drops the cluster's
        // earlier packets and `-t` runs to B
        let kf = Some(CutStart {
            seek: 1.966,
            at: 2.0,
        });
        let from = strs(&argv(src, Path::new("/v/o.mkv"), Tool::CutFast, r, 0, 75, kf).unwrap());
        assert_eq!(
            from[n..n + 7],
            ["-ss", "1.966", "-i", "/v/a clip.mkv", "-ss", "0", "-t"]
        );
        assert_eq!(from[n + 7], "3.000", "B minus the keyframe's display time");
        // only the fast cut takes it
        let exact = strs(&argv(src, Path::new("/v/o.mp4"), Tool::CutExact, r, 0, 75, kf).unwrap());
        assert_eq!(exact[n..n + 2], ["-ss", "2.000"]);

        let exact = run(Tool::CutExact, "/v/o.mp4", 0);
        for w in ["libx264", "aac", "+faststart", "-t"] {
            assert!(exact.contains(&w.to_string()), "{w}: {exact:?}");
        }
        assert!(!exact.contains(&"copy".to_string()));

        let webp = run(Tool::Webp, "/v/o.webp", 0);
        let vf = &webp[webp.iter().position(|s| s == "-vf").unwrap() + 1];
        assert!(
            vf.starts_with("fps=15,scale='min(640,iw)':'min(640,ih)'"),
            "{vf}"
        );
        let level = webp.iter().position(|s| s == "-compression_level").unwrap();
        assert_eq!(
            webp[level + 1],
            "4",
            "6 ran 23x slower for 3 % (journal 0180)"
        );
        for w in ["-an", "libwebp_anim", "75", "-loop"] {
            assert!(webp.contains(&w.to_string()), "{w}: {webp:?}");
        }

        let gif = run(Tool::Gif, "/v/o.gif", 0);
        // the range bounds the input: palettegen waits for its input's end (T-136)
        assert_eq!(
            gif[n..n + 7],
            ["-ss", "2.000", "-t", "3.000", "-i", "/v/a clip.mkv", "-an"]
        );
        let fc = &gif[gif.iter().position(|s| s == "-filter_complex").unwrap() + 1];
        assert!(
            fc.contains("split=3[a][b][read]")
                && fc.contains("palettegen")
                && fc.contains("paletteuse=diff_mode=rectangle[gif]"),
            "{fc}"
        );
        // the GIF, then the null output whose frames read are the first half of the progress
        let at = gif.iter().position(|s| s == "/v/o.gif").unwrap();
        assert_eq!(
            gif[at + 1..],
            [
                "-map",
                "[read]",
                "-c:v",
                "wrapped_avframe",
                "-stats_enc_pre:v:0",
                "pipe:1",
                "-stats_enc_pre_fmt:v:0",
                "read_t={t}",
                "-f",
                "null",
                "-"
            ]
        );
        assert!(webp.contains(&"frame_t={t}".to_string()));

        // rotation: counter-clockwise and absolute, before the input, a stream copy; timestamps
        // made for a VOB going into an MKV (T-155)
        let rot = run(Tool::RotateRight, "/v/o.mkv", 90);
        let i = rot.iter().position(|s| s == "-i").unwrap();
        assert_eq!(
            rot[n..i],
            ["-fflags", "+genpts", "-display_rotation:v:0", "270"]
        );
        assert!(rot.ends_with(&["-map", "0", "-c", "copy", "/v/o.mkv"].map(String::from)));
        assert!(!rot.contains(&"-ss".to_string()) && !rot.contains(&"-t".to_string()));
        assert_eq!(run(Tool::RotateLeft, "/v/o.mkv", 0)[n + 3], "0");

        let remux = run(Tool::Remux, "/v/o.mp4", 0);
        assert!(remux.ends_with(
            &[
                "-map",
                "0:v",
                "-map",
                "0:a?",
                "-c",
                "copy",
                "-movflags",
                "+faststart",
                "/v/o.mp4"
            ]
            .map(String::from)
        ));
        let mute = run(Tool::NoAudio, "/v/o.mkv", 0);
        assert!(mute
            .ends_with(&["-map", "0", "-map", "-0:a", "-c", "copy", "/v/o.mkv"].map(String::from)));

        assert!(argv(src, Path::new("/v/o.jpg"), Tool::Sheet, r, 0, 80, None).is_err());
    }

    #[test]
    fn the_fast_cut_starts_on_the_keyframe_before_a() {
        // ffprobe's packets (pts, dts, flags): B-frames put a keyframe's dts before its pts
        let csv = "0.000000,-0.067000,K__\n0.100000,-0.033000,___\n2.000000,1.933000,K__\n\
                   2.033000,1.967000,___\n4.000000,3.933000,K__\n";
        assert_eq!(keyframe_at_or_before(csv, 2.5), Some((2.0, 1.933)));
        assert_eq!(
            keyframe_at_or_before(csv, 2.0),
            Some((2.0, 1.933)),
            "A on the keyframe"
        );
        assert_eq!(keyframe_at_or_before(csv, 1.99), Some((0.0, -0.067)));
        // a missing dts (N/A) is the pts; no keyframe at or before A is none
        assert_eq!(
            keyframe_at_or_before("3.000000,N/A,K__\n", 3.5),
            Some((3.0, 3.0))
        );
        assert_eq!(keyframe_at_or_before("3.000000,N/A,K__\n", 2.0), None);
        assert_eq!(keyframe_at_or_before("", 2.0), None);
    }

    /// ffprobe's answer for one entry of the first video stream (or the format with `format`).
    fn probe(path: &Path, args: &[&str]) -> String {
        let o = Command::new("ffprobe")
            .args(["-v", "error"])
            .args(args)
            .args(["-of", "csv=p=0"])
            .arg(path)
            .output()
            .unwrap();
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    }

    /// T-136: 2 s of a red-yellow gradient, then 28 s of blue, green, magenta and cyan. A GIF of
    /// 0.2-1.8 s with its palette from the range only is close to the source; the shipped argv
    /// (the range bounded on the output) spent its palette on the rest: 40.7 dB against 58.7.
    #[test]
    fn gif_palette_comes_from_the_range() {
        if tool_available().is_err() {
            eprintln!("SKIP gif_palette_comes_from_the_range: no ffmpeg");
            return;
        }
        let d = scratch("gif");
        let src = d.join("t.mkv");
        let made = Command::new(FFMPEG)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-filter_complex"])
            .arg(
                "gradients=s=320x180:c0=red:c1=yellow:nb_colors=2:speed=0:d=2:r=30,format=yuv420p[a];\
                 gradients=s=320x180:c0=blue:c1=lime:c2=magenta:c3=cyan:nb_colors=4:speed=0.02:d=28:r=30,\
                 format=yuv420p[b];[a][b]concat=n=2:v=1:a=0[v]",
            )
            .args(["-map", "[v]", "-c:v", "libx264", "-crf", "12", "-g", "30"])
            .arg(&src)
            .status()
            .unwrap();
        assert!(made.success());
        let r = Range::from_points(Some(0.2), Some(1.8)).ok();
        let dest = output(&src, Tool::Gif, r).unwrap();
        run(
            &argv(&src, &dest, Tool::Gif, r, 0, 80, None).unwrap(),
            &src,
            &dest,
            &mut |_| {},
        )
        .unwrap();
        let o = Command::new(FFMPEG)
            .args(["-hide_banner", "-nostdin", "-i"])
            .arg(&dest)
            .args(["-ss", "0.2", "-t", "1.6", "-i"])
            .arg(&src)
            .args([
                "-lavfi",
                "[1:v]fps=15,format=rgb24[r];[0:v]format=rgb24[g];[g][r]psnr",
            ])
            .args(["-f", "null", "-"])
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        let psnr = err
            .split("average:")
            .nth(1)
            .and_then(|t| t.split_whitespace().next())
            .and_then(|t| t.parse::<f64>().ok())
            .unwrap_or_else(|| panic!("no PSNR in: {err}"));
        assert!(psnr > 50.0, "the GIF against its range: {psnr:.1} dB");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn the_reason_names_the_encoder_that_is_missing() {
        let said = "[vost#0:0 @ 0x1] Unknown encoder 'libwebp_anim'\n[vost#0:0 @ 0x1] Error selecting an encoder\n\
                    Error opening output file a.webp.\nError opening output files: Encoder not found\n\n";
        assert!(reason_in(said).ends_with("Unknown encoder 'libwebp_anim'"));
        assert_eq!(reason_in("one\n two \n\n"), "two");
        assert_eq!(reason_in(""), "");
    }

    /// Whether this ffmpeg was built with `encoder`.
    fn encodes(encoder: &str) -> bool {
        let mut ask = Command::new(FFMPEG);
        ask.args(["-v", "error", "-hide_banner", "-encoders"]);
        let all = ask.output().unwrap().stdout;
        String::from_utf8_lossy(&all)
            .lines()
            .any(|l| l.split_whitespace().nth(1) == Some(encoder))
    }

    #[test]
    fn every_tool_runs_when_ffmpeg_is_installed() {
        if tool_available().is_err() || Command::new("ffprobe").arg("-version").output().is_err() {
            eprintln!("SKIP every_tool_runs_when_ffmpeg_is_installed: no ffmpeg / ffprobe");
            return;
        }
        let d = scratch("run");
        let src = d.join("t.mkv");
        // 8 s at 30 fps, a keyframe every 2 s (libx264's B-frames), with sound
        let made = Command::new(FFMPEG)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
            .args(["-f", "lavfi", "-i", "testsrc2=s=320x240:r=30:d=8"])
            .args(["-f", "lavfi", "-i", "sine=d=8"])
            .args([
                "-c:v",
                "libx264",
                "-g",
                "60",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(&src)
            .status()
            .unwrap();
        assert!(made.success());
        let r = Range::from_points(Some(2.5), Some(5.5)).ok();
        let from = fast_cut_start(&src, 2.5).unwrap();
        assert_eq!(from.at, 2.0, "the keyframe before A");
        assert!(
            (1.85..2.0).contains(&from.seek),
            "its decode time a little before: {from:?}"
        );
        let go = |tool, rot| {
            let dest = output(&src, tool, r).unwrap();
            run(
                &argv(&src, &dest, tool, r, rot, 80, Some(from)).unwrap(),
                &src,
                &dest,
                &mut |_| {},
            )
            .unwrap();
            dest
        };
        let dur = |p: &Path| {
            probe(p, &["-show_entries", "format=duration"])
                .parse::<f64>()
                .unwrap()
        };
        let packets = |p: &Path| {
            probe(
                p,
                &[
                    "-select_streams",
                    "v:0",
                    "-count_packets",
                    "-show_entries",
                    "stream=nb_read_packets",
                ],
            )
            .parse::<i64>()
            .unwrap()
        };

        // A just after a keyframe (2.05): ffmpeg's own seek goes 3/23 s back, past the keyframe
        // at 2, so the copy starts at 0 (5 s and more); from the probed keyframe it starts at 2
        let near = Range::from_points(Some(2.05), Some(5.05)).ok();
        let plain = d.join("plain.mkv");
        run(
            &argv(&src, &plain, Tool::CutFast, near, 0, 80, None).unwrap(),
            &src,
            &plain,
            &mut |_| {},
        )
        .unwrap();
        assert!(dur(&plain) > 4.9, "ffmpeg's seek alone: {}", dur(&plain));
        let probed = d.join("probed.mkv");
        let from_near = fast_cut_start(&src, 2.05).unwrap();
        run(
            &argv(&src, &probed, Tool::CutFast, near, 0, 80, Some(from_near)).unwrap(),
            &src,
            &probed,
            &mut |_| {},
        )
        .unwrap();
        assert!(
            (2.95..=3.3).contains(&dur(&probed)),
            "from the probed keyframe: {}",
            dur(&probed)
        );
        // fast: from the keyframe at 2 s before A (2.5) to B (5.5): 3.5 s of video (105 frames),
        // the file a little longer (AAC adds a frame)
        let fast = go(Tool::CutFast, 0);
        let df = dur(&fast);
        assert!((3.4..=3.8).contains(&df), "fast cut {df}");
        assert!(
            (104..=107).contains(&packets(&fast)),
            "{} video packets",
            packets(&fast)
        );
        let exact = go(Tool::CutExact, 0);
        let de = dur(&exact);
        assert!((de - 3.0).abs() <= 0.1, "exact cut {de}");
        assert_eq!(
            probe(
                &exact,
                &[
                    "-select_streams",
                    "v:0",
                    "-show_entries",
                    "stream=codec_name"
                ]
            ),
            "h264"
        );

        // 3 s at 15 fps; testsrc2 at 320x240 keeps its size (under 640); the progress rises to
        // 90 % or more (the last frame starts 1/15 s before the end)
        for tool in [Tool::Webp, Tool::Gif] {
            if tool == Tool::Webp && !encodes("libwebp_anim") {
                eprintln!("SKIP the WebP of every_tool_runs: this ffmpeg has no encoder for it");
                continue;
            }
            let p = output(&src, tool, r).unwrap();
            let mut seen = Vec::new();
            let mut progress = Progress::new(tool, expected_secs(tool, r, None, None));
            run(
                &argv(&src, &p, tool, r, 0, 80, None).unwrap(),
                &src,
                &p,
                &mut |l| seen.extend(progress.line(l)),
            )
            .unwrap();
            assert!(
                seen.windows(2).all(|w| w[0] <= w[1]) && seen.last().is_some_and(|&s| s >= 0.9),
                "{tool:?} progress {seen:?}"
            );
            let frames = probe(
                &p,
                &[
                    "-count_frames",
                    "-select_streams",
                    "v:0",
                    "-show_entries",
                    "stream=nb_read_frames",
                ],
            );
            let n: i64 = frames.parse().unwrap_or(-1);
            assert!((44..=46).contains(&n), "{tool:?}: {frames} frames");
        }

        let rot = go(Tool::RotateRight, turned(0, Tool::RotateRight));
        assert_eq!(
            probe(
                &rot,
                &[
                    "-select_streams",
                    "v:0",
                    "-show_entries",
                    "stream_side_data=rotation"
                ]
            ),
            "-90"
        );
        let remux = go(Tool::Remux, 0);
        assert_eq!(remux.extension().unwrap(), "mp4");
        assert_eq!(
            probe(&remux, &["-show_entries", "stream=codec_type"])
                .lines()
                .collect::<Vec<_>>(),
            ["video", "audio"]
        );
        let mute = go(Tool::NoAudio, 0);
        assert_eq!(
            probe(&mute, &["-show_entries", "stream=codec_type"]),
            "video"
        );

        // the same tool again: the name is taken, refused before ffmpeg runs
        assert!(output(&src, Tool::CutFast, r).is_err());
        // a name taken after blik's check: ffmpeg's -n refuses (exit status 0 in n9), run says so
        // and the file stays as it was
        let before = std::fs::read(&fast).unwrap();
        let e = run(
            &argv(&src, &fast, Tool::CutFast, r, 0, 80, None).unwrap(),
            &src,
            &fast,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(e.contains("exists - not written over"), "{e}");
        assert_eq!(std::fs::read(&fast).unwrap(), before);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn sheet_frames_and_labels() {
        let t = sheet_times(160.0, 16, None);
        assert_eq!(t.len(), 16);
        assert_eq!(t[0], 5.0);
        assert_eq!(t[15], 155.0);
        assert_eq!(sheet_times(25.0, 16, Some(10.0)), vec![0.0, 10.0, 20.0]);
        // a 30 s clip whose sound runs 16 ms past its last frame: 0 .. 25, no frame at 30
        assert_eq!(sheet_times(30.016, 16, Some(5.0)).len(), 6);
        assert_eq!(sheet_times(32.0, 16, Some(5.0)).len(), 7);
        assert_eq!(sheet_times(0.1, 16, Some(5.0)), vec![0.0]);
        // T-566: this asked for 3,600 billion times before the limit was looked at
        assert_eq!(
            sheet_times(3600.0, 16, Some(1e-9)).len(),
            SHEET_MAX_FRAMES + 1
        );
        assert!(sheet_times(0.0, 16, None).is_empty());
        assert!(sheet_times(f64::NAN, 16, None).is_empty());
        assert_eq!(
            time_labels(&[5.9, 615.0, 3725.0]),
            ["0:05", "10:15", "1:02:05"]
        );
        // under a second apart: tenths, and no two labels alike
        assert_eq!(
            time_labels(&[0.25, 0.75, 1.96]),
            ["0:00.2", "0:00.7", "0:01.9"]
        );
        assert_eq!(time_labels(&[3600.5]), ["1:00:00"]);
    }

    /// T-575: what a run writes has a name of its own until it is whole; a failed or a stopped one leaves nothing.
    #[test]
    fn a_run_that_ends_early_leaves_nothing_behind() {
        if tool_available().is_err() {
            return;
        }
        let d = scratch("early");
        let (src, dest) = (d.join("a.mkv"), d.join("out.mkv"));
        std::fs::write(&src, b"no video").unwrap();
        let args = |s: &str| -> Vec<OsString> {
            let mut a: Vec<OsString> = s.split(' ').map(OsString::from).collect();
            a.push(crate::playable::ffmpeg_file(&dest));
            a
        };
        let left = || {
            let mut names: Vec<_> = std::fs::read_dir(&d)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            names.sort();
            names
        };
        let e = run(&args("-v error -i a.mkv -c copy"), &src, &dest, &mut |_| {}).unwrap_err();
        assert!(e.contains("failed"), "{e}");
        assert_eq!(left(), ["a.mkv"]);
        // an endless one, stopped as the end of blik does
        let endless = args("-v error -progress pipe:1 -re -f lavfi -i testsrc=s=64x64 -c:v ffv1");
        let mut seen = 0;
        let e = run(&endless, &src, &dest, &mut |_| {
            seen += 1;
            if seen == 1 {
                assert!(!dest.exists(), "no name before it is whole");
                stop_where(|dir| dir.parent() == Some(d.as_path()));
            }
        })
        .unwrap_err();
        assert_eq!((e.as_str(), left()), ("stopped", vec!["a.mkv".into()]));
        std::fs::remove_dir_all(&d).ok();
    }
}
