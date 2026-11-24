//! One transport for a clip screen's tiles (T-217, D-296, DESIGN 27): mpv's transport keys and the
//! socket's pause / seek / step / speed act on every tile at once. An op names a frame; each core walks
//! to it (native steps forward, an exact seek back or far), and a barrier waits until every tile has
//! DRAWN that frame (its position there, a new frame drawn since the op, then drawn once more), never on
//! the position alone, which S29c found lets the cores resume cold. Then every core plays again in one
//! window frame. blik's own A-B loop wraps every tile through the same barrier. Each op prints its
//! spread and time, and each core's drops summed per rise (D-296: reported, not a bar).

use std::time::{Duration, Instant};

use blik_core::clip_screens::{self as cs, AbLoop, DropSum, Move, Op};
use eframe::egui;

use crate::App;

/// The longest a barrier waits before the op is reported unmet and the transport goes on (S29b: the
/// slowest a 4K step back at 6 tiles, 3.2 s in S29c).
const BARRIER_MAX: Duration = Duration::from_secs(6);
/// A command a core has not acted on in this long is sent again.
const RESEND: Duration = Duration::from_secs(3);
/// A pause's snap: the cores settle this long after `pause`, then the furthest frame is the target.
const SNAP: Duration = Duration::from_millis(120);

/// One core's part in the barrier (on its tile, so a moved tile keeps it).
#[derive(Debug, Default)]
pub(crate) struct CoreSync {
    /// The command in flight: the position it was sent from (None: a seek), and when.
    inflight: Option<(Option<i64>, Instant)>,
    /// The frame (by position) last drawn, and whether it was drawn since the op began.
    drawn: Option<i64>,
    drawn_since_op: bool,
    /// Its drops, summed per rise, and the total when the op began.
    drops: DropSum,
    drops_at_op: i64,
    /// The file whose decoder was decided (D-292: HDR in software), and whether it is ready: the
    /// transfer known and, for HDR, `hwdec-current` no. A barrier waits for it.
    decided_for: Option<String>,
    ready: bool,
    /// The core's load count when its screen's file was given: it counts only once past this.
    pub(crate) loads_before: Option<u64>,
    /// T-266 (D-311, D-312): the frame in the core's texture, known by construction: a load's first
    /// frame, a seek's target, then one on per new video frame while `time-pos` and the drops agree
    /// with the count. Only a new video frame moves it (a redraw shows the same frame); None when
    /// not known.
    known: Option<i64>,
    /// Its drops total when `known` was last anchored (a load's first frame, a seek's target).
    drops_at_known: i64,
    /// A seek sent: its target, which the seek's new frame must name.
    expect: Option<i64>,
    /// This op already sent the exact seek that anchors `known` (D-312; any op since D-364).
    anchor_sent: bool,
}

impl CoreSync {
    /// A new file for this core: its old values no longer count.
    pub(crate) fn loading(&mut self, loads: u64) {
        self.loads_before = Some(loads);
        self.drawn = None;
        self.drawn_since_op = false;
        self.inflight = None;
        self.ready = false;
        self.known = None;
        self.expect = None;
    }
}

/// A core's position on the screen's file, None until that file is loaded.
fn pos_of(v: &crate::video::Video, c: &CoreSync, fps: f64) -> Option<i64> {
    if c.loads_before.is_some_and(|n| v.loads() <= n) {
        return None;
    }
    v.time_pos().map(|s| cs::frame_of(s, fps))
}

/// A screen's transport.
#[derive(Debug)]
pub(crate) struct Transport {
    /// What the user asked: playing (true) or paused.
    pub(crate) playing: bool,
    pub(crate) speed: f64,
    pub(crate) ab: AbLoop,
    op: Option<Barrier>,
    /// T-266 (D-311): the frame shown from the tiles' rings, the cores paused elsewhere; None when
    /// every tile shows its core's own frame.
    kept_at: Option<i64>,
}

impl Transport {
    /// A screen is being shown (opened, changed or returned to) and its barrier has not met: its
    /// tiles draw no picture until then, so the frames a core passes on its way (its file's first
    /// frame, a walk) never reach the screen (h129 2c).
    pub(crate) fn showing(&self) -> bool {
        self.op.as_ref().is_some_and(|b| b.name == "show")
    }
}

impl Default for Transport {
    fn default() -> Transport {
        Transport {
            playing: true,
            speed: 1.0,
            ab: AbLoop::Whole,
            op: None,
            kept_at: None,
        }
    }
}

#[derive(Debug)]
struct Barrier {
    name: &'static str,
    /// The frame every tile goes to; None while a pause's snap settles.
    want: Option<i64>,
    /// After the snap, step this many frames from the furthest (`.` while playing).
    then_step: i64,
    t0: Instant,
    snap_at: Option<Instant>,
    /// Play again once every tile shows the frame.
    resume: bool,
}

/// What a screen left behind (the owner, h128): where it was, and how it played.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Leave {
    pub(crate) frame: i64,
    /// It was at its last frame: shown again it starts from its first.
    pub(crate) ended: bool,
    pub(crate) playing: bool,
    pub(crate) speed: f64,
    pub(crate) ab: AbLoop,
}

impl App {
    /// The reference tile's frame rate and position (clip 0 of the screen shown).
    fn clip_ref(&self) -> Option<(f64, Option<i64>, Option<i64>)> {
        let t = self.video_tiles.as_ref()?;
        let tile = t.tiles.iter().find(|x| x.clip == Some(0))?;
        let v = tile.video.as_ref()?;
        if tile.sync.loads_before.is_some_and(|n| v.loads() <= n) {
            return None;
        }
        let fps = v.fps()?;
        let pos = pos_of(v, &tile.sync, fps);
        let last = v.duration().map(|d| cs::last_frame(d, fps));
        Some((fps, pos, last))
    }

    /// The reference's position in seconds, for the socket's `time-pos` on clip screens.
    #[cfg(feature = "ipc")]
    pub(crate) fn clip_time_pos(&self) -> Option<f64> {
        let t = self.video_tiles.as_ref()?;
        let s = t.screens.as_ref()?;
        let tile = t.tiles.iter().find(|x| x.clip == Some(0))?;
        let v = tile.video.as_ref()?;
        // a frame shown from the rings is where the screen is (T-266)
        if let Some(k) = s.tr.kept_at {
            return Some(cs::secs_of(k, v.fps()?));
        }
        v.time_pos()
    }

    /// Whether clip screens are open (their transport takes mpv's transport keys).
    pub(crate) fn clip_transport_on(&self) -> bool {
        self.video_tiles
            .as_ref()
            .is_some_and(|t| t.screens.is_some())
    }

    /// An op from a key or the socket. False without clip screens (the key is the tile's mpv's).
    pub(crate) fn clip_transport(&mut self, op: Op) -> bool {
        if !self.clip_transport_on() {
            return false;
        }
        let (fps, pos, last) = self.clip_ref().unwrap_or((0.0, None, None));
        let verbose = self.verbose;
        let Some(s) = self.video_tiles.as_mut().and_then(|t| t.screens.as_mut()) else {
            return false;
        };
        let tr = &mut s.tr;
        // a key pressed while a barrier runs builds on its target, not on a core still walking there;
        // a frame shown from the rings is where the screen is (T-266)
        let base = tr.op.as_ref().and_then(|b| b.want).or(tr.kept_at).or(pos);
        let clamp = |f: i64| f.clamp(0, last.unwrap_or(i64::MAX));
        match op {
            Op::SpeedMul(_) | Op::SpeedSet(_) => {
                tr.speed = cs::speed_after(tr.speed, op);
                let speed = format!("{:.6}", tr.speed);
                let shown = tr.speed;
                if let Some(t) = self.video_tiles.as_mut() {
                    for tile in &mut t.tiles {
                        if let Some(v) = tile.video.as_ref() {
                            v.set_soon("speed", &speed);
                        }
                    }
                }
                if verbose {
                    println!("blik: clip transport speed {shown:.3}");
                }
                self.status = Some(format!("speed {shown:.2}x"));
                return true;
            }
            Op::Loop => {
                let Some(at) = base else {
                    return true;
                };
                tr.ab = tr.ab.next(at);
                let line = match tr.ab {
                    AbLoop::Whole => "loop: the whole clip".to_string(),
                    AbLoop::A(a) => format!("loop: A at frame {a} (to the end)"),
                    AbLoop::Ab(a, b) => format!("loop: frames {a} to {b}"),
                };
                if verbose {
                    println!("blik: clip transport {line}");
                }
                self.status = Some(line);
                return true;
            }
            _ => {}
        }
        if fps <= 0.0 {
            // the reference has not loaded yet: nothing to aim at
            return true;
        }
        let playing = tr.playing;
        let op_running = tr.op.is_some();
        // T-266 (D-311): a paused step every tile has kept, or holds live, shows at once, nothing sent
        // to mpv
        if let (Op::Step(d), false, false, Some(b)) = (op, playing, op_running, base) {
            if self.clip_show_kept(clamp(b + d), verbose) {
                return true;
            }
        }
        let (name, want, then_step, resume) = match op {
            Op::Toggle if playing => ("pause", None, 0, false),
            Op::Toggle => ("play", base, 0, true),
            Op::Pause(true) => ("pause", None, 0, false),
            Op::Pause(false) => ("play", base, 0, true),
            Op::Step(d) if playing => ("step", None, d, false),
            Op::Step(d) => ("step", base.map(|b| clamp(b + d)), 0, false),
            Op::Seek(secs) => (
                "seek",
                base.map(|b| clamp(b + (secs * fps).round() as i64)),
                0,
                playing,
            ),
            Op::SeekTo(secs) => ("seek", Some(clamp(cs::frame_of(secs, fps))), 0, playing),
            _ => return true,
        };
        if name == "pause" && !playing && !op_running {
            return true;
        }
        if name == "play" && playing && !op_running {
            return true;
        }
        if name == "play" && want.is_none() {
            return true;
        }
        self.clip_op_start(name, want, then_step, resume);
        true
    }

    /// T-266 (D-311): show frame `want` on every clip tile from what it has, its ring or its core's
    /// own frame when the core sits there; false, and nothing changed, when a tile has neither.
    fn clip_show_kept(&mut self, want: i64, verbose: bool) -> bool {
        let t0 = Instant::now();
        let budget = self.tiles_cfg.clip_back_frames_mib;
        let Some(t) = self.video_tiles.as_mut() else {
            return false;
        };
        let has = |x: &crate::video_tiles::Tile| {
            x.video
                .as_ref()
                .is_some_and(|v| x.sync.drawn == Some(want) || v.kept(want))
        };
        let clips = t.tiles.iter().filter(|x| x.clip.is_some());
        if clips.clone().next().is_none() || !clips.clone().all(has) {
            return false;
        }
        let (mut from_ring, mut kept, mut bytes) = (0, 0, 0);
        for tile in t.tiles.iter_mut().filter(|x| x.clip.is_some()) {
            let Some(v) = tile.video.as_mut() else {
                continue;
            };
            if tile.sync.drawn == Some(want) {
                v.show_live();
            } else if v.show_kept(want) {
                from_ring += 1;
            }
            let (k, b) = v.ring_use();
            kept += k;
            bytes += b;
        }
        if let Some(s) = t.screens.as_mut() {
            s.tr.kept_at = (from_ring > 0).then_some(want);
        }
        if verbose {
            // the barrier's own line, so a reader of steps reads both alike; every tile shows `want`
            // by construction
            println!(
                "blik: clip transport step: spread 0 frames, {} ms, frame {want}, kept: {from_ring} \
                 tiles from the ring, {} us",
                t0.elapsed().as_millis(),
                t0.elapsed().as_micros()
            );
            ring_line(kept, bytes, budget);
        }
        true
    }

    /// Start an op: every core paused and its own frame shown again, the barrier armed; `want` None =
    /// a pause's snap.
    pub(crate) fn clip_op_start(
        &mut self,
        name: &'static str,
        want: Option<i64>,
        then_step: i64,
        resume: bool,
    ) {
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        for tile in &mut t.tiles {
            if tile.clip.is_none() {
                continue;
            }
            if let Some(v) = tile.video.as_mut() {
                v.set_soon("pause", "yes");
                v.show_live();
            }
            tile.sync.anchor_sent = false;
            tile.sync.inflight = None;
            tile.sync.drawn_since_op = false;
            tile.sync.drops_at_op = tile.sync.drops.total;
        }
        let Some(s) = t.screens.as_mut() else {
            return;
        };
        s.tr.playing = resume;
        s.tr.kept_at = None;
        let now = Instant::now();
        s.tr.op = Some(Barrier {
            name,
            want,
            then_step,
            t0: now,
            snap_at: want.is_none().then_some(now + SNAP),
            resume,
        });
    }

    /// What the screen shown leaves behind, for its return (the owner, h128).
    pub(crate) fn clip_leave(&self) -> Option<Leave> {
        let s = self.video_tiles.as_ref()?.screens.as_ref()?;
        let (_, pos, last) = self.clip_ref()?;
        let frame =
            s.tr.op
                .as_ref()
                .and_then(|b| b.want)
                .or(s.tr.kept_at)
                .or(pos)?;
        Some(Leave {
            frame,
            ended: last.is_some_and(|l| frame >= l) && s.tr.ab == AbLoop::Whole && !s.tr.playing,
            playing: s.tr.playing,
            speed: s.tr.speed,
            ab: s.tr.ab,
        })
    }

    /// Each frame while clip screens are open, after the tiles drew: the drawn frames, HDR on software
    /// (D-292), the barrier, the loop's wrap.
    pub(crate) fn clip_transport_frame(&mut self, ctx: &egui::Context) {
        if !self.clip_transport_on() {
            return;
        }
        let verbose = self.verbose;
        let budget = self.tiles_cfg.clip_back_frames_mib;
        let Some((fps, ref_pos, last)) = self.clip_ref() else {
            ctx.request_repaint_after(Duration::from_millis(20));
            return;
        };
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        let clips = t.tiles.iter().filter(|x| x.clip.is_some()).count();
        // what each core drew this frame, and an HDR file's decoder (D-292)
        for tile in &mut t.tiles {
            if tile.clip.is_none() {
                continue;
            }
            let Some(v) = tile.video.as_mut() else {
                continue;
            };
            v.ring_fit(budget, clips);
            let pos = pos_of(v, &tile.sync, fps);
            let drew = v.take_drawn();
            if let Some(d) = v.drops() {
                tile.sync.drops.read(d);
            }
            // D-312: mpv sets `time-pos` before it queues that frame (player/video.c write_video), so a
            // redraw of the frame before can render while `time-pos` already names the next one. A
            // frame's number is taken only when a new video frame renders, and only where it is known
            // by construction; the ring keeps it then
            if v.take_new_frame() {
                let c = &mut tile.sync;
                let was = c.known;
                let anchor = if let Some(e) = c.expect {
                    let hit = pos == Some(e);
                    if hit {
                        c.expect = None;
                    }
                    hit.then_some(e)
                } else {
                    None
                };
                let since = c.drops.total - c.drops_at_known;
                c.known = if anchor.is_some() {
                    c.drops_at_known = c.drops.total;
                    anchor
                } else if c.expect.is_some() {
                    None
                } else {
                    was.filter(|&n| cs::count_holds(n + 1, pos, since))
                        .map(|n| n + 1)
                };
                if let Some(k) = c.known {
                    v.keep(k);
                } else if let (Some(n), true) = (was, verbose) {
                    println!(
                        "blik: clip tile {} frame count stopped after frame {n} (time-pos {pos:?}, \
                         {since} drops)",
                        tile.n
                    );
                }
            }
            // what the core drew names the frame known; only with none known, `time-pos` (D-296)
            if drew {
                let c = &mut tile.sync;
                let at = if c.known.is_some() {
                    c.known
                } else if v.seeking() {
                    None
                } else {
                    pos
                };
                if at.is_some() {
                    c.drawn = at;
                    c.drawn_since_op = true;
                }
            }
            if !tile.sync.ready && pos.is_some() {
                let path = tile.files.first().cloned();
                let hdr = v.hdr();
                if hdr.is_some() && tile.sync.decided_for != path {
                    if hdr == Some(true) {
                        v.set_soon("hwdec", "no");
                    }
                    if verbose {
                        let way = if hdr == Some(true) {
                            "HDR, in software"
                        } else {
                            "SDR"
                        };
                        println!("blik: clip tile {} decoder: {way} (D-292)", tile.n);
                    }
                    tile.sync.decided_for = path;
                }
                let software = v.hwdec_current().as_deref() == Some("no");
                tile.sync.ready = hdr.is_some() && (hdr == Some(false) || software);
            }
        }
        let Some(s) = t.screens.as_mut() else {
            return;
        };
        let Some(b) = s.tr.op.as_mut() else {
            // T-266: a tile that lost the frame shown from the rings (a zoom, a new size) walks there
            if let Some(k) = s.tr.kept_at {
                let lost = t.tiles.iter().filter(|x| x.clip.is_some()).find(|x| {
                    x.video
                        .as_ref()
                        .is_some_and(|v| v.showing_kept() != Some(k) && x.sync.drawn != Some(k))
                });
                if let Some(x) = lost {
                    if verbose {
                        println!(
                            "blik: clip transport: tile {} lost kept frame {k} (drawn {:?})",
                            x.n, x.sync.drawn
                        );
                    }
                    self.clip_op_start("step", Some(k), 0, false);
                }
                return;
            }
            // playing: the loop wraps every tile at B through the barrier
            if s.tr.playing {
                if let (Some(at), Some(last)) = (ref_pos, last) {
                    let (a, end) = s.tr.ab.range(last);
                    if at >= end {
                        self.clip_op_start("loop", Some(a), 0, true);
                    }
                }
                ctx.request_repaint_after(Duration::from_millis(10));
            }
            return;
        };
        ctx.request_repaint();
        if b.want.is_none() {
            if b.snap_at.is_some_and(|at| Instant::now() < at) {
                return;
            }
            let furthest = t
                .tiles
                .iter()
                .filter(|x| x.clip.is_some())
                .filter_map(|x| pos_of(x.video.as_ref()?, &x.sync, fps))
                .max();
            let Some(f) = furthest else {
                return;
            };
            b.want = Some((f + b.then_step).clamp(0, last.unwrap_or(i64::MAX)));
            for tile in &mut t.tiles {
                tile.sync.drawn_since_op = false;
            }
        }
        let Some(want) = b.want else {
            return;
        };
        let mut all = true;
        let mut at = Vec::new();
        for tile in &mut t.tiles {
            if tile.clip.is_none() {
                continue;
            }
            let Some(v) = tile.video.as_mut() else {
                all = false;
                continue;
            };
            let pos = pos_of(v, &tile.sync, fps);
            at.push(pos);
            let c = &mut tile.sync;
            if !c.ready {
                all = false;
                continue;
            }
            if let Some((from, sent)) = c.inflight {
                let moved = from.is_some() && pos != from;
                let landed = from.is_none() && pos == Some(want) && !v.seeking();
                if moved || landed || sent.elapsed() > RESEND {
                    c.inflight = None;
                }
            }
            if pos == Some(want) && !v.seeking() {
                // D-312: a tile whose frame is unknown is anchored by one exact seek to the frame it is
                // on, whose new frame is that frame by construction: a screen shown, and since D-364 any
                // op, so a count stopped while playing (a late `time-pos`, a drop) fills the ring
                // again from the next pause or step (T-372)
                if c.known.is_none() && !c.anchor_sent && c.inflight.is_none() {
                    let secs = format!("{:.6}", cs::secs_of(want, fps));
                    v.command_soon(&["seek", &secs, "absolute", "exact"]);
                    c.inflight = Some((None, Instant::now()));
                    c.expect = Some(want);
                    c.anchor_sent = true;
                    all = false;
                    continue;
                }
                if c.drawn == Some(want) && c.drawn_since_op {
                    continue;
                }
                all = false;
                // its frame is there: draw it once more, so the frame on screen is the one named
                if c.drawn_since_op || c.drawn == Some(want) {
                    v.redraw();
                    c.drawn_since_op = true;
                }
                continue;
            }
            all = false;
            if c.inflight.is_some() || v.seeking() {
                continue;
            }
            let Some(now) = pos else {
                continue;
            };
            // a screen shown seeks straight to its frame: single steps there would be one more wait
            // each while its tiles stay undrawn; a tile whose frame is unknown seeks too, since a
            // seek's frame is known by construction and a step's is not (D-364, T-372)
            let mv = match cs::move_for(now, want) {
                Move::Step if b.name == "show" || c.known.is_none() => Move::Seek,
                m => m,
            };
            match mv {
                Move::There => {}
                Move::Step => {
                    v.command_soon(&["frame-step"]);
                    c.inflight = Some((Some(now), Instant::now()));
                }
                Move::Seek => {
                    let secs = format!("{:.6}", cs::secs_of(want, fps));
                    v.command_soon(&["seek", &secs, "absolute", "exact"]);
                    c.inflight = Some((None, Instant::now()));
                    // D-312: the seek's new frame is `want`, by an exact seek
                    c.expect = Some(want);
                }
            }
        }
        let waited = b.t0.elapsed();
        if !all && waited < BARRIER_MAX {
            return;
        }
        let (name, resume) = (b.name, b.resume);
        s.tr.op = None;
        // the drops since the op began, per core, read now
        let mut drops = Vec::new();
        for tile in &mut t.tiles {
            if tile.clip.is_none() {
                continue;
            }
            if let Some(d) = tile.video.as_ref().and_then(crate::video::Video::drops) {
                tile.sync.drops.read(d);
            }
            drops.push(tile.sync.drops.total - tile.sync.drops_at_op);
        }
        if resume {
            for tile in &t.tiles {
                if tile.clip.is_some() {
                    if let Some(v) = tile.video.as_ref() {
                        v.set_soon("pause", "no");
                    }
                }
            }
        }
        if verbose {
            let spread = cs::spread(&at).map_or("unknown".to_string(), |s| s.to_string());
            let met = if all { "" } else { " (not met)" };
            println!(
                "blik: clip transport {name}: spread {spread} frames, {} ms{met}, frame {want}",
                waited.as_millis()
            );
            let d: Vec<String> = drops.iter().map(i64::to_string).collect();
            println!("blik: clip drops {name}: {}", d.join(" "));
            let (kept, bytes) = t
                .tiles
                .iter()
                .filter(|x| x.clip.is_some())
                .filter_map(|x| x.video.as_ref().map(crate::video::Video::ring_use))
                .fold((0, 0), |(k, b), (k2, b2)| (k + k2, b + b2));
            ring_line(kept, bytes, budget);
        }
    }
}

/// T-266: the kept frames of every clip tile and their video memory against the budget (`--verbose`).
fn ring_line(kept: usize, bytes: u64, budget_mib: usize) {
    println!(
        "blik: clip ring {kept} frames, {bytes} bytes of {} bytes",
        budget_mib as u64 * 1024 * 1024
    );
}

#[cfg(feature = "ipc")]
impl App {
    /// The window socket on clip screens (T-217): mpv's pause, seek, frame steps and speed act on the
    /// screen, never the focused tile alone. None: not the screen's, the line goes on as before.
    pub(crate) fn clip_socket(
        &mut self,
        line: &str,
        parsed: &Result<blik_core::ipc::IpcCommand, String>,
    ) -> Option<Result<serde_json::Value, String>> {
        use blik_core::ipc::{IpcCommand, Prop, SetProp, ERR_UNAVAILABLE};
        if !self.clip_transport_on() {
            return None;
        }
        let op = match parsed {
            // the screen's position, the reference's, a frame shown from the rings included (T-266);
            // the focused tile's core would answer its own, which a kept frame leaves elsewhere
            Ok(IpcCommand::Get(Prop::Other(n))) if n == "time-pos" => {
                let string = serde_json::from_str::<serde_json::Value>(line)
                    .ok()
                    .and_then(|v| {
                        Some(v.get("command")?.get(0)?.as_str()? == "get_property_string")
                    })
                    .unwrap_or(false);
                return Some(
                    self.clip_time_pos()
                        .map(|secs| {
                            if string {
                                serde_json::json!(format!("{secs:.6}"))
                            } else {
                                serde_json::json!(secs)
                            }
                        })
                        .ok_or_else(|| ERR_UNAVAILABLE.to_string()),
                );
            }
            Ok(IpcCommand::Set(SetProp::Pause(p))) => Op::Pause(*p),
            Ok(IpcCommand::CyclePause) => Op::Toggle,
            Ok(_) => return None,
            Err(_) => {
                let v: serde_json::Value = serde_json::from_str(line).ok()?;
                let args = v.get("command")?.as_array()?;
                let text = |i: usize| args.get(i).and_then(serde_json::Value::as_str);
                let num = |i: usize| {
                    args.get(i)
                        .and_then(|x| x.as_f64().or_else(|| x.as_str()?.parse().ok()))
                };
                match text(0)? {
                    "seek" => {
                        let secs = num(1)?;
                        let flags = text(2).unwrap_or("relative");
                        if flags.contains("percent") {
                            return None;
                        }
                        if flags.contains("absolute") {
                            Op::SeekTo(secs)
                        } else {
                            Op::Seek(secs)
                        }
                    }
                    "frame-step" => Op::Step(1),
                    "frame-back-step" => Op::Step(-1),
                    "set_property" | "set" if text(1) == Some("speed") => Op::SpeedSet(num(2)?),
                    _ => return None,
                }
            }
        };
        self.clip_transport(op);
        Some(Ok(serde_json::Value::Null))
    }
}
