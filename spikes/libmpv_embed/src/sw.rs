//! Bridge sw: libmpv's software renderer (`MPV_RENDER_API_TYPE_SW`) on its own thread into memory at the
//! window's pixel size, uploaded into one egui texture per new frame (blik's egui-wgpu renderer). The
//! floor: every pixel is converted, scaled and copied on the CPU (render.h warns it is slow).

use crate::{ffi, on_update, Mpv, Stats, Wake};
use eframe::egui;
use std::ffi::{c_int, c_void, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Shared {
    size: Mutex<(usize, usize)>,
    frame: Mutex<Option<(Vec<u8>, usize, usize)>>,
    stop: AtomicBool,
}

pub struct Sw {
    mpv: Arc<Mpv>,
    shared: Arc<Shared>,
    wake: &'static Wake,
    thread: Option<std::thread::JoinHandle<()>>,
    tex: Option<egui::TextureHandle>,
    stats: Arc<Stats>,
}

struct SendPtr(*mut ffi::mpv_handle);
unsafe impl Send for SendPtr {}

impl Sw {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        mpv: Arc<Mpv>,
        stats: Arc<Stats>,
    ) -> Result<Sw, Box<dyn std::error::Error + Send + Sync>> {
        let wake: &'static Wake = Box::leak(Box::new(Wake {
            pending: AtomicBool::new(false),
            ctx: cc.egui_ctx.clone(),
            cond: std::sync::Condvar::new(),
            lock: Mutex::new(()),
        }));
        let shared = Arc::new(Shared {
            size: Mutex::new((1280, 800)),
            frame: Mutex::new(None),
            stop: AtomicBool::new(false),
        });
        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
        let sh = Arc::clone(&shared);
        let st = Arc::clone(&stats);
        let h = SendPtr(mpv.h);
        let thread = std::thread::spawn(move || {
            let h = h;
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
            let r = unsafe { ffi::mpv_render_context_create(&mut rc, h.0, params.as_mut_ptr()) };
            if r < 0 {
                let _ = tx.send(Err(format!("render_context_create(sw): {}", crate::err(r))));
                return;
            }
            unsafe {
                ffi::mpv_render_context_set_update_callback(
                    rc,
                    Some(on_update),
                    wake as *const Wake as *mut c_void,
                )
            };
            let _ = tx.send(Ok(()));
            let fmt = CString::new("rgb0").unwrap();
            let mut buf: Vec<u8> = Vec::new();
            while !sh.stop.load(Ordering::Acquire) {
                {
                    let g = wake.lock.lock().unwrap();
                    if !wake.pending.load(Ordering::Acquire) {
                        let _ = wake
                            .cond
                            .wait_timeout(g, Duration::from_millis(100))
                            .unwrap();
                    }
                }
                if !wake.pending.swap(false, Ordering::AcqRel) {
                    continue;
                }
                let flags = unsafe { ffi::mpv_render_context_update(rc) };
                if flags & ffi::UPDATE_FRAME == 0 {
                    continue;
                }
                let (w, hgt) = *sh.size.lock().unwrap();
                let stride = (w * 4).div_ceil(64) * 64;
                // a 64-byte-aligned start inside an over-allocated buffer (render.h's fast paths)
                buf.resize(stride * hgt + 64, 0);
                let off = buf.as_ptr().align_offset(64);
                let started = Instant::now();
                let mut size: [c_int; 2] = [w as c_int, hgt as c_int];
                let mut stride_v: usize = stride;
                let mut block: c_int = 0; // the same as the other bridges: no wait inside the call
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
                        data: unsafe { buf.as_mut_ptr().add(off) }.cast(),
                    },
                    ffi::mpv_render_param {
                        type_: ffi::PARAM_INVALID,
                        data: std::ptr::null_mut(),
                    },
                ];
                let r = unsafe { ffi::mpv_render_context_render(rc, rp.as_mut_ptr()) };
                if r < 0 {
                    eprintln!("spike: sw render: {}", crate::err(r));
                    continue;
                }
                // packed RGBA with an opaque alpha (rgb0 leaves the fourth byte as padding)
                let mut out = vec![0u8; w * hgt * 4];
                for y in 0..hgt {
                    let src = &buf[off + y * stride..off + y * stride + w * 4];
                    let dst = &mut out[y * w * 4..(y + 1) * w * 4];
                    dst.copy_from_slice(src);
                    for px in dst.as_chunks_mut::<4>().0 {
                        px[3] = 255;
                    }
                }
                st.note_render(started);
                *sh.frame.lock().unwrap() = Some((out, w, hgt));
                wake.ctx.request_repaint();
            }
            unsafe { ffi::mpv_render_context_free(rc) };
        });
        match rx.recv() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(e.into()),
            Err(_) => return Err("the sw render thread died".into()),
        }
        Ok(Sw {
            mpv,
            shared,
            wake,
            thread: Some(thread),
            tex: None,
            stats,
        })
    }
}

impl eframe::App for Sw {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        crate::keys(&ctx, &self.mpv);
        let r = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let px = (
            (r.width() * ppp).round() as usize,
            (r.height() * ppp).round() as usize,
        );
        {
            let mut s = self.shared.size.lock().unwrap();
            if *s != px {
                *s = px;
                // a new size: ask for a redraw at it
                self.wake.pending.store(true, Ordering::Release);
                self.wake.cond.notify_all();
            }
        }
        if let Some((buf, w, h)) = self.shared.frame.lock().unwrap().take() {
            let img = egui::ColorImage::from_rgba_premultiplied([w, h], &buf);
            match &mut self.tex {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => {
                    self.tex = Some(ctx.load_texture("video", img, egui::TextureOptions::LINEAR))
                }
            }
        }
        let painter = ui.painter();
        painter.rect_filled(r, 0.0, egui::Color32::BLACK);
        if let Some(t) = &self.tex {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(t.id(), r, uv, egui::Color32::WHITE);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shared.stop.store(true, Ordering::Release);
        self.wake.cond.notify_all();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.stats.print();
    }
}
