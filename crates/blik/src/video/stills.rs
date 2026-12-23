//! Pictures out of a video without playing it: the grid's cells, contact sheets, the grid's slideshow.

use super::calls::{command, get, FOLLOW};
use super::{err, ffi};
use blik_core::DecodeError;
use eframe::egui;
use std::ffi::{c_int, c_void, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Longest side of a video sheet's frames, in pixels, and a grid frame's at the small tier (the
/// grid asks its tier per frame, T-307).
const THUMB_PX: f64 = 256.0;

/// The reply ids of the observed properties: the size, the length, the file's rotation flag.
const THUMB_DWIDTH: u64 = 1;

const THUMB_DHEIGHT: u64 = 2;

const THUMB_DURATION: u64 = 3;

const THUMB_ROTATION: u64 = 4;

/// How long one video may take to show its frame before the grid gives up on it.
const THUMB_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// A paused libmpv core with the software renderer that makes the grid's video frames (T-124,
/// D-186): no window, no GPU, no sound; one per grid worker thread, made on its first video.
struct ThumbCore {
    h: *mut ffi::mpv_handle,
    rc: *mut ffi::mpv_render_context,
    /// The video's display size, from observed-property events (0 while unavailable).
    dw: f64,
    dh: f64,
    /// Its length in seconds, the same way (a video sheet spaces its frames by it, T-120).
    dur: f64,
    /// The file's rotation flag in degrees clockwise (a phone's portrait clip: 90), the same way.
    rot: f64,
    /// The longest side its frames are fit into, in pixels: `THUMB_PX`, or the grid's tier
    /// (T-307, D-324).
    px: f64,
    /// The loaded file is HDR: mpv's names of its curve and its primaries.
    hdr: Option<(String, String)>,
}

/// The options a core that gathers keyframes adds (D-201, spike S23: thumbfast's; 6 keyframes of a
/// 4K HEVC clip in 427 ms against 779 with the grid core's own).
const KEYFRAME_OPTIONS: [(&str, &str); 5] = [
    ("vd-lavc-skiploopfilter", "all"),
    ("vd-lavc-fast", "yes"),
    ("demuxer-readahead-secs", "0"),
    ("demuxer-max-bytes", "128KiB"),
    ("sws-scaler", "fast-bilinear"),
];

impl ThumbCore {
    pub(crate) fn new() -> Result<ThumbCore, String> {
        Self::with_options(&[])
    }

    /// A core with `extra` options set after the grid core's own.
    fn with_options(extra: &[(&str, &str)]) -> Result<ThumbCore, String> {
        ffi::load()?;
        // SAFETY: plain constructor; null on failure
        let h = unsafe { ffi::mpv_create() };
        if h.is_null() {
            return Err("libmpv: mpv_create failed".into());
        }
        let opts = [
            ("vo", "libmpv"),
            ("hwdec", "no"),
            ("aid", "no"),
            ("sid", "no"),
            ("ao", "null"),
            ("pause", "yes"),
            ("keep-open", "yes"),
            ("idle", "yes"),
            // the keyframe before 10 % of the duration: no decode up to an exact time
            ("start", "10%"),
            ("hr-seek", "no"),
            ("config", "no"),
            ("load-scripts", "no"),
            ("ytdl", "no"),
            // D-448: a still of a file never opens another one
            ("access-references", "no"),
            ("osd-level", "0"),
            ("terminal", "no"),
            // libmpv 0.41's software renderer asserts on a turned frame (mp_image_crop in
            // mp_image.c) and takes the whole process down: frames come unturned and
            // `Self::frame` turns them by the file's flag
            ("video-rotate", "no"),
            // two decoder threads, not one per core (T-138, D-204): each thread holds its own
            // frames; on the S22 clips the grid's peak fell 2520 -> 1040 MB and a frame came sooner
            ("vd-lavc-threads", "2"),
        ];
        for &(k, v) in opts.iter().chain(extra) {
            let (kc, vc) = (CString::new(k).unwrap(), CString::new(v).unwrap());
            // SAFETY: valid handle, NUL-terminated strings
            let r = unsafe { ffi::mpv_set_option_string(h, kc.as_ptr(), vc.as_ptr()) };
            if r < 0 {
                // SAFETY: the handle mpv_create gave, no render context on it yet, not used after this
                unsafe { ffi::mpv_terminate_destroy(h) };
                return Err(format!("libmpv: option {k}={v}: {}", err(r)));
            }
        }
        // SAFETY: valid handle, options set
        let r = unsafe { ffi::mpv_initialize(h) };
        if r < 0 {
            // SAFETY: the handle mpv_create gave, no render context on it yet, not used after this
            unsafe { ffi::mpv_terminate_destroy(h) };
            return Err(format!("libmpv: initialize: {}", err(r)));
        }
        let api = CString::new("sw").unwrap();
        let mut params = [
            ffi::mpv_render_param {
                type_: ffi::PARAM_API_TYPE,
                data: api.as_ptr() as *mut c_void,
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        let mut rc: *mut ffi::mpv_render_context = std::ptr::null_mut();
        // SAFETY: valid handle; the params array ends with PARAM_INVALID and outlives the call
        let r = unsafe { ffi::mpv_render_context_create(&mut rc, h, params.as_mut_ptr()) };
        if r < 0 {
            // SAFETY: the handle mpv_create gave, no render context on it yet, not used after this
            unsafe { ffi::mpv_terminate_destroy(h) };
            return Err(format!("libmpv: software renderer: {}", err(r)));
        }
        // the size as events: a property read could wait on a core that waits on this thread
        for (id, name) in [
            (THUMB_DWIDTH, c"dwidth"),
            (THUMB_DHEIGHT, c"dheight"),
            (THUMB_DURATION, c"duration"),
            (THUMB_ROTATION, c"current-tracks/video/demux-rotation"),
        ] {
            // SAFETY: valid handle, a static NUL-terminated name
            unsafe { ffi::mpv_observe_property(h, id, name.as_ptr(), ffi::FORMAT_DOUBLE_OBSERVE) };
        }
        Ok(ThumbCore {
            h,
            rc,
            dw: 0.0,
            dh: 0.0,
            dur: 0.0,
            rot: 0.0,
            px: THUMB_PX,
            hdr: None,
        })
    }

    /// The frame at 10 % of `path` (the keyframe before it), or exactly at `at` seconds (a video
    /// sheet, T-120: per-file options for this load only), fit into `self.px`.
    pub(crate) fn frame(
        &mut self,
        path: &Path,
        at: Option<f64>,
    ) -> Result<blik_core::DecodedImage, String> {
        self.first_frame(path, at.map(|t| format!("start={t:.3},hr-seek=yes")))
    }

    /// The first frame of `path` loaded with `opts`. libmpv's software renderer brings an HDR file's light into
    /// sRGB by cutting off all above its white; such a file is loaded again with its two tags of light set to
    /// SDR's, which leaves the codes alone, and blik bends the light (T-538).
    fn first_frame(
        &mut self,
        path: &Path,
        opts: Option<String>,
    ) -> Result<blik_core::DecodedImage, String> {
        const CODES: &str = "vf=format:gamma=bt.1886:primaries=bt.709";
        self.hdr = None;
        self.load(path, opts.clone())?;
        let img = self.take_frame(true)?;
        // the frame is taken, so the core does not wait for this thread and answers at once
        let Some(gamma) = get(self.h, "video-params/gamma").filter(|g| g == "pq" || g == "hlg")
        else {
            return Ok(img);
        };
        let primaries = get(self.h, "video-params/primaries").unwrap_or_default();
        let opts = opts.map_or(CODES.to_string(), |o| format!("{o},{CODES}"));
        self.load(path, Some(opts))?;
        self.hdr = Some((gamma, primaries));
        self.take_frame(true)
    }

    /// `path` loaded at the keyframe before `percent` of its length, that frame fit into `self.px`
    /// (the first of a grid slideshow, T-139: no length needed up front).
    fn keyframe_first(
        &mut self,
        path: &Path,
        percent: f64,
    ) -> Result<blik_core::DecodedImage, String> {
        self.first_frame(path, Some(format!("start={percent:.4}%")))
    }

    /// The loaded file's keyframe before `percent` of its length (the next of a slideshow).
    fn keyframe_seek(&mut self, percent: f64) -> Result<blik_core::DecodedImage, String> {
        // a frame the core still holds out would block the seek's frame
        self.take_pending()?;
        let at = format!("{percent:.4}");
        let r = command(self.h, &["seek", &at, "absolute-percent+keyframes"]);
        if r < 0 {
            return Err(format!("seek: {}", err(r)));
        }
        self.take_frame(false)
    }

    /// `loadfile path replace` with per-file `opts` (mpv 0.38's fourth argument), if any.
    pub(crate) fn load(&mut self, path: &Path, opts: Option<String>) -> Result<(), String> {
        use std::os::unix::ffi::OsStrExt;
        let file = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| "a NUL in the path".to_string())?;
        // a frame the core still holds out (from the file before) would block the command below
        self.take_pending()?;
        let cmd = CString::new("loadfile").unwrap();
        let (flags, index) = (c"replace", c"-1");
        // an EDL is nothing but other files; `edl::check` looked at them before
        let opts = match opts {
            Some(o) if blik_core::edl::is_edl(path) => Some(format!("{o},{FOLLOW}")),
            None if blik_core::edl::is_edl(path) => Some(FOLLOW.to_string()),
            o => o,
        };
        let opts = opts.map(|o| CString::new(o).unwrap());
        let mut args = match &opts {
            // loadfile <url> <flags> <index> <options> (mpv 0.38 on)
            Some(o) => [
                cmd.as_ptr(),
                file.as_ptr(),
                flags.as_ptr(),
                index.as_ptr(),
                o.as_ptr(),
                std::ptr::null(),
            ],
            None => [
                cmd.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
            ],
        };
        // SAFETY: valid handle; a NULL-terminated array of strings alive through the call
        let r = unsafe { ffi::mpv_command(self.h, args.as_mut_ptr()) };
        if r < 0 {
            return Err(format!("loadfile: {}", err(r)));
        }
        Ok(())
    }

    /// The next real frame, fit into 256 px at the video's aspect: after a load
    /// (`after_load`: only once this file's START_FILE came) or after a seek.
    fn take_frame(&mut self, after_load: bool) -> Result<blik_core::DecodedImage, String> {
        // Nothing here waits on the core: while a frame is out, the core thread waits in vo_libmpv's
        // flip_page until it is rendered (200 ms at most), so a property read would wait with it
        // (render.h, "Threading"). The size comes as observed-property events instead; this file's
        // START_FILE drops what is left of the one before; its first frame is the one asked for.
        let deadline = std::time::Instant::now() + THUMB_TIMEOUT;
        let (mut started, mut taken) = (!after_load, false);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Err(format!("no frame in {} s", THUMB_TIMEOUT.as_secs()));
            }
            // SAFETY: valid handle; only this thread waits on it; the event lives until the next wait
            let ev = unsafe { &*ffi::mpv_wait_event(self.h, left.as_secs_f64().min(0.005)) };
            match ev.event_id {
                ffi::EVENT_START_FILE => {
                    started = true;
                    self.take_pending()?;
                }
                ffi::EVENT_END_FILE if started => return Err("libmpv could not open it".into()),
                ffi::EVENT_PROPERTY_CHANGE => {
                    // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                    let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                    // a DOUBLE's data points at a double; anything else (unavailable) clears it
                    let v = if prop.format == ffi::FORMAT_DOUBLE_OBSERVE && !prop.data.is_null() {
                        // SAFETY: checked above
                        unsafe { *(prop.data as *const f64) }
                    } else {
                        0.0
                    };
                    match ev.reply_userdata {
                        THUMB_DWIDTH => self.dw = v,
                        THUMB_DHEIGHT => self.dh = v,
                        THUMB_DURATION => self.dur = v,
                        THUMB_ROTATION => self.rot = v,
                        _ => {}
                    }
                }
                _ => {}
            }
            // this file's first real frame (not a redraw), taken at once so the core goes on
            if started && !taken && self.has_frame() {
                if self.next_is_redraw() {
                    self.take_pending()?;
                } else {
                    self.render(self.px as usize, self.px as usize)?;
                    // SAFETY: the render context is ours; flip_page's second wait is for this report
                    unsafe { ffi::mpv_render_context_report_swap(self.rc) };
                    taken = true;
                }
            }
            if taken && self.dw >= 1.0 && self.dh >= 1.0 {
                break;
            }
        }
        // the held frame drawn again at its own aspect (a redraw of the current frame)
        let s = (self.px / f64::max(self.dw, self.dh)).min(1.0);
        let (w, hgt) = (
            ((self.dw * s).round() as usize).max(1),
            ((self.dh * s).round() as usize).max(1),
        );
        let (buf, off, stride) = self.render(w, hgt)?;
        // packed RGBA with an opaque alpha (rgb0 leaves the fourth byte as padding)
        let mut rgba = vec![0u8; w * hgt * 4];
        for y in 0..hgt {
            let row = &mut rgba[y * w * 4..(y + 1) * w * 4];
            row.copy_from_slice(&buf[off + y * stride..off + y * stride + w * 4]);
            for px in row.as_chunks_mut::<4>().0 {
                px[3] = 255;
            }
        }
        let mut img = blik_core::DecodedImage {
            width: w as u32,
            height: hgt as u32,
            rgba,
        };
        if let Some((gamma, primaries)) = &self.hdr {
            blik_core::hdr::frame_to_sdr(&mut img, gamma, primaries);
        }
        // the file's flag as an EXIF orientation: 90 / 180 / 270 degrees clockwise
        Ok(match (self.rot.round() as i64).rem_euclid(360) {
            90 => blik_core::exif::apply_orientation(img, 6),
            180 => blik_core::exif::apply_orientation(img, 3),
            270 => blik_core::exif::apply_orientation(img, 8),
            _ => img,
        })
    }

    /// The length of the file [`Self::frame`] just loaded: its observed-property event may come
    /// after the frame, so this waits for it a little (2 s at most).
    fn wait_duration(&mut self) -> Option<f64> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while self.dur <= 0.0 {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return None;
            }
            // SAFETY: valid handle; only this thread waits on it; the event lives until the next wait
            let ev = unsafe { &*ffi::mpv_wait_event(self.h, left.as_secs_f64().min(0.05)) };
            if ev.event_id == ffi::EVENT_PROPERTY_CHANGE && ev.reply_userdata == THUMB_DURATION {
                // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                if prop.format == ffi::FORMAT_DOUBLE_OBSERVE && !prop.data.is_null() {
                    // SAFETY: checked above
                    self.dur = unsafe { *(prop.data as *const f64) };
                }
            }
        }
        Some(self.dur)
    }

    /// The renderer has a new frame from the core.
    fn has_frame(&self) -> bool {
        // SAFETY: the render context is ours; called on its own thread
        let flags = unsafe { ffi::mpv_render_context_update(self.rc) };
        flags & ffi::UPDATE_FRAME != 0
    }

    /// The frame the renderer has next is a redraw request, not a new video frame.
    fn next_is_redraw(&self) -> bool {
        let mut info = ffi::mpv_render_frame_info {
            flags: 0,
            target_time: 0,
        };
        let param = ffi::mpv_render_param {
            type_: ffi::PARAM_NEXT_FRAME_INFO,
            data: (&mut info as *mut ffi::mpv_render_frame_info).cast(),
        };
        // SAFETY: the render context is ours; info outlives the call
        let r = unsafe { ffi::mpv_render_context_get_info(self.rc, param) };
        r >= 0 && info.flags & ffi::FRAME_INFO_REDRAW != 0
    }

    /// Take a frame the core holds out, unused, so the core goes on at once.
    fn take_pending(&self) -> Result<(), String> {
        if self.has_frame() {
            self.render(16, 16)?;
            // SAFETY: the render context is ours
            unsafe { ffi::mpv_render_context_report_swap(self.rc) };
        }
        Ok(())
    }

    /// One software render of the current frame at `w` x `hgt`: rgb0 rows, `stride` apart, from
    /// `off` in the returned buffer.
    pub(crate) fn render(&self, w: usize, hgt: usize) -> Result<(Vec<u8>, usize, usize), String> {
        // render.h's fast paths want a 64-byte-aligned start and stride
        let stride = (w * 4).div_ceil(64) * 64;
        let mut buf = vec![0u8; stride * hgt + 64];
        // from the address, not `align_offset`: std lets that return usize::MAX, and the SAFETY
        // note below needs off < 64 (T-294)
        let off = (64 - buf.as_ptr().addr() % 64) % 64;
        let fmt = CString::new("rgb0").unwrap();
        let mut size: [c_int; 2] = [w as c_int, hgt as c_int];
        let mut stride_v: usize = stride;
        let mut block: c_int = 0;
        let mut rp = [
            ffi::mpv_render_param {
                type_: ffi::PARAM_BLOCK_FOR_TARGET_TIME,
                data: (&mut block as *mut c_int).cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_SW_SIZE,
                data: size.as_mut_ptr().cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_SW_FORMAT,
                data: fmt.as_ptr() as *mut c_void,
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_SW_STRIDE,
                data: (&mut stride_v as *mut usize).cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_SW_POINTER,
                // SAFETY: off < 64 and the buffer holds stride * hgt bytes past it
                data: unsafe { buf.as_mut_ptr().add(off) }.cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        // SAFETY: every pointer in rp is alive through the call; the buffer fits size x stride
        let r = unsafe { ffi::mpv_render_context_render(self.rc, rp.as_mut_ptr()) };
        if r < 0 {
            return Err(format!("render: {}", err(r)));
        }
        Ok((buf, off, stride))
    }
}

impl Drop for ThumbCore {
    fn drop(&mut self) {
        // SAFETY: the render context goes before its core (render.h); both are ours
        unsafe {
            ffi::mpv_render_context_free(self.rc);
            ffi::mpv_terminate_destroy(self.h);
        }
    }
}

thread_local! {
    static THUMB_CORE: std::cell::RefCell<Option<ThumbCore>> = const { std::cell::RefCell::new(None) };
}

/// A video's contact-sheet cells (T-120, D-197): frames through libmpv's software render (the
/// grid's core and colours), evenly spaced or one every `every` seconds, each labelled with its
/// time. A frame that does not come is an empty cell; the core is made again after it.
/// `on_frame(done, of)` follows each frame (the chooser's progress, T-133).
pub fn sheet_cells(
    path: &Path,
    every: Option<f64>,
    verbose: bool,
    on_frame: &mut dyn FnMut(usize, usize),
) -> Result<Vec<(Option<blik_core::DecodedImage>, String)>, String> {
    use blik_core::videotools;
    let mut core = ThumbCore::new()?;
    core.frame(path, None)
        .map_err(|e| format!("cannot open it: {e}"))?;
    let dur = core.wait_duration().ok_or("libmpv reported no duration")?;
    let times = videotools::sheet_times(dur, videotools::SHEET_FRAMES, every);
    if times.len() > videotools::SHEET_MAX_FRAMES {
        return Err(format!(
            "{} frames for a {dur:.0} s video - at most {} (a longer --every)",
            times.len(),
            videotools::SHEET_MAX_FRAMES
        ));
    }
    let labels = videotools::time_labels(&times);
    let of = times.len();
    let mut cells = Vec::with_capacity(of);
    for (t, label) in times.into_iter().zip(labels) {
        let img = match core.frame(path, Some(t)) {
            Ok(img) => Some(img),
            Err(e) => {
                if verbose {
                    println!("blik: sheet frame at {t:.1} s failed: {e}");
                }
                // a core that timed out may still answer late; the next frame gets a fresh one
                core = ThumbCore::new()?;
                None
            }
        };
        cells.push((img, label));
        on_frame(cells.len(), of);
    }
    Ok(cells)
}

/// Write a video's contact sheet to `dest` as a JPEG, never over a file (D-019): 4 frames a row,
/// the grid's 256 px box. Returns (frames, empty cells); `on_frame` as [`sheet_cells`].
pub fn write_sheet(
    path: &Path,
    dest: &Path,
    every: Option<f64>,
    theme: blik_core::sheet::Theme,
    quality: u8,
    verbose: bool,
    on_frame: &mut dyn FnMut(usize, usize),
) -> Result<(usize, usize), String> {
    use blik_core::sheet::{self, Layout};
    let cells = sheet_cells(path, every, verbose, on_frame)?;
    let n = cells.len().max(1);
    let cols = n.min(4) as u32;
    let layout = Layout {
        cols,
        rows: (n as u32).div_ceil(cols),
        size: THUMB_PX as u32,
        labels: true,
        theme,
    };
    let (img, empty) = sheet::render_labelled(&cells, &layout);
    let settings = blik_core::encode::Settings {
        quality,
        avif_speed: 10,
        webp_lossless: false,
    };
    let jpeg = blik_core::encode::encode(&img, blik_core::encode::Format::Jpeg, settings, None)?;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                format!("{} exists - not written over", dest.display())
            } else {
                format!("write {}: {e}", dest.display())
            }
        })?;
    if let Err(e) = std::io::Write::write_all(&mut f, &jpeg.bytes) {
        // the half-written file is this call's own
        drop(f);
        std::fs::remove_file(dest).ok();
        return Err(format!("write {}: {e}", dest.display()));
    }
    Ok((cells.len(), empty))
}

/// A video's grid frame (T-124, D-186): the keyframe before 10 % of its duration, fit into `px`
/// (the grid's tier, T-307), through this thread's software core. A timeout drops the core, so a
/// late event never answers the next file.
pub fn grid_frame(
    path: &Path,
    px: u32,
    verbose: bool,
) -> Result<blik_core::DecodedImage, DecodeError> {
    let t = std::time::Instant::now();
    let mut core_ms = None;
    // an EDL blik refuses never reaches libmpv here either (T-157, D-211); it fails as any cell does
    let refused = if blik_core::edl::is_edl(path) {
        blik_core::edl::check(path).err()
    } else {
        None
    };
    let result = refused.map_or_else(
        || {
            THUMB_CORE.with(|cell| {
                let mut slot = cell.borrow_mut();
                if slot.is_none() {
                    *slot = Some(ThumbCore::new()?);
                    core_ms = Some(t.elapsed().as_secs_f64() * 1000.0);
                }
                let core = slot.as_mut().unwrap();
                core.px = f64::from(px);
                let result = core.frame(path, None);
                if result.is_err() {
                    *slot = None;
                }
                result
            })
        },
        Err,
    );
    if verbose {
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        match &result {
            // the mean level (0-255) tells a real frame from a black one in a headless check
            Ok(img) => println!(
                "blik: video thumb {ms:.1} ms {}x{} level {:.0}{}",
                img.width,
                img.height,
                img.rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|px| f64::from(px[0]) + f64::from(px[1]) + f64::from(px[2]))
                    .sum::<f64>()
                    / (img.rgba.len() / 4 * 3).max(1) as f64,
                core_ms.map_or(String::new(), |c| format!(" (a new core {c:.1} ms)"))
            ),
            Err(e) => println!("blik: video thumb {ms:.1} ms failed: {e}"),
        }
    }
    result.map_err(|e| DecodeError::Format(format!("video frame: {e}")))
}

/// Where a grid cell's slideshow takes its keyframes (T-139, D-224), in percent of the clip: the
/// keyframes before 3, 5, 7, 9, 11 and 1 twelfths. The grid frame is the keyframe before 10 %, so
/// the cycle starts at 25 % and the cell changes at once.
pub const SLIDESHOW_POINTS: [f64; 6] = [
    300.0 / 12.0,
    500.0 / 12.0,
    700.0 / 12.0,
    900.0 / 12.0,
    1100.0 / 12.0,
    100.0 / 12.0,
];

/// How long each keyframe of a grid slideshow shows.
pub const SLIDESHOW_STEP: std::time::Duration = std::time::Duration::from_millis(700);

/// One grid cell's keyframe gatherer (T-139): a worker thread with its own software core
/// (D-201's options) that sends each keyframe as it lands and ends after the last one, its core
/// with it. Dropping this asks the worker to stop before its next keyframe; it is never joined
/// (a keyframe can take up to `THUMB_TIMEOUT`, the window thread never waits for it).
struct Slideshow {
    stop: Arc<AtomicBool>,
    rx: std::sync::mpsc::Receiver<blik_core::DecodedImage>,
}

impl Slideshow {
    pub(crate) fn start(
        path: PathBuf,
        px: u32,
        ctx: egui::Context,
        verbose: bool,
    ) -> Result<Slideshow, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let flag = Arc::clone(&stop);
        std::thread::Builder::new()
            .name("blik-slideshow".into())
            .spawn(move || {
                let t0 = std::time::Instant::now();
                let gathered = (|| -> Result<usize, String> {
                    let mut core = ThumbCore::with_options(&KEYFRAME_OPTIONS)?;
                    core.px = f64::from(px);
                    for (n, &p) in SLIDESHOW_POINTS.iter().enumerate() {
                        if flag.load(Ordering::Acquire) {
                            return Ok(n);
                        }
                        let img = if n == 0 {
                            core.keyframe_first(&path, p)?
                        } else {
                            core.keyframe_seek(p)?
                        };
                        if verbose {
                            println!(
                                "blik: slideshow frame {} at {p:.0} % {:.1} ms",
                                n + 1,
                                t0.elapsed().as_secs_f64() * 1000.0
                            );
                        }
                        if tx.send(img).is_err() {
                            return Ok(n + 1);
                        }
                        // one frame per keyframe (the GUI KB: a waker asks 1 ms, never a bare repaint)
                        ctx.request_repaint_after(std::time::Duration::from_millis(1));
                    }
                    Ok(SLIDESHOW_POINTS.len())
                })();
                // the core is gone here (it lived inside the closure)
                if verbose {
                    match gathered {
                        Ok(n) => {
                            println!("blik: slideshow worker done, {n} keyframes, core closed")
                        }
                        Err(e) => println!("blik: slideshow worker failed: {e}"),
                    }
                }
            })
            .map_err(|e| format!("slideshow thread: {e}"))?;
        Ok(Slideshow { stop, rx })
    }
}

impl Drop for Slideshow {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// The video's frames under the pointer on its strip's band (T-498, B-102): a worker thread with a software
/// core of its own, made at the first place asked for, that sends the keyframe before each place. The
/// newest place wins, so a sweep ends with the last place's frame. Dropping this ends the worker after its
/// current frame; it is never joined.
pub struct PlaceFrames {
    path: PathBuf,
    ask: std::sync::mpsc::Sender<f64>,
    rx: std::sync::mpsc::Receiver<Option<blik_core::DecodedImage>>,
    /// The place asked for last, in percent of the video.
    asked: Option<f64>,
    /// The last frame that came; it stays until the next one is there.
    tex: Option<egui::TextureHandle>,
    /// The last answer had none.
    failed: bool,
}

impl PlaceFrames {
    /// A worker for `path`, its frames fit into `px` a side.
    pub fn start(path: &Path, px: f64, ctx: &egui::Context, verbose: bool) -> Result<Self, String> {
        let (ask, asks) = std::sync::mpsc::channel::<f64>();
        let (tell, rx) = std::sync::mpsc::channel();
        let (file, ctx) = (path.to_path_buf(), ctx.clone());
        std::thread::Builder::new()
            .name("blik-place-frames".into())
            .spawn(move || {
                let mut core: Option<ThumbCore> = None;
                while let Ok(mut place) = asks.recv() {
                    while let Ok(newer) = asks.try_recv() {
                        place = newer;
                    }
                    let t = std::time::Instant::now();
                    let made = match core.as_mut() {
                        Some(c) => c.keyframe_seek(place),
                        None => ThumbCore::with_options(&KEYFRAME_OPTIONS).and_then(|mut c| {
                            c.px = px;
                            let first = c.keyframe_first(&file, place);
                            core = Some(c);
                            first
                        }),
                    };
                    if verbose {
                        let ms = t.elapsed().as_secs_f64() * 1000.0;
                        match &made {
                            Ok(i) => println!(
                                "blik: video strip frame before {place:.1} % in {ms:.1} ms, {}x{}",
                                i.width, i.height
                            ),
                            Err(e) => println!("blik: video strip frame at {place:.1} %: {e}"),
                        }
                    }
                    if made.is_err() {
                        // it may still answer late: the next place gets a fresh one
                        core = None;
                    }
                    if tell.send(made.ok()).is_err() {
                        break;
                    }
                    // one frame per answer (the GUI KB: a waker asks 1 ms, never a bare repaint)
                    ctx.request_repaint_after(std::time::Duration::from_millis(1));
                }
            })
            .map_err(|e| format!("place frames thread: {e}"))?;
        Ok(PlaceFrames {
            path: path.to_path_buf(),
            ask,
            rx,
            asked: None,
            tex: None,
            failed: false,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The frame to draw for the place `percent`: the newest that came, asking for this one's when the
    /// place is new. Err: the last answer had no frame.
    pub fn at(
        &mut self,
        percent: f64,
        ctx: &egui::Context,
    ) -> Result<Option<&egui::TextureHandle>, ()> {
        if self.asked != Some(percent) && self.ask.send(percent).is_ok() {
            self.asked = Some(percent);
        }
        while let Ok(got) = self.rx.try_recv() {
            self.failed = got.is_none();
            if let Some(mut img) = got {
                let size = [img.width as usize, img.height as usize];
                // the frame is SDR; the window may be in HDR for the video under it (T-526)
                crate::wide_colour::space().from_srgb(&mut img.rgba);
                let color = egui::ColorImage::from_rgba_unmultiplied(size, &img.rgba);
                let how = egui::TextureOptions::LINEAR;
                match &mut self.tex {
                    Some(t) => t.set(color, how),
                    None => self.tex = Some(ctx.load_texture("strip-frame", color, how)),
                }
            }
        }
        if self.failed {
            return Err(());
        }
        Ok(self.tex.as_ref())
    }
}

/// One active grid cell: its worker and the keyframes it sent, as textures.
struct GridShow {
    id: blik_core::ItemId,
    show: Slideshow,
    frames: Vec<egui::TextureHandle>,
    /// When the first keyframe showed; the cycle runs from here.
    since: Option<std::time::Instant>,
}

/// The grid's keyframe slideshows (T-139, D-224): at most one per active video cell (the
/// cursor's, the pointer's). No active cell = no worker, no core and no repaint.
#[derive(Default)]
pub struct GridShows {
    cells: Vec<GridShow>,
}

impl GridShows {
    /// Upload the keyframes that landed since the last frame (before the cells paint, so a
    /// keyframe shows on the frame its worker woke).
    pub fn take(&mut self, ctx: &egui::Context) {
        let now = std::time::Instant::now();
        for c in &mut self.cells {
            while let Ok(img) = c.show.rx.try_recv() {
                let color = egui::ColorImage::from_rgba_unmultiplied(
                    [img.width as usize, img.height as usize],
                    &img.rgba,
                );
                let n = c.frames.len();
                c.frames.push(ctx.load_texture(
                    format!("slideshow{}-{n}", c.id),
                    color,
                    egui::TextureOptions::LINEAR,
                ));
                c.since.get_or_insert(now);
            }
        }
    }

    /// Keep a slideshow for exactly the `want` cells (id, file): start the new ones at the grid's
    /// tier `px` (a running one keeps its own), drop the others, and ask one repaint for the next
    /// switch of a cell that has two keyframes or more.
    pub fn sync(
        &mut self,
        want: &[(blik_core::ItemId, PathBuf)],
        px: u32,
        ctx: &egui::Context,
        verbose: bool,
    ) {
        self.cells.retain(|c| {
            let keep = want.iter().any(|(id, _)| *id == c.id);
            if !keep && verbose {
                println!("blik: slideshow stop {}", c.id);
            }
            keep
        });
        for (id, path) in want {
            if self.cells.iter().any(|c| c.id == *id) {
                continue;
            }
            match Slideshow::start(path.clone(), px, ctx.clone(), verbose) {
                Ok(show) => {
                    if verbose {
                        println!("blik: slideshow start {id}");
                    }
                    self.cells.push(GridShow {
                        id: *id,
                        show,
                        frames: Vec::new(),
                        since: None,
                    });
                }
                Err(e) => eprintln!("blik: {e}"),
            }
        }
        let now = std::time::Instant::now();
        // egui wakes a delayed repaint one predicted frame early (0.36.2 context.rs: `delay
        // .saturating_sub(predicted_frame_time)`); a timer that lands before the switch draws the
        // old keyframe and asks again, ~10 frames a switch. The frame time plus 2 ms lands after it.
        let lead = f64::from(ctx.input(|i| i.predicted_dt)) + 0.002;
        for c in &self.cells {
            if let (Some(since), true) = (c.since, c.frames.len() > 1) {
                let step = SLIDESHOW_STEP.as_secs_f64();
                let into = now.duration_since(since).as_secs_f64() % step;
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(step - into + lead));
            }
        }
    }

    /// The keyframe `id`'s cell shows now, if it has a slideshow with one.
    pub fn texture(&self, id: blik_core::ItemId) -> Option<&egui::TextureHandle> {
        let c = self.cells.iter().find(|c| c.id == id)?;
        let since = c.since?;
        let i = cycle_index(since.elapsed(), c.frames.len());
        c.frames.get(i)
    }

    /// Leaving the grid: every slideshow stops.
    pub fn clear(&mut self, verbose: bool) {
        if verbose {
            for c in &self.cells {
                println!("blik: slideshow stop {}", c.id);
            }
        }
        self.cells.clear();
    }
}

/// Which of `len` keyframes shows `elapsed` after the first one did: one per `SLIDESHOW_STEP`,
/// round and round.
fn cycle_index(elapsed: std::time::Duration, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (elapsed.as_millis() / SLIDESHOW_STEP.as_millis()) as usize % len
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slideshow_takes_the_odd_twelfths_from_a_quarter_on() {
        let mut p = SLIDESHOW_POINTS.to_vec();
        assert_eq!(
            p[0], 25.0,
            "the cycle starts at 25 %, past the grid frame's 10 %"
        );
        p.sort_by(f64::total_cmp);
        let want: Vec<f64> = (0..6)
            .map(|k| f64::from(2 * k + 1) * 100.0 / 12.0)
            .collect();
        assert_eq!(p, want);
    }

    #[test]
    fn the_cycle_moves_one_keyframe_per_step_and_wraps() {
        let ms = std::time::Duration::from_millis;
        assert_eq!(cycle_index(ms(0), 6), 0);
        assert_eq!(cycle_index(ms(699), 6), 0);
        assert_eq!(cycle_index(ms(700), 6), 1);
        assert_eq!(cycle_index(ms(5 * 700 + 10), 6), 5);
        assert_eq!(cycle_index(ms(6 * 700), 6), 0, "wraps");
        assert_eq!(cycle_index(ms(1400), 1), 0, "one keyframe stays");
        assert_eq!(cycle_index(ms(1400), 0), 0, "none yet");
    }
}
