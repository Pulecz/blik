//! Clip screens (T-216, D-291, DESIGN 27): ffmpegger's list of screens, each 2..N clips with a label
//! per clip, the first clip of a screen the reference. blik shows one screen at a time as video tiles
//! and steps through them with PageDown / PageUp; `y` / `=` pick a tile or "no visible difference"
//! (T-219, `pick_line`). Toolkit-agnostic and pure, for the table tests.
//!
//! The file: one clip a line, `PATH<TAB>LABEL` (no tab or an empty label: the file's name), a blank
//! line between screens; a relative path is read from the list's own folder. A screen with one clip,
//! more than the cap or a file that is not there is refused with its line number, before anything
//! opens.

use std::path::Path;

/// The fewest clips a screen holds: a reference and one to compare.
pub const LEAST: usize = 2;

/// The most clips a screen holds: 9, the tiles' cap before T-416 raised it to 99 for a controller's
/// helpers (D-389); a compare of more clips than that on one screen was never asked.
pub const MOST: usize = 9;

/// One clip of a screen: the file and its label (the reference's without the `REF` prefix).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    pub path: String,
    pub label: String,
}

/// One screen: its clips, the reference first.
pub type Screen = Vec<Clip>;

/// The label a tile's plate shows: the reference's prefixed `REF`.
pub fn plate_label(i: usize, clip: &Clip) -> String {
    if i == 0 {
        format!("REF  {}", clip.label)
    } else {
        clip.label.clone()
    }
}

/// A pick on one screen (T-219): the tile preferred, or "no visible difference" between them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// The tile, 1-based in the screen's order (the reference is 1), and its clip.
    Tile {
        tile: usize,
        clip: Clip,
    },
    Same,
}

/// The picks file's line for a pick on screen `k` (1-based): `K<TAB>T<TAB>LABEL<TAB>PATH`, or
/// `K<TAB>same`. A tab or a line break inside the label becomes a space, so a line stays four fields.
pub fn pick_line(k: usize, pick: &Pick) -> String {
    match pick {
        Pick::Tile { tile, clip } => {
            let label: String = clip
                .label
                .chars()
                .map(|c| {
                    if matches!(c, '\t' | '\n' | '\r') {
                        ' '
                    } else {
                        c
                    }
                })
                .collect();
            format!("{k}\t{tile}\t{label}\t{}", clip.path)
        }
        Pick::Same => format!("{k}\tsame"),
    }
}

/// The screens of a list file's `text`. `base`: the list's folder, for relative paths. `most`: the
/// clips a screen may hold (`[video] tiles`, at most `MOST`). `is_file`: whether a path names a
/// file (the tests pass their own). The first fault is the error, with its 1-based line number.
pub fn parse(
    text: &str,
    base: Option<&Path>,
    most: usize,
    is_file: impl Fn(&str) -> bool,
) -> Result<Vec<Screen>, String> {
    let mut screens: Vec<Screen> = Vec::new();
    // the screen being read and the line it began on
    let mut cur: Screen = Vec::new();
    let mut began = 0;
    let close = |cur: &mut Screen, began: usize, screens: &mut Vec<Screen>| -> Result<(), String> {
        if cur.is_empty() {
            return Ok(());
        }
        if cur.len() < LEAST {
            return Err(format!(
                "line {began}: screen {} has 1 clip; a screen holds {LEAST} to {most} (the first the reference)",
                screens.len() + 1
            ));
        }
        screens.push(std::mem::take(cur));
        Ok(())
    };
    for (i, raw) in text.lines().enumerate() {
        let line_no = i + 1;
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.trim().is_empty() {
            close(&mut cur, began, &mut screens)?;
            continue;
        }
        let (path, label) = match line.split_once('\t') {
            Some((p, l)) => (p, l.trim()),
            None => (line, ""),
        };
        if path.contains("://") {
            return Err(format!(
                "line {line_no}: {path}: clip screens take files, not URLs"
            ));
        }
        let full = match base {
            Some(b) if Path::new(path).is_relative() => b.join(path).to_string_lossy().into_owned(),
            _ => path.to_string(),
        };
        if !is_file(&full) {
            return Err(format!("line {line_no}: no such file: {path}"));
        }
        if cur.is_empty() {
            began = line_no;
        }
        if cur.len() == most {
            return Err(format!(
                "line {line_no}: screen {} has more than {most} clips (a screen holds {LEAST} to {most})",
                screens.len() + 1
            ));
        }
        let label = if label.is_empty() {
            Path::new(path)
                .file_name()
                .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
        } else {
            label.to_string()
        };
        cur.push(Clip { path: full, label });
    }
    close(&mut cur, began, &mut screens)?;
    if screens.is_empty() {
        return Err(
            "the list holds no screen (one clip a line, a blank line between screens)".to_string(),
        );
    }
    Ok(screens)
}

/// One transport op on a clip screen (T-217, D-296): mpv's default key for it, or the socket.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    /// Space / p: pause or play.
    Toggle,
    /// The socket's `set pause`: true pauses, false plays.
    Pause(bool),
    /// `.` / `,`: frames forward (+) or back (-), paused after.
    Step(i64),
    /// Left / Right / Up / Down: seconds from the reference's position, made exact.
    Seek(f64),
    /// The socket's absolute seek: seconds from the clip's start, exact.
    SeekTo(f64),
    /// `[` `]` `{` `}`: the speed multiplied by this.
    SpeedMul(f64),
    /// Backspace, the socket's `set speed`: the speed set to this.
    SpeedSet(f64),
    /// `l`: the A-B loop's next state.
    Loop,
}

/// The op mpv 0.41's default input.conf binds to a key (blik's mpv key name), on clip screens blik's
/// for every tile at once. `{` / `}` arrive as Shift+[ / Shift+] (blik names the key, not the symbol).
pub fn op_for_key(name: &str) -> Option<Op> {
    Some(match name {
        "SPACE" | "p" => Op::Toggle,
        "." => Op::Step(1),
        "," => Op::Step(-1),
        "RIGHT" => Op::Seek(5.0),
        "LEFT" => Op::Seek(-5.0),
        "UP" => Op::Seek(60.0),
        "DOWN" => Op::Seek(-60.0),
        "[" => Op::SpeedMul(1.0 / 1.1),
        "]" => Op::SpeedMul(1.1),
        "{" | "Shift+[" => Op::SpeedMul(0.5),
        "}" | "Shift+]" => Op::SpeedMul(2.0),
        "BS" => Op::SpeedSet(1.0),
        "l" => Op::Loop,
        _ => return None,
    })
}

/// mpv's speed range.
pub const SPEED_MIN: f64 = 0.01;
pub const SPEED_MAX: f64 = 100.0;

/// The speed after a speed op; any other op leaves it.
pub fn speed_after(now: f64, op: Op) -> f64 {
    match op {
        Op::SpeedMul(m) => (now * m).clamp(SPEED_MIN, SPEED_MAX),
        Op::SpeedSet(v) => v.clamp(SPEED_MIN, SPEED_MAX),
        _ => now,
    }
}

/// A position in seconds as a frame number (ffmpegger's clips: one frame rate, timestamps from 0).
pub fn frame_of(secs: f64, fps: f64) -> i64 {
    (secs * fps).round() as i64
}

/// A frame number as the seconds an exact seek lands on it.
pub fn secs_of(frame: i64, fps: f64) -> f64 {
    frame as f64 / fps
}

/// The last frame of a clip of `duration` seconds.
pub fn last_frame(duration: f64, fps: f64) -> i64 {
    ((duration * fps).round() as i64 - 1).max(0)
}

/// The A-B loop over every tile (`l`): the whole clip by default, then A set (A to the end), then A and B,
/// then the whole clip again. Frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AbLoop {
    #[default]
    Whole,
    A(i64),
    Ab(i64, i64),
}

impl AbLoop {
    /// The next state with `l` pressed at frame `at`: B before A swaps them, B on A is one frame later.
    pub fn next(self, at: i64) -> AbLoop {
        match self {
            AbLoop::Whole => AbLoop::A(at),
            AbLoop::A(a) if at == a => AbLoop::Ab(a, a + 1),
            AbLoop::A(a) => AbLoop::Ab(a.min(at), a.max(at)),
            AbLoop::Ab(..) => AbLoop::Whole,
        }
    }

    /// The frames played over and over, `last` the clip's last frame.
    pub fn range(self, last: i64) -> (i64, i64) {
        match self {
            AbLoop::Whole => (0, last),
            AbLoop::A(a) => (a.min(last), last),
            AbLoop::Ab(a, b) => (a.min(last), b.min(last)),
        }
    }
}

/// A core's dropped frames summed over reads (S29b, S29c): mpv's `frame-drop-count` restarts at some
/// seeks, so a rise is new drops and a fall is a restart whose new value is all new.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DropSum {
    last: Option<i64>,
    pub total: i64,
}

impl DropSum {
    /// Take a read; returns the drops new since the last one (the first read counts whole).
    pub fn read(&mut self, now: i64) -> i64 {
        let new = match self.last {
            Some(p) if now >= p => now - p,
            _ => now,
        };
        self.last = Some(now);
        self.total += new;
        new
    }
}

/// The most frames forward a core walks by native steps; further, and every move back, is an exact seek
/// (a step back decodes from the keyframe as a seek does; S29b).
pub const STEP_MAX: i64 = 30;

/// How a core gets from frame `now` to `want`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    There,
    Step,
    Seek,
}

pub fn move_for(now: i64, want: i64) -> Move {
    if now == want {
        Move::There
    } else if want > now && want - now <= STEP_MAX {
        Move::Step
    } else {
        Move::Seek
    }
}

/// The frames between the furthest-apart tiles; None while any is unknown.
pub fn spread(frames: &[Option<i64>]) -> Option<i64> {
    let known: Option<Vec<i64>> = frames.iter().copied().collect();
    let known = known?;
    Some(known.iter().max()? - known.iter().min()?)
}

/// T-266 (D-308): how many frames one clip tile keeps: its share of `budget_mib` over `tiles`, in
/// copies of `w` x `h` RGBA pixels (4 bytes each). 0 when the budget is off or under one frame.
pub fn ring_frames(budget_mib: usize, tiles: usize, w: i32, h: i32) -> usize {
    let frame = u64::from(w.max(0).unsigned_abs()) * u64::from(h.max(0).unsigned_abs()) * 4;
    if tiles == 0 || frame == 0 {
        return 0;
    }
    let share = (budget_mib as u64) * 1024 * 1024 / tiles as u64;
    usize::try_from(share / frame).unwrap_or(usize::MAX)
}

/// D-311: a count of new frames since a barrier's frame still names the frame drawn: no drop since
/// the barrier, and `time-pos` is the counted frame or the next (mpv names the frame it queues,
/// which can be the one after the frame drawn).
pub fn count_holds(counted: i64, pos: Option<i64>, drops_since: i64) -> bool {
    drops_since == 0 && pos.is_some_and(|p| p == counted || p == counted + 1)
}

/// The frame numbers a tile's ring holds, by slot (T-266, D-311): where a frame goes and where a kept
/// one is. The textures behind the slots are the renderer's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RingKeys {
    slots: Vec<Option<i64>>,
}

impl RingKeys {
    /// An empty ring of `frames` slots.
    pub fn new(frames: usize) -> RingKeys {
        RingKeys {
            slots: vec![None; frames],
        }
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// The frames kept now.
    pub fn kept(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// The slot holding `frame`, if kept.
    pub fn slot_of(&self, frame: i64) -> Option<usize> {
        self.slots.iter().position(|s| *s == Some(frame))
    }

    /// The slot to write `frame` into, now holding it: its own slot when kept already, else a free
    /// one, else the slot of the kept frame furthest from it. None for a ring of no slots.
    pub fn place(&mut self, frame: i64) -> Option<usize> {
        let i = self
            .slot_of(frame)
            .or_else(|| self.slots.iter().position(Option::is_none))
            .or_else(|| {
                (0..self.slots.len())
                    .max_by_key(|&i| self.slots[i].map_or(0, |f| (f - frame).abs()))
            })?;
        self.slots[i] = Some(frame);
        Some(i)
    }

    /// Nothing kept (a new size, zoom or file); the slots stay.
    pub fn clear(&mut self) {
        self.slots.iter_mut().for_each(|s| *s = None);
    }
}

/// A clip screen's view op (T-218): mpv's zoom keys, screen-wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewOp {
    /// `add video-zoom` by this (log2).
    Zoom(f64),
    /// mpv's Alt+BS: zoom 0, pan 0.
    Reset,
}

/// mpv's default zoom key for `name` (mpv's spelling, [`crate::input::KeyChord::mpv_name`]); `+`
/// often needs shift, so `Alt+Shift++` is mpv's `Alt++` as typed on such a layout.
pub fn view_op_for_key(name: &str) -> Option<ViewOp> {
    Some(match name {
        "Alt++" | "Alt+Shift++" | "ZOOMIN" => ViewOp::Zoom(0.1),
        "Alt+-" | "ZOOMOUT" => ViewOp::Zoom(-0.1),
        "Alt+BS" => ViewOp::Reset,
        _ => return None,
    })
}

/// mpv's zoom range for `video-zoom` here: 1/16x .. 64x.
pub const ZOOM_MIN: f64 = -4.0;
pub const ZOOM_MAX: f64 = 6.0;

/// The picture's size fitted into a `w` x `h` tile at `aspect` (width / height), as mpv letterboxes.
pub fn fit_size(w: f32, h: f32, aspect: f32) -> (f32, f32) {
    if w / h > aspect {
        (h * aspect, h)
    } else {
        (w, w / aspect)
    }
}

/// One axis of `video-pan` after a zoom from `zoom` to `to` about a point `at` pixels from the tile's
/// centre, `fit` the fitted picture's size on that axis (mpv's pan unit is the scaled picture): the
/// picture's point under `at` stays there, as mpv's positioning/cursor-centric-zoom does.
pub fn pan_about(pan: f64, zoom: f64, to: f64, at: f64, fit: f64) -> f64 {
    let (now, then) = (fit * zoom.exp2(), fit * to.exp2());
    let u = at / now - pan;
    at / then - u
}

/// One axis of `video-pan` after a drag of `d` pixels: the picture follows the pointer.
pub fn pan_by(pan: f64, zoom: f64, d: f64, fit: f64) -> f64 {
    pan + d / (fit * zoom.exp2())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(_: &str) -> bool {
        true
    }

    fn labels(s: &Screen) -> Vec<&str> {
        s.iter().map(|c| c.label.as_str()).collect()
    }

    #[test]
    fn a_rings_budget_is_shared_by_the_tiles() {
        // D-308's sizing: 512 MiB holds 16 frames of a 4K window, 64 of a 1080p one
        assert_eq!(ring_frames(512, 1, 3840, 2160), 16);
        assert_eq!(ring_frames(512, 1, 1920, 1080), 64);
        // four tiles of a 1080p window: each a quarter of the window and of the budget
        assert_eq!(ring_frames(512, 4, 960, 540), 64);
        assert_eq!(ring_frames(0, 4, 960, 540), 0);
        assert_eq!(ring_frames(512, 0, 960, 540), 0);
        assert_eq!(ring_frames(512, 2, 0, 540), 0);
        // a share under one frame keeps none
        assert_eq!(ring_frames(1, 6, 3840, 2160), 0);
    }

    #[test]
    fn a_count_holds_while_time_pos_is_it_or_the_next_and_nothing_dropped() {
        assert!(count_holds(100, Some(100), 0));
        assert!(count_holds(100, Some(101), 0));
        assert!(!count_holds(100, Some(102), 0));
        assert!(!count_holds(100, Some(99), 0));
        assert!(!count_holds(100, None, 0));
        assert!(!count_holds(100, Some(100), 1));
    }

    #[test]
    fn a_ring_fills_free_slots_keeps_a_frame_once_and_drops_the_furthest() {
        let mut r = RingKeys::new(3);
        assert_eq!(
            (r.place(10), r.place(11), r.place(12)),
            (Some(0), Some(1), Some(2))
        );
        assert_eq!(r.kept(), 3);
        // kept already: the same slot
        assert_eq!(r.place(11), Some(1));
        // full: 13 takes 10's slot (the furthest), 9 then takes 13's
        assert_eq!(r.place(13), Some(0));
        assert_eq!(r.slot_of(10), None);
        assert_eq!(r.place(9), Some(0));
        assert_eq!(
            (r.slot_of(9), r.slot_of(11), r.slot_of(12)),
            (Some(0), Some(1), Some(2))
        );
        r.clear();
        assert_eq!((r.kept(), r.capacity()), (0, 3));
        assert_eq!(r.slot_of(9), None);
        assert_eq!(RingKeys::new(0).place(5), None);
    }

    #[test]
    fn transport_keys_are_mpvs_defaults() {
        assert_eq!(op_for_key("SPACE"), Some(Op::Toggle));
        assert_eq!(op_for_key("p"), Some(Op::Toggle));
        assert_eq!(op_for_key(","), Some(Op::Step(-1)));
        assert_eq!(op_for_key("UP"), Some(Op::Seek(60.0)));
        assert_eq!(op_for_key("Shift+["), Some(Op::SpeedMul(0.5)));
        assert_eq!(op_for_key("BS"), Some(Op::SpeedSet(1.0)));
        assert_eq!(op_for_key("q"), None);
        // 0.25x is `{` twice, back to 1 with Backspace; mpv's range holds
        let s = speed_after(speed_after(1.0, Op::SpeedMul(0.5)), Op::SpeedMul(0.5));
        assert!((s - 0.25).abs() < 1e-9);
        assert_eq!(speed_after(s, Op::SpeedSet(1.0)), 1.0);
        assert_eq!(speed_after(80.0, Op::SpeedMul(2.0)), SPEED_MAX);
        assert_eq!(speed_after(3.0, Op::Toggle), 3.0);
    }

    #[test]
    fn frames_seconds_and_the_last_frame() {
        assert_eq!(frame_of(4.0, 24.0), 96);
        assert_eq!(frame_of(secs_of(97, 23.976), 23.976), 97);
        assert_eq!(last_frame(10.0, 24.0), 239);
        assert_eq!(last_frame(0.0, 24.0), 0);
    }

    #[test]
    fn the_ab_loop_cycles_whole_a_ab_whole() {
        let l = AbLoop::default();
        assert_eq!(l.range(239), (0, 239));
        let a = l.next(48);
        assert_eq!(a, AbLoop::A(48));
        assert_eq!(a.range(239), (48, 239));
        assert_eq!(a.next(144), AbLoop::Ab(48, 144));
        assert_eq!(a.next(10), AbLoop::Ab(10, 48), "B before A swaps them");
        assert_eq!(a.next(48), AbLoop::Ab(48, 49));
        assert_eq!(AbLoop::Ab(48, 144).next(5), AbLoop::Whole);
        assert_eq!(AbLoop::Ab(48, 500).range(239), (48, 239));
    }

    #[test]
    fn drops_sum_per_rise_a_fall_is_a_restart() {
        let mut d = DropSum::default();
        assert_eq!(d.read(2), 2, "the first read counts whole");
        assert_eq!(d.read(2), 0);
        assert_eq!(d.read(5), 3);
        assert_eq!(d.read(1), 1, "a fall: mpv restarted its count");
        assert_eq!(d.total, 6);
    }

    #[test]
    fn a_core_steps_forward_and_seeks_back_or_far() {
        assert_eq!(move_for(10, 10), Move::There);
        assert_eq!(move_for(10, 11), Move::Step);
        assert_eq!(move_for(10, 10 + STEP_MAX), Move::Step);
        assert_eq!(move_for(10, 11 + STEP_MAX), Move::Seek);
        assert_eq!(move_for(10, 9), Move::Seek);
        assert_eq!(spread(&[Some(4), Some(6), Some(5)]), Some(2));
        assert_eq!(spread(&[Some(4), None]), None);
    }

    #[test]
    fn a_pick_is_one_line_of_tab_fields() {
        let clip = Clip {
            path: "/trial/crf28.mkv".into(),
            label: "CRF 28\t19 MB".into(),
        };
        assert_eq!(
            pick_line(2, &Pick::Tile { tile: 3, clip }),
            "2\t3\tCRF 28 19 MB\t/trial/crf28.mkv"
        );
        assert_eq!(pick_line(1, &Pick::Same), "1\tsame");
    }

    #[test]
    fn screens_split_at_blank_lines_and_labels_follow_the_tab() {
        let text =
            "src.mkv\tsource\ncrf22.mkv\tCRF 22  41 MB  VMAF p1 94.1\n\n\nsrc.mkv\nb/crf28.mkv\t\n";
        let s = parse(text, None, 6, all).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(labels(&s[0]), ["source", "CRF 22  41 MB  VMAF p1 94.1"]);
        // no tab, or an empty label: the file's name
        assert_eq!(labels(&s[1]), ["src.mkv", "crf28.mkv"]);
        assert_eq!(plate_label(0, &s[0][0]), "REF  source");
        assert_eq!(plate_label(1, &s[0][1]), "CRF 22  41 MB  VMAF p1 94.1");
    }

    #[test]
    fn a_relative_path_is_read_from_the_lists_folder() {
        let s = parse(
            "a.mkv\tA\n/abs/b.mkv\tB\n",
            Some(Path::new("/lists")),
            6,
            all,
        )
        .unwrap();
        assert_eq!(s[0][0].path, "/lists/a.mkv");
        assert_eq!(s[0][1].path, "/abs/b.mkv");
    }

    #[test]
    fn a_crlf_list_reads_as_a_plain_one() {
        let s = parse(
            "a.mkv\tA\r\nb.mkv\tB\r\n\r\nc.mkv\r\nd.mkv\r\n",
            None,
            6,
            all,
        )
        .unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0][1].label, "B");
        assert_eq!(s[1][1].path, "d.mkv");
    }

    #[test]
    fn each_fault_names_its_line() {
        // one clip on a screen: the screen's first line
        let e = parse("a.mkv\nb.mkv\n\nc.mkv\n\nd.mkv\ne.mkv\n", None, 6, all).unwrap_err();
        assert!(e.starts_with("line 4: screen 2 has 1 clip"), "{e}");
        // a last screen of one clip
        let e = parse("a.mkv\nb.mkv\n\nc.mkv\n", None, 6, all).unwrap_err();
        assert!(e.starts_with("line 4: screen 2 has 1 clip"), "{e}");
        // more than the cap: the first clip past it
        let seven = "1.mkv\n2.mkv\n3.mkv\n4.mkv\n5.mkv\n6.mkv\n7.mkv\n";
        let e = parse(seven, None, 6, all).unwrap_err();
        assert!(
            e.starts_with("line 7: screen 1 has more than 6 clips"),
            "{e}"
        );
        let e = parse("1.mkv\n2.mkv\n3.mkv\n", None, 2, all).unwrap_err();
        assert!(
            e.starts_with("line 3: screen 1 has more than 2 clips"),
            "{e}"
        );
        // a missing file
        let only_a = |p: &str| p.ends_with("a.mkv");
        let e = parse("a.mkv\nmissing.mkv\tX\n", None, 6, only_a).unwrap_err();
        assert_eq!(e, "line 2: no such file: missing.mkv");
        // a URL
        let e = parse("a.mkv\nhttps://h/x.mkv\n", None, 6, all).unwrap_err();
        assert!(
            e.starts_with("line 2: https://h/x.mkv: clip screens take files"),
            "{e}"
        );
        // nothing at all
        assert!(parse("\n\n", None, 6, all)
            .unwrap_err()
            .contains("no screen"));
    }

    #[test]
    fn zoom_keys_are_mpvs_and_the_point_under_the_cursor_stays() {
        assert_eq!(view_op_for_key("Alt++"), Some(ViewOp::Zoom(0.1)));
        assert_eq!(view_op_for_key("Alt+Shift++"), Some(ViewOp::Zoom(0.1)));
        assert_eq!(view_op_for_key("Alt+-"), Some(ViewOp::Zoom(-0.1)));
        assert_eq!(view_op_for_key("Alt+BS"), Some(ViewOp::Reset));
        assert_eq!(view_op_for_key("+"), None);
        assert_eq!(fit_size(1280.0, 720.0, 16.0 / 9.0), (1280.0, 720.0));
        assert_eq!(fit_size(1000.0, 1000.0, 2.0), (1000.0, 500.0));
        assert_eq!(fit_size(1000.0, 400.0, 2.0), (800.0, 400.0));
        // the picture's point under the cursor before and after: at / (fit * 2^z) - pan
        let (fit, at) = (640.0_f64, 200.0_f64);
        let under = |pan: f64, z: f64| at / (fit * z.exp2()) - pan;
        let mut pan = 0.0;
        for (from, to) in [(0.0, 1.0), (1.0, 2.0), (2.0, 0.5)] {
            let p = pan_about(pan, from, to, at, fit);
            assert!(
                (under(p, to) - under(pan, from)).abs() < 1e-12,
                "{from} -> {to}"
            );
            pan = p;
        }
        // about the centre nothing pans
        assert_eq!(pan_about(0.0, 0.0, 1.0, 0.0, fit), 0.0);
        // a drag of 100 px at 2x moves the picture 100 px: pan in units of the 1280 px picture
        assert!((pan_by(0.0, 1.0, 100.0, fit) - 100.0 / 1280.0).abs() < 1e-12);
    }
}
