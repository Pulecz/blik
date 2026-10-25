//! S23 (T-125): how fast a libmpv core in software (blik's grid path, D-186) gathers the
//! keyframes of one video for a slideshow in its grid cell.
//!
//!   keyframe-slideshow CLIP [plain|fast] [PX] [THREADS]
//!
//! One process per clip: a paused core with the software renderer (no window, no GPU, no sound),
//! the file loaded at the first point, then a keyframe seek to each next point; every frame is
//! rendered at PX (256) on the long side. Points: (2k + 1) / 16 of the duration, k = 0..7 (S17's).
//! `plain` = the grid core's options; `fast` adds thumbfast's decoder and demuxer options;
//! THREADS sets `vd-lavc-threads` (0 = libmpv's default, one per core; thumbfast takes 2).
//! Prints one JSON line: core_ms, first_ms, ms per frame, t6_ms / t8_ms (from the load), distinct
//! frames (by a hash of the pixels), vmhwm_kb.
use std::ffi::{c_char, c_double, c_int, c_void, CString};
use std::time::Instant;

#[repr(C)]
struct Handle {
    _p: [u8; 0],
}
#[repr(C)]
struct RenderCtx {
    _p: [u8; 0],
}
#[repr(C)]
struct Param {
    kind: c_int,
    data: *mut c_void,
}
#[repr(C)]
struct Event {
    id: c_int,
    error: c_int,
    userdata: u64,
    data: *mut c_void,
}
#[repr(C)]
struct EventProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}
#[repr(C)]
struct FrameInfo {
    flags: u64,
    target_time: i64,
}

#[link(name = "mpv")]
extern "C" {
    fn mpv_create() -> *mut Handle;
    fn mpv_set_option_string(h: *mut Handle, name: *const c_char, data: *const c_char) -> c_int;
    fn mpv_initialize(h: *mut Handle) -> c_int;
    fn mpv_command(h: *mut Handle, args: *mut *const c_char) -> c_int;
    fn mpv_observe_property(h: *mut Handle, id: u64, name: *const c_char, format: c_int) -> c_int;
    fn mpv_wait_event(h: *mut Handle, timeout: c_double) -> *mut Event;
    fn mpv_terminate_destroy(h: *mut Handle);
    fn mpv_render_context_create(rc: *mut *mut RenderCtx, h: *mut Handle, p: *mut Param) -> c_int;
    fn mpv_render_context_update(rc: *mut RenderCtx) -> u64;
    fn mpv_render_context_render(rc: *mut RenderCtx, p: *mut Param) -> c_int;
    fn mpv_render_context_report_swap(rc: *mut RenderCtx);
    fn mpv_render_context_get_info(rc: *mut RenderCtx, p: Param) -> c_int;
    fn mpv_render_context_free(rc: *mut RenderCtx);
}

const P_INVALID: c_int = 0;
const P_API_TYPE: c_int = 1;
const P_NEXT_FRAME_INFO: c_int = 11;
const P_BLOCK_FOR_TARGET_TIME: c_int = 12;
const P_SW_SIZE: c_int = 17;
const P_SW_FORMAT: c_int = 18;
const P_SW_STRIDE: c_int = 19;
const P_SW_POINTER: c_int = 20;
const UPDATE_FRAME: u64 = 1;
const FRAME_INFO_REDRAW: u64 = 1 << 1;
const EV_START_FILE: c_int = 6;
const EV_END_FILE: c_int = 7;
const EV_PROPERTY_CHANGE: c_int = 22;
const FORMAT_DOUBLE: c_int = 5;
const ID_DW: u64 = 1;
const ID_DH: u64 = 2;

struct Core {
    h: *mut Handle,
    rc: *mut RenderCtx,
    dw: f64,
    dh: f64,
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

impl Core {
    fn new(fast: bool, threads: &str) -> Result<Core, String> {
        let h = unsafe { mpv_create() };
        if h.is_null() {
            return Err("mpv_create".into());
        }
        let mut opts = vec![
            ("vo", "libmpv"),
            ("hwdec", "no"),
            ("aid", "no"),
            ("sid", "no"),
            ("ao", "null"),
            ("pause", "yes"),
            ("keep-open", "yes"),
            ("idle", "yes"),
            ("hr-seek", "no"),
            ("config", "no"),
            ("load-scripts", "no"),
            ("ytdl", "no"),
            ("osd-level", "0"),
            ("terminal", "no"),
            ("video-rotate", "no"),
        ];
        if fast {
            opts.extend([
                ("vd-lavc-skiploopfilter", "all"),
                ("vd-lavc-fast", "yes"),
                ("demuxer-readahead-secs", "0"),
                ("demuxer-max-bytes", "128KiB"),
                ("sws-scaler", "fast-bilinear"),
            ]);
        }
        opts.push(("vd-lavc-threads", threads));
        for (k, v) in opts {
            let (k2, v2) = (CString::new(k).unwrap(), CString::new(v).unwrap());
            if unsafe { mpv_set_option_string(h, k2.as_ptr(), v2.as_ptr()) } < 0 {
                return Err(format!("option {k}={v}"));
            }
        }
        if unsafe { mpv_initialize(h) } < 0 {
            return Err("mpv_initialize".into());
        }
        let api = c"sw";
        let mut p = [
            Param { kind: P_API_TYPE, data: api.as_ptr() as *mut c_void },
            Param { kind: P_INVALID, data: std::ptr::null_mut() },
        ];
        let mut rc = std::ptr::null_mut();
        if unsafe { mpv_render_context_create(&mut rc, h, p.as_mut_ptr()) } < 0 {
            return Err("render context".into());
        }
        unsafe {
            mpv_observe_property(h, ID_DW, c"dwidth".as_ptr(), FORMAT_DOUBLE);
            mpv_observe_property(h, ID_DH, c"dheight".as_ptr(), FORMAT_DOUBLE);
        }
        Ok(Core { h, rc, dw: 0.0, dh: 0.0 })
    }

    fn command(&self, args: &[&str]) -> Result<(), String> {
        let c: Vec<CString> = args.iter().map(|a| CString::new(*a).unwrap()).collect();
        let mut v: Vec<*const c_char> = c.iter().map(|a| a.as_ptr()).collect();
        v.push(std::ptr::null());
        let r = unsafe { mpv_command(self.h, v.as_mut_ptr()) };
        if r < 0 {
            return Err(format!("{args:?}: {r}"));
        }
        Ok(())
    }

    /// The renderer holds a new video frame (true) or a redraw it took and dropped (false).
    fn new_frame(&self) -> Option<bool> {
        if unsafe { mpv_render_context_update(self.rc) } & UPDATE_FRAME == 0 {
            return None;
        }
        let mut info = FrameInfo { flags: 0, target_time: 0 };
        let p = Param { kind: P_NEXT_FRAME_INFO, data: (&mut info as *mut FrameInfo).cast() };
        let redraw = unsafe { mpv_render_context_get_info(self.rc, p) } >= 0
            && info.flags & FRAME_INFO_REDRAW != 0;
        if redraw {
            let _ = self.render(16, 16);
            return Some(false);
        }
        Some(true)
    }

    /// One software render at w x h (rgb0), then the swap report the core waits for.
    fn render(&self, w: usize, h: usize) -> Result<Vec<u8>, String> {
        let stride = (w * 4).div_ceil(64) * 64;
        let mut buf = vec![0u8; stride * h + 64];
        let off = buf.as_ptr().align_offset(64);
        let mut size: [c_int; 2] = [w as c_int, h as c_int];
        let mut st = stride;
        let mut block: c_int = 0;
        let fmt = c"rgb0";
        let mut p = [
            Param { kind: P_BLOCK_FOR_TARGET_TIME, data: (&mut block as *mut c_int).cast() },
            Param { kind: P_SW_SIZE, data: size.as_mut_ptr().cast() },
            Param { kind: P_SW_FORMAT, data: fmt.as_ptr() as *mut c_void },
            Param { kind: P_SW_STRIDE, data: (&mut st as *mut usize).cast() },
            Param { kind: P_SW_POINTER, data: unsafe { buf.as_mut_ptr().add(off) }.cast() },
            Param { kind: P_INVALID, data: std::ptr::null_mut() },
        ];
        let r = unsafe { mpv_render_context_render(self.rc, p.as_mut_ptr()) };
        unsafe { mpv_render_context_report_swap(self.rc) };
        if r < 0 {
            return Err(format!("render: {r}"));
        }
        Ok(buf[off..off + stride * h].to_vec())
    }

    /// Wait for the next new video frame and render it fit into `px`; events handled meanwhile.
    fn next_frame(&mut self, px: f64) -> Result<Vec<u8>, String> {
        let deadline = Instant::now() + std::time::Duration::from_secs(10);
        loop {
            if Instant::now() > deadline {
                return Err("no frame in 10 s".into());
            }
            let ev = unsafe { &*mpv_wait_event(self.h, 0.002) };
            match ev.id {
                EV_END_FILE => return Err("end of file".into()),
                EV_PROPERTY_CHANGE => {
                    let p = unsafe { &*(ev.data as *const EventProperty) };
                    if p.format == FORMAT_DOUBLE && !p.data.is_null() {
                        let v = unsafe { *(p.data as *const f64) };
                        match ev.userdata {
                            ID_DW => self.dw = v,
                            ID_DH => self.dh = v,
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            if self.new_frame() == Some(true) {
                let (dw, dh) = if self.dw >= 1.0 && self.dh >= 1.0 { (self.dw, self.dh) } else { (16.0, 9.0) };
                let s = px / dw.max(dh);
                return self.render(((dw * s).round() as usize).max(1), ((dh * s).round() as usize).max(1));
            }
        }
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        unsafe {
            mpv_render_context_free(self.rc);
            mpv_terminate_destroy(self.h);
        }
    }
}

fn vmhwm_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse().ok()))
        })
        .unwrap_or(0)
}

fn hash(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf29ce484222325u64, |h, x| (h ^ *x as u64).wrapping_mul(0x100000001b3))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let clip = a.get(1).expect("usage: keyframe-slideshow CLIP [plain|fast] [PX]");
    let fast = a.get(2).is_some_and(|m| m == "fast");
    let px: f64 = a.get(3).and_then(|p| p.parse().ok()).unwrap_or(256.0);
    let t = Instant::now();
    let threads = a.get(4).map_or("0", |t| t.as_str());
    let mut core = Core::new(fast, threads).unwrap_or_else(|e| panic!("core: {e}"));
    let core_ms = ms(t);
    let points: Vec<f64> = (0..8).map(|k| (2 * k + 1) as f64 * 100.0 / 16.0).collect();
    let load = Instant::now();
    let start = format!("start={:.4}%", points[0]);
    core.command(&["loadfile", clip, "replace", "-1", &start]).unwrap();
    // START_FILE first, so no frame of an earlier state is taken for this file's
    loop {
        let ev = unsafe { &*mpv_wait_event(core.h, 1.0) };
        if ev.id == EV_START_FILE {
            break;
        }
    }
    let mut frames = vec![core.next_frame(px).unwrap()];
    let mut at = vec![ms(load)];
    for p in &points[1..] {
        let t = Instant::now();
        core.command(&["seek", &format!("{p:.4}"), "absolute-percent+keyframes"]).unwrap();
        frames.push(core.next_frame(px).unwrap());
        at.push(at.last().unwrap() + ms(t));
    }
    let mut hashes: Vec<u64> = frames.iter().map(|f| hash(f)).collect();
    hashes.sort_unstable();
    hashes.dedup();
    let each: Vec<String> = at.windows(2).map(|w| format!("{:.1}", w[1] - w[0])).collect();
    println!(
        "{{\"clip\":\"{}\",\"mode\":\"{}\",\"threads\":{},\"core_ms\":{:.1},\"first_ms\":{:.1},\"each_ms\":[{}],\"t6_ms\":{:.1},\"t8_ms\":{:.1},\"distinct\":{},\"vmhwm_kb\":{}}}",
        std::path::Path::new(clip).file_name().unwrap().to_string_lossy(),
        if fast { "fast" } else { "plain" },
        threads,
        core_ms,
        at[0],
        each.join(","),
        at[5],
        at[7],
        hashes.len(),
        vmhwm_kb()
    );
}
