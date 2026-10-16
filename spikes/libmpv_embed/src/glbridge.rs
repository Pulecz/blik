//! Bridge glow: eframe on its OpenGL backend (glow) instead of wgpu. libmpv's OpenGL renderer draws into
//! a framebuffer whose texture egui shows as a native glow texture; hardware frames (VA-API) reach that
//! texture through mpv's own EGL interop, no copy through the CPU.

use crate::{ffi, on_update, Mpv, Stats, Wake};
use eframe::egui;
use eframe::glow::{self, HasContext};
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub struct Glow {
    mpv: Arc<Mpv>,
    gl: Arc<glow::Context>,
    rc: *mut ffi::mpv_render_context,
    wake: &'static Wake,
    stats: Arc<Stats>,
    target: Option<Target>,
}

struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    id: egui::TextureId,
    size: (i32, i32),
}

type ProcFn<'a> = &'a dyn Fn(&CStr) -> *const c_void;

unsafe extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    let f = unsafe { &*(ctx as *const ProcFn<'_>) };
    f(unsafe { CStr::from_ptr(name) }) as *mut c_void
}

impl Glow {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        mpv: Arc<Mpv>,
        stats: Arc<Stats>,
    ) -> Result<Glow, Box<dyn std::error::Error + Send + Sync>> {
        let gl = cc.gl.clone().ok_or("eframe gave no glow context")?;
        let gpa_arc = cc
            .get_proc_address
            .clone()
            .ok_or("eframe gave no get_proc_address")?;
        let gpa: ProcFn<'_> = &*gpa_arc;
        let mut init = ffi::mpv_opengl_init_params {
            get_proc_address: Some(get_proc),
            get_proc_address_ctx: (&gpa as *const ProcFn<'_>) as *mut c_void,
        };
        let api = CString::new("opengl").unwrap();
        // VA-API's interop builds its VADisplay from the Wayland display (render.h: WL_DISPLAY)
        use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
        let wl = match cc.display_handle().map(|d| d.as_raw()) {
            Ok(RawDisplayHandle::Wayland(h)) => h.display.as_ptr(),
            _ => return Err("not a Wayland display".into()),
        };
        let mut params = [
            ffi::mpv_render_param {
                type_: ffi::PARAM_API_TYPE,
                data: api.as_ptr() as *mut c_void,
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_WL_DISPLAY,
                data: wl,
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_OPENGL_INIT_PARAMS,
                data: (&mut init as *mut ffi::mpv_opengl_init_params).cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        let mut rc: *mut ffi::mpv_render_context = std::ptr::null_mut();
        // libmpv loads every GL function it needs here; `gpa` only lives through this call
        let r = unsafe { ffi::mpv_render_context_create(&mut rc, mpv.h, params.as_mut_ptr()) };
        if r < 0 {
            return Err(format!("render_context_create(opengl): {}", crate::err(r)).into());
        }
        let renderer = unsafe { gl.get_parameter_string(glow::RENDERER) };
        println!("spike: gl {renderer}");
        let wake: &'static Wake = Box::leak(Box::new(Wake {
            pending: AtomicBool::new(false),
            ctx: cc.egui_ctx.clone(),
            cond: std::sync::Condvar::new(),
            lock: Mutex::new(()),
        }));
        unsafe {
            ffi::mpv_render_context_set_update_callback(
                rc,
                Some(on_update),
                wake as *const Wake as *mut c_void,
            )
        };
        Ok(Glow {
            mpv,
            gl,
            rc,
            wake,
            stats,
            target: None,
        })
    }

    fn target(&mut self, frame: &mut eframe::Frame, size: (i32, i32)) -> &Target {
        if self.target.as_ref().is_some_and(|t| t.size != size) {
            let t = self.target.take().unwrap();
            unsafe {
                self.gl.delete_framebuffer(t.fbo);
                self.gl.delete_texture(t.tex);
            }
        }
        if self.target.is_none() {
            let gl = &self.gl;
            let (tex, fbo) = unsafe {
                let tex = gl.create_texture().unwrap();
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    size.0,
                    size.1,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MIN_FILTER,
                    glow::LINEAR as i32,
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MAG_FILTER,
                    glow::LINEAR as i32,
                );
                let fbo = gl.create_framebuffer().unwrap();
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(tex),
                    0,
                );
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                gl.bind_texture(glow::TEXTURE_2D, None);
                (tex, fbo)
            };
            let id = frame.register_native_glow_texture(tex);
            self.target = Some(Target { fbo, tex, id, size });
            // a new target: draw the current frame into it now
            self.wake.pending.store(true, Ordering::Release);
        }
        self.target.as_ref().unwrap()
    }
}

impl eframe::App for Glow {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        crate::keys(&ctx, &self.mpv);
        let r = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let size = (
            (r.width() * ppp).round() as i32,
            (r.height() * ppp).round() as i32,
        );
        unsafe { ffi::mpv_render_context_report_swap(self.rc) };
        let (fbo, id) = {
            let t = self.target(frame, size);
            (t.fbo, t.id)
        };
        if self.wake.pending.swap(false, Ordering::AcqRel) {
            let flags = unsafe { ffi::mpv_render_context_update(self.rc) };
            if flags & ffi::UPDATE_FRAME != 0 {
                let started = Instant::now();
                let mut f = ffi::mpv_opengl_fbo {
                    fbo: fbo.0.get() as i32,
                    w: size.0,
                    h: size.1,
                    internal_format: 0,
                };
                let mut flip: i32 = 0;
                let mut block: i32 = 0; // never wait for the frame's display time on the window thread
                let mut rp = [
                    ffi::mpv_render_param {
                        type_: ffi::PARAM_BLOCK_FOR_TARGET_TIME,
                        data: (&mut block as *mut i32).cast(),
                    },
                    ffi::mpv_render_param {
                        type_: ffi::PARAM_OPENGL_FBO,
                        data: (&mut f as *mut ffi::mpv_opengl_fbo).cast(),
                    },
                    ffi::mpv_render_param {
                        type_: ffi::PARAM_FLIP_Y,
                        data: (&mut flip as *mut i32).cast(),
                    },
                    ffi::mpv_render_param {
                        type_: ffi::PARAM_INVALID,
                        data: std::ptr::null_mut(),
                    },
                ];
                let rr = unsafe { ffi::mpv_render_context_render(self.rc, rp.as_mut_ptr()) };
                unsafe { self.gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
                if rr < 0 {
                    eprintln!("spike: glow render: {}", crate::err(rr));
                } else {
                    self.stats.note_render(started);
                }
            }
        }
        let painter = ui.painter();
        painter.rect_filled(r, 0.0, egui::Color32::BLACK);
        // with FLIP_Y 0 libmpv writes the framebuffer top row first: shown as is (a v flip turned it over)
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.image(id, r, uv, egui::Color32::WHITE);
    }

    fn on_exit(&mut self, _gl: Option<&glow::Context>) {
        // the GL context is current here; the render context goes before the core
        unsafe { ffi::mpv_render_context_free(self.rc) };
        self.stats.print();
    }
}
