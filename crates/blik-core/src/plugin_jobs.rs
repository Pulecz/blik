//! The `i` overlay's plugins off the window thread (T-210). With all five picture plugins on, a
//! new picture cost the window thread 52-105 ms in the frame that showed it (B-68: tilt 33-85,
//! assess 11-16, colours ~5, screenshot and histogram 1-3), and the shake / phone plugins read the
//! file's EXIF there too. [`Jobs`] runs them on two worker threads and hands each result back on
//! its own, as soon as it is ready; the front-end shows a line when its result comes.
//!
//! - **Two lanes, each with its own [`Runtime`]:** the slow lane runs tilt only, the fast lane the
//!   rest in [`Kind::ALL`]'s order, so every line but tilt's is there in about 25 ms and tilt's at
//!   its own 33-85 ms. Each lane has its own engine because the plugins' deadline bumps the
//!   engine's epoch (`Runtime::guarded`): one shared engine would trap the other lane's call too.
//! - **Drop policy (written down, rust_lesson_learned "silent drops are a policy"):** a want for a
//!   new picture drops every job still queued for the old one; a job already running finishes,
//!   and [`Jobs::take`] drops its result. A late result for a picture already left would otherwise
//!   replace the shown picture's own stored line, and since that kind was already asked for the
//!   shown picture, the line would never come back.
//! - **The window thread never waits:** [`Jobs::want`] locks a lane's queue only to push new jobs
//!   (once per picture and plugin), [`Jobs::take`] only drains a channel.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::playlist::ItemId;
use crate::plugin::{Histogram, Runtime, Swatch};
use crate::{stats, Frames};

/// One of the overlay's plugins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Tilt,
    Shake,
    Phone,
    Histogram,
    Screenshot,
    Colours,
    Assess,
    Brisque,
}

impl Kind {
    /// The order jobs are queued in: tilt first (the slow lane's only kind), then the EXIF reads,
    /// then the picture plugins from the fastest.
    pub const ALL: [Kind; 8] = [
        Kind::Tilt,
        Kind::Shake,
        Kind::Phone,
        Kind::Histogram,
        Kind::Screenshot,
        Kind::Colours,
        Kind::Assess,
        Kind::Brisque,
    ];

    fn lane(self) -> usize {
        match self {
            Kind::Tilt => 0,
            _ => 1,
        }
    }

    /// Whether the kind reads the decoded picture (the rest read only the file's EXIF).
    fn reads_pixels(self) -> bool {
        !matches!(self, Kind::Shake | Kind::Phone)
    }
}

/// A plugin's result, in the shape the overlay stores.
#[derive(Debug)]
pub enum Value {
    /// The tilt line, `None` when the picture is level.
    Tilt(Result<Option<String>, String>),
    /// The shake-risk line, empty when there is no risk.
    Shake(Result<String, String>),
    /// The phone-processing line, empty for a camera.
    Phone(Result<String, String>),
    Histogram(Result<Histogram, String>),
    /// The screenshot line (a camera's EXIF in the file means a photo whatever the pixels say).
    Screenshot(Result<Option<String>, String>),
    Colours(Result<Vec<Swatch>, String>),
    /// The assess line.
    Assess(Result<String, String>),
    /// The BRISQUE line.
    Brisque(Result<String, String>),
}

/// A finished job: the picture it was for, its result, and the `--verbose` line (without the
/// `blik: ` prefix) in the shape the plugins printed before T-210.
#[derive(Debug)]
pub struct Done {
    pub id: ItemId,
    pub value: Value,
    pub log: String,
}

/// The picture a set of jobs reads: its decoded frames (shared with the read-ahead, never copied;
/// `None` while it decodes, so only the EXIF kinds can run) and its file, whose EXIF is read once
/// for every job that needs it.
struct Picture {
    id: ItemId,
    frames: Option<Arc<Frames>>,
    path: Option<PathBuf>,
    exif: OnceLock<String>,
}

impl Picture {
    fn exif(&self) -> &str {
        self.exif.get_or_init(|| {
            self.path
                .as_deref()
                .map(stats::exif_fields)
                .unwrap_or_default()
        })
    }
}

struct Queue {
    jobs: VecDeque<(Arc<Picture>, Kind)>,
    quit: bool,
}

struct Lane {
    queue: Arc<(Mutex<Queue>, Condvar)>,
    /// Its thread, and what hangs up when the thread ends.
    thread: Option<(JoinHandle<()>, Receiver<()>)>,
}

/// How long the end of the window waits for a plugin that is running: their own deadline is shorter, so this is for one
/// that got past it (T-575).
const LAST_WAIT: Duration = Duration::from_millis(if cfg!(test) { 300 } else { 5000 });

/// The overlay's plugin workers. Owned by the window thread; dropping it stops both lanes (a job
/// that is running finishes first, bounded by the plugins' deadline).
pub struct Jobs {
    lanes: Vec<Lane>,
    results: Receiver<Done>,
    /// The picture the last jobs were asked for, and which kinds were asked for it.
    asked: Option<(ItemId, Vec<Kind>)>,
}

impl Jobs {
    /// Start both lanes. `wake` runs after each result is sent: a front-end passes a repaint
    /// request, so the line shows in the next frame.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self::with_runner(wake, run)
    }

    /// As [`Jobs::new`] with the plugins replaced by `runner` (tests).
    fn with_runner(
        wake: impl Fn() + Send + Sync + 'static,
        runner: fn(&Result<Runtime, String>, &Picture, Kind) -> Done,
    ) -> Self {
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        let (tx, results) = mpsc::channel();
        let lanes = (0..2)
            .map(|k| {
                let queue = Arc::new((
                    Mutex::new(Queue {
                        jobs: VecDeque::new(),
                        quit: false,
                    }),
                    Condvar::new(),
                ));
                let (q, tx, wake) = (Arc::clone(&queue), tx.clone(), Arc::clone(&wake));
                let (alive, ended) = mpsc::channel();
                let thread = std::thread::Builder::new()
                    .name(format!("blik-plugins-{k}"))
                    .spawn(move || {
                        let _alive: Sender<()> = alive;
                        lane_loop(&q, &tx, &*wake, runner);
                    })
                    .ok()
                    .map(|t| (t, ended));
                Lane { queue, thread }
            })
            .collect();
        Self {
            lanes,
            results,
            asked: None,
        }
    }

    /// The overlay wants `kinds` for picture `id`, whose frames are `frames` (`None` while it
    /// decodes: a kind that reads pixels waits for a later want) and whose file is `path` (`None`
    /// for a URL: the EXIF kinds are not asked). A kind already asked for this picture is not asked
    /// again; a new picture drops every job still queued for the one before (the module's drop
    /// policy).
    pub fn want(
        &mut self,
        id: ItemId,
        frames: Option<&Arc<Frames>>,
        path: Option<&Path>,
        kinds: &[Kind],
    ) {
        if self.asked.as_ref().map(|(i, _)| *i) != Some(id) {
            for lane in &self.lanes {
                lock(&lane.queue.0).jobs.clear();
            }
            self.asked = Some((id, Vec::new()));
        }
        let Some((_, asked)) = self.asked.as_mut() else {
            return;
        };
        let new: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|k| kinds.contains(k) && !asked.contains(k))
            .filter(|k| {
                if k.reads_pixels() {
                    frames.is_some()
                } else {
                    path.is_some()
                }
            })
            .collect();
        if new.is_empty() {
            return;
        }
        asked.extend(&new);
        let pic = Arc::new(Picture {
            id,
            frames: frames.map(Arc::clone),
            path: path.map(Path::to_path_buf),
            exif: OnceLock::new(),
        });
        for (k, lane) in self.lanes.iter().enumerate() {
            let mine: Vec<Kind> = new.iter().copied().filter(|n| n.lane() == k).collect();
            if mine.is_empty() {
                continue;
            }
            let mut q = lock(&lane.queue.0);
            q.jobs
                .extend(mine.into_iter().map(|n| (Arc::clone(&pic), n)));
            lane.queue.1.notify_one();
        }
    }

    /// The results finished since the last call for the picture last asked, oldest first; a
    /// result for any other picture is dropped (the module's drop policy). Never blocks.
    pub fn take(&self) -> Vec<Done> {
        let asked = self.asked.as_ref().map(|(i, _)| *i);
        self.results
            .try_iter()
            .filter(|d| Some(d.id) == asked)
            .collect()
    }
}

impl Drop for Jobs {
    fn drop(&mut self) {
        for lane in &self.lanes {
            let mut q = lock(&lane.queue.0);
            q.quit = true;
            q.jobs.clear();
            lane.queue.1.notify_one();
        }
        let until = Instant::now() + LAST_WAIT;
        for lane in &mut self.lanes {
            let Some((t, ended)) = lane.thread.take() else {
                continue;
            };
            let left = until.saturating_duration_since(Instant::now());
            match ended.recv_timeout(left) {
                Err(RecvTimeoutError::Timeout) => {
                    eprintln!("blik: a plugin still runs, not waited for");
                }
                _ => drop(t.join()), // a lane that panicked has nothing left to stop
            }
        }
    }
}

fn lock(m: &Mutex<Queue>) -> std::sync::MutexGuard<'_, Queue> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn lane_loop(
    queue: &(Mutex<Queue>, Condvar),
    tx: &Sender<Done>,
    wake: &(dyn Fn() + Send + Sync),
    runner: fn(&Result<Runtime, String>, &Picture, Kind) -> Done,
) {
    // Each lane its own runtime (the module's note on the epoch); built on the lane, so the window
    // thread never pays for it. Cheap: a plugin compiles at its first call.
    let rt = Runtime::new().map_err(|e| e.to_string());
    loop {
        let (pic, kind) = {
            let mut q = lock(&queue.0);
            loop {
                if q.quit {
                    return;
                }
                if let Some(job) = q.jobs.pop_front() {
                    break job;
                }
                q = queue
                    .1
                    .wait(q)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        };
        let done = runner(&rt, &pic, kind);
        drop(pic);
        if tx.send(done).is_err() {
            return; // the window is gone
        }
        wake();
    }
}

/// Run one plugin on `pic`.
fn run(rt: &Result<Runtime, String>, pic: &Picture, kind: Kind) -> Done {
    let t = Instant::now();
    let (value, log) = match (kind, pic.frames.as_ref()) {
        (Kind::Shake, _) => {
            let res = with(rt, |rt| rt.shake(pic.exif()).map(|o| o.value));
            let log = format!("plugin shake {res:?}");
            (Value::Shake(res), log)
        }
        (Kind::Phone, _) => {
            let res = with(rt, |rt| rt.phone(pic.exif()).map(|o| o.value));
            let log = format!("plugin phone {res:?}");
            (Value::Phone(res), log)
        }
        (_, Some(f)) => picture_kind(rt, pic, kind, &f.frames[0].image, t),
        // `want` queues a pixel kind only with frames; still an answer, never a panic
        (_, None) => fail(kind, "the picture is not decoded"),
    };
    Done {
        id: pic.id,
        value,
        log,
    }
}

/// `kind`'s answer when it cannot run: the error as its value and its log line.
fn fail(kind: Kind, why: &str) -> (Value, String) {
    let e = why.to_string();
    let log = format!("plugin {kind:?} Err({e:?})");
    let value = match kind {
        Kind::Tilt => Value::Tilt(Err(e)),
        Kind::Shake => Value::Shake(Err(e)),
        Kind::Phone => Value::Phone(Err(e)),
        Kind::Histogram => Value::Histogram(Err(e)),
        Kind::Screenshot => Value::Screenshot(Err(e)),
        Kind::Colours => Value::Colours(Err(e)),
        Kind::Assess => Value::Assess(Err(e)),
        Kind::Brisque => Value::Brisque(Err(e)),
    };
    (value, log)
}

/// A plugin that reads the decoded picture `img`.
fn picture_kind(
    rt: &Result<Runtime, String>,
    pic: &Picture,
    kind: Kind,
    img: &crate::DecodedImage,
    t: Instant,
) -> (Value, String) {
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    match kind {
        Kind::Histogram => {
            let res = with(rt, |rt| rt.histogram(img).map(|o| o.value));
            let err = res
                .as_ref()
                .err()
                .map(|e| format!(" ({e})"))
                .unwrap_or_default();
            let log = format!("plugin histogram {:.1} ms{err}", ms(t));
            (Value::Histogram(res), log)
        }
        Kind::Colours => {
            let res = with(rt, |rt| rt.colours(img).map(|o| o.value));
            let log = format!("plugin colours {:.1} ms {res:?}", ms(t));
            (Value::Colours(res), log)
        }
        Kind::Screenshot => {
            let camera = stats::camera_exif(pic.exif());
            let res = with(rt, |rt| rt.screenshot(img).map(|o| o.value));
            let hint = res.as_ref().map(|s| s.line(camera)).map_err(String::clone);
            let log = format!(
                "plugin screenshot {:.1} ms {res:?} camera {camera} {hint:?}",
                ms(t)
            );
            (Value::Screenshot(hint), log)
        }
        Kind::Tilt => {
            let res = with(rt, |rt| rt.tilt(img).map(|o| o.value));
            let hint = res.as_ref().map(|t| t.line()).map_err(String::clone);
            let log = format!("plugin tilt {:.1} ms {res:?} {hint:?}", ms(t));
            (Value::Tilt(hint), log)
        }
        Kind::Assess => {
            let res = with(rt, |rt| rt.assess(img).map(|o| o.value.line()));
            let log = format!("plugin assess {:.1} ms {res:?}", ms(t));
            (Value::Assess(res), log)
        }
        Kind::Brisque => {
            let res = with(rt, |rt| {
                rt.brisque(img)
                    .map(|o| crate::plugin::brisque_line(o.value))
            });
            let log = format!("plugin brisque {:.1} ms {res:?}", ms(t));
            (Value::Brisque(res), log)
        }
        Kind::Shake | Kind::Phone => fail(kind, "an EXIF plugin reads no pixels"),
    }
}

fn with<T, E: std::fmt::Display>(
    rt: &Result<Runtime, String>,
    f: impl FnOnce(&Runtime) -> Result<T, E>,
) -> Result<T, String> {
    match rt {
        Ok(rt) => f(rt).map_err(|e| e.to_string()),
        Err(e) => Err(e.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{poll_some, PATIENCE};
    use crate::{DecodedImage, Frame};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Condvar;

    fn frames(w: u32, h: u32) -> Arc<Frames> {
        Arc::new(Frames {
            frames: vec![Frame {
                image: DecodedImage {
                    width: w,
                    height: h,
                    rgba: vec![128; (w * h * 4) as usize],
                },
                delay_ms: 0,
            }],
            damage: None,
            colour: None,
        })
    }

    /// Wait until `n` results have come, collecting them.
    fn collect(jobs: &Jobs, n: usize) -> Vec<Done> {
        let mut out = Vec::new();
        let start = Instant::now();
        while out.len() < n && start.elapsed() < PATIENCE {
            out.extend(jobs.take());
            std::thread::sleep(Duration::from_millis(2));
        }
        out
    }

    /// Holds a worker of a test until the test opens it, where a sleep would only hope to be long enough.
    struct Gate(Mutex<bool>, Condvar);

    impl Gate {
        const fn new() -> Gate {
            Gate(Mutex::new(false), Condvar::new())
        }

        fn open(&self) {
            *self.0.lock().unwrap() = true;
            self.1.notify_all();
        }

        fn wait(&self) {
            let shut = self.0.lock().unwrap();
            drop(
                self.1
                    .wait_timeout_while(shut, PATIENCE, |open| !*open)
                    .unwrap(),
            );
        }
    }

    /// A stand-in for the plugins: tilt sleeps 150 ms, the others answer at once.
    fn slow_tilt(_rt: &Result<Runtime, String>, pic: &Picture, kind: Kind) -> Done {
        if kind == Kind::Tilt {
            std::thread::sleep(Duration::from_millis(150));
        }
        Done {
            id: pic.id,
            value: Value::Shake(Ok(format!("{kind:?}"))),
            log: format!("{kind:?}"),
        }
    }

    fn kind_of(d: &Done) -> String {
        d.log.clone()
    }

    #[test]
    fn each_result_comes_on_its_own_and_tilt_does_not_hold_the_rest() {
        static TILT: Gate = Gate::new();
        fn held_tilt(rt: &Result<Runtime, String>, pic: &Picture, kind: Kind) -> Done {
            if kind == Kind::Tilt {
                TILT.wait();
            }
            slow_tilt(rt, pic, kind)
        }
        let mut jobs = Jobs::with_runner(|| {}, held_tilt);
        let file = crate::testutil::temp_root().join("blik-plugin-jobs-no-such-file.jpg");
        jobs.want(1, Some(&frames(8, 8)), Some(&file), &Kind::ALL);
        // the seven fast kinds come while tilt still runs on its own lane
        let first = collect(&jobs, 7);
        let names: Vec<String> = first.iter().map(kind_of).collect();
        assert_eq!(names.len(), 7, "{names:?}");
        assert!(!names.contains(&"Tilt".to_string()), "{names:?}");
        assert_eq!(
            names,
            [
                "Shake",
                "Phone",
                "Histogram",
                "Screenshot",
                "Colours",
                "Assess",
                "Brisque"
            ],
            "the fast lane keeps Kind::ALL's order"
        );
        TILT.open();
        let tilt = collect(&jobs, 1);
        assert_eq!(tilt.iter().map(kind_of).collect::<Vec<_>>(), ["Tilt"]);
        assert!(tilt.iter().all(|d| d.id == 1));
    }

    #[test]
    fn a_kind_is_asked_once_per_picture() {
        let mut jobs = Jobs::with_runner(|| {}, slow_tilt);
        let f = frames(8, 8);
        jobs.want(7, Some(&f), None, &[Kind::Histogram]);
        jobs.want(7, Some(&f), None, &[Kind::Histogram]);
        jobs.want(7, Some(&f), None, &[Kind::Histogram, Kind::Colours]);
        let got = collect(&jobs, 2);
        std::thread::sleep(Duration::from_millis(50));
        let more = jobs.take();
        let mut names: Vec<String> = got.iter().map(kind_of).collect();
        names.sort();
        assert_eq!(names, ["Colours", "Histogram"]);
        assert!(more.is_empty(), "asked twice: {more:?}");
    }

    static RAN: Mutex<Vec<ItemId>> = Mutex::new(Vec::new());
    static ASKED: Gate = Gate::new();

    /// As `slow_tilt`, held until `ASKED` opens, and each picture a job ran for is noted in `RAN` (this
    /// one test's).
    fn noted_tilt(rt: &Result<Runtime, String>, pic: &Picture, kind: Kind) -> Done {
        RAN.lock().unwrap().push(pic.id);
        ASKED.wait();
        slow_tilt(rt, pic, kind)
    }

    #[test]
    fn a_new_picture_drops_the_old_ones_queued_jobs_and_late_results() {
        // tilt is the slow lane's only kind: with picture 1's tilt running, picture 2's tilt is
        // queued behind it; picture 3 drops picture 2's queued tilt before it starts, and picture
        // 1's result, finished after picture 3 was asked, never comes out of take
        let mut jobs = Jobs::with_runner(|| {}, noted_tilt);
        let f = frames(8, 8);
        jobs.want(1, Some(&f), None, &[Kind::Tilt]);
        poll_some(|| (!RAN.lock().unwrap().is_empty()).then_some(()))
            .expect("picture 1's tilt runs");
        jobs.want(2, Some(&f), None, &[Kind::Tilt]);
        jobs.want(3, Some(&f), None, &[Kind::Tilt]);
        ASKED.open();
        let got = collect(&jobs, 1);
        std::thread::sleep(Duration::from_millis(200));
        let ids: Vec<ItemId> = got.iter().chain(jobs.take().iter()).map(|d| d.id).collect();
        assert_eq!(ids, [3], "only the picture last asked comes out");
        assert_eq!(
            *RAN.lock().unwrap(),
            [1, 3],
            "picture 2's queued job never ran"
        );
    }

    #[test]
    fn pixel_kinds_wait_for_the_frames_and_a_url_has_no_exif_kinds() {
        let mut jobs = Jobs::with_runner(|| {}, slow_tilt);
        let file = crate::testutil::temp_root().join("blik-plugin-jobs-no-such-file.jpg");
        // decoding: only the EXIF kinds can run
        jobs.want(4, None, Some(&file), &Kind::ALL);
        let mut first: Vec<String> = collect(&jobs, 2).iter().map(kind_of).collect();
        first.sort();
        assert_eq!(first, ["Phone", "Shake"]);
        // decoded: the six pixel kinds follow, the EXIF ones are not asked twice
        jobs.want(4, Some(&frames(8, 8)), Some(&file), &Kind::ALL);
        let mut rest: Vec<String> = collect(&jobs, 6).iter().map(kind_of).collect();
        rest.sort();
        assert_eq!(
            rest,
            [
                "Assess",
                "Brisque",
                "Colours",
                "Histogram",
                "Screenshot",
                "Tilt"
            ]
        );
        // a URL picture (no file): the EXIF kinds are never asked
        jobs.want(
            9,
            Some(&frames(8, 8)),
            None,
            &[Kind::Shake, Kind::Phone, Kind::Colours],
        );
        let url: Vec<String> = collect(&jobs, 1).iter().map(kind_of).collect();
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(url, ["Colours"]);
        assert!(jobs.take().is_empty());
    }

    #[test]
    fn wake_runs_once_per_result() {
        static WAKES: AtomicUsize = AtomicUsize::new(0);
        let mut jobs = Jobs::with_runner(
            || {
                WAKES.fetch_add(1, Ordering::SeqCst);
            },
            slow_tilt,
        );
        jobs.want(
            1,
            Some(&frames(8, 8)),
            None,
            &[Kind::Histogram, Kind::Assess],
        );
        let got = collect(&jobs, 2);
        assert_eq!(got.len(), 2);
        // the wake follows its result
        poll_some(|| (WAKES.load(Ordering::SeqCst) >= 2).then_some(())).expect("two wakes");
        assert_eq!(WAKES.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn the_real_plugins_answer_on_the_lanes() {
        // the shipped plugins on a grey 64 x 48 picture whose file is missing: every kind answers,
        // none errs with a missing runtime; the EXIF kinds read nothing and say nothing
        let mut jobs = Jobs::new(|| {});
        let file = crate::testutil::temp_root().join("blik-plugin-jobs-no-such-file.jpg");
        jobs.want(5, Some(&frames(64, 48)), Some(&file), &Kind::ALL);
        let got = collect(&jobs, 8);
        assert_eq!(got.len(), 8, "{got:?}");
        assert!(got.iter().all(|d| d.id == 5));
        for d in &got {
            match &d.value {
                Value::Histogram(r) => assert!(r.is_ok(), "{r:?}"),
                Value::Colours(r) => assert!(r.is_ok(), "{r:?}"),
                Value::Screenshot(r) | Value::Tilt(r) => assert!(r.is_ok(), "{r:?}"),
                Value::Assess(r) => assert!(r.is_ok(), "{r:?}"),
                // a flat grey picture has no texture to rate
                Value::Brisque(r) => assert_eq!(r.as_deref(), Ok(crate::plugin::BRISQUE_FLAT)),
                Value::Shake(r) | Value::Phone(r) => {
                    assert_eq!(r.as_deref(), Ok(""), "no EXIF, no line")
                }
            }
        }
    }

    #[test]
    fn dropping_jobs_stops_both_lanes() {
        let mut jobs = Jobs::with_runner(|| {}, slow_tilt);
        jobs.want(1, Some(&frames(8, 8)), None, &[Kind::Tilt]);
        let t = Instant::now();
        drop(jobs);
        assert!(t.elapsed() < PATIENCE, "{:?}", t.elapsed());
    }

    /// T-575: a plugin that never ends does not keep the window from closing.
    #[test]
    fn a_stuck_lane_is_not_waited_for() {
        static STUCK: Gate = Gate::new();
        fn stuck(rt: &Result<Runtime, String>, pic: &Picture, kind: Kind) -> Done {
            STUCK.wait();
            slow_tilt(rt, pic, kind)
        }
        let mut jobs = Jobs::with_runner(|| {}, stuck);
        jobs.want(1, Some(&frames(8, 8)), None, &[Kind::Tilt]);
        let t = Instant::now();
        drop(jobs);
        assert!(t.elapsed() < PATIENCE, "{:?}", t.elapsed());
        STUCK.open();
    }
}
