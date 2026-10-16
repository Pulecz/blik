//! Bridge dmabuf: blik's wgpu stays. libmpv's OpenGL renderer draws in a surfaceless EGL context on the
//! same GPU into one of two textures; each texture is exported once as a dmabuf
//! (`eglExportDMABUFImageMESA`), imported into wgpu's own Vulkan device (`VK_EXT_external_memory_dma_buf`
//! and `VK_EXT_image_drm_format_modifier`, both enabled by wgpu-hal 30 when the driver has them) and shown
//! as a native egui-wgpu texture. Sync: `glFinish` after each render (its cost is the render time here).

use crate::{ffi, on_update, Mpv, Stats, Wake};
use ash::vk;
use eframe::egui;
use eframe::egui_wgpu::wgpu;
use eframe::glow::{self, HasContext};
use khronos_egl as egl;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const PLATFORM_SURFACELESS_MESA: egl::Enum = 0x31DD;
const PLATFORM_WAYLAND_KHR: egl::Enum = 0x31D8;
const DRM_FORMAT_ABGR8888: i32 = 0x3432_4241; // 'AB24': bytes R, G, B, A
const DRM_FORMAT_XBGR8888: i32 = 0x3432_4258; // 'XB24'

type QueryFn =
    unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_int, *mut c_int, *mut u64) -> u32;
type ExportFn =
    unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_int, *mut i32, *mut i32) -> u32;

struct Buffer {
    fbo: glow::Framebuffer,
    id: egui::TextureId,
    _tex: wgpu::Texture,
}

pub struct Dmabuf {
    mpv: Arc<Mpv>,
    egl: egl::Instance<egl::Static>,
    display: egl::Display,
    context: egl::Context,
    gl: glow::Context,
    rc: *mut ffi::mpv_render_context,
    wake: &'static Wake,
    stats: Arc<Stats>,
    rs: eframe::egui_wgpu::RenderState,
    bufs: Vec<Buffer>,
    size: (i32, i32),
    shown: usize,
    finish_us: u64,
}

unsafe extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    let egl = unsafe { &*(ctx as *const egl::Instance<egl::Static>) };
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    egl.get_proc_address(&name)
        .map_or(std::ptr::null_mut(), |f| f as *mut c_void)
}

type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

impl Dmabuf {
    pub fn new(cc: &eframe::CreationContext<'_>, mpv: Arc<Mpv>, stats: Arc<Stats>) -> Res<Dmabuf> {
        let rs = cc.wgpu_render_state.clone().ok_or("no wgpu render state")?;
        println!("spike: wgpu adapter {}", rs.adapter.get_info().name);
        use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
        let wl = match cc.display_handle().map(|d| d.as_raw()) {
            Ok(RawDisplayHandle::Wayland(h)) => h.display.as_ptr(),
            _ => return Err("not a Wayland display".into()),
        };
        let egl = egl::Instance::new(egl::Static);
        // The EGL display: on the window's own wl_display (VA-API's display too; on Mesa's surfaceless
        // platform every VA surface import failed with EGL_BAD_MATCH), with a surfaceless context.
        // SPIKE_EGL=surfaceless keeps that variant for the record.
        let platform = if std::env::var("SPIKE_EGL").as_deref() == Ok("surfaceless") {
            (PLATFORM_SURFACELESS_MESA, egl::DEFAULT_DISPLAY)
        } else {
            (PLATFORM_WAYLAND_KHR, wl)
        };
        let display =
            unsafe { egl.get_platform_display(platform.0, platform.1, &[egl::ATTRIB_NONE]) }?;
        egl.initialize(display)?;
        egl.bind_api(egl::OPENGL_API)?;
        let config = egl
            .choose_first_config(
                display,
                &[
                    egl::SURFACE_TYPE,
                    0,
                    egl::RENDERABLE_TYPE,
                    egl::OPENGL_BIT,
                    egl::NONE,
                ],
            )?
            .ok_or("no EGL config")?;
        let context = egl.create_context(
            display,
            config,
            None,
            &[
                egl::CONTEXT_MAJOR_VERSION,
                3,
                egl::CONTEXT_MINOR_VERSION,
                3,
                egl::CONTEXT_OPENGL_PROFILE_MASK,
                egl::CONTEXT_OPENGL_CORE_PROFILE_BIT,
                egl::NONE,
            ],
        )?;
        egl.make_current(display, None, None, Some(context))?;
        let gl = unsafe {
            glow::Context::from_loader_function(|s| {
                egl.get_proc_address(s)
                    .map_or(std::ptr::null(), |f| f as *const c_void)
            })
        };
        println!("spike: egl gl {}", unsafe {
            gl.get_parameter_string(glow::RENDERER)
        });

        let mut init = ffi::mpv_opengl_init_params {
            get_proc_address: Some(get_proc),
            get_proc_address_ctx: (&egl as *const egl::Instance<egl::Static>) as *mut c_void,
        };
        let api = CString::new("opengl").unwrap();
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
        let r = unsafe { ffi::mpv_render_context_create(&mut rc, mpv.h, params.as_mut_ptr()) };
        if r < 0 {
            return Err(format!("render_context_create(opengl, EGL): {}", crate::err(r)).into());
        }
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
        Ok(Dmabuf {
            mpv,
            egl,
            display,
            context,
            gl,
            rc,
            wake,
            stats,
            rs,
            bufs: Vec::new(),
            size: (0, 0),
            shown: 0,
            finish_us: 0,
        })
    }

    /// One GL texture + framebuffer, exported as a dmabuf and imported as a wgpu texture.
    fn make_buffer(&self, w: i32, h: i32) -> Res<Buffer> {
        let gl = &self.gl;
        let (tex, fbo) = unsafe {
            let tex = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, w, h);
            let fbo = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(tex),
                0,
            );
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.finish();
            (tex, fbo)
        };
        let image = self.egl.create_image(
            self.display,
            self.context,
            egl::GL_TEXTURE_2D as egl::Enum,
            unsafe { egl::ClientBuffer::from_ptr(tex.0.get() as usize as *mut c_void) },
            &[egl::ATTRIB_NONE],
        )?;
        let query: QueryFn = unsafe {
            std::mem::transmute(
                self.egl
                    .get_proc_address("eglExportDMABUFImageQueryMESA")
                    .ok_or("no eglExportDMABUFImageQueryMESA")?,
            )
        };
        let export: ExportFn = unsafe {
            std::mem::transmute(
                self.egl
                    .get_proc_address("eglExportDMABUFImageMESA")
                    .ok_or("no eglExportDMABUFImageMESA")?,
            )
        };
        let (mut fourcc, mut planes, mut modifier) = (0, 0, 0u64);
        if unsafe {
            query(
                self.display.as_ptr(),
                image.as_ptr(),
                &mut fourcc,
                &mut planes,
                &mut modifier,
            )
        } == 0
        {
            return Err("eglExportDMABUFImageQueryMESA failed".into());
        }
        if planes != 1 {
            return Err(format!("{planes} planes (one expected)").into());
        }
        let (mut fd, mut stride, mut offset) = (-1, 0, 0);
        if unsafe {
            export(
                self.display.as_ptr(),
                image.as_ptr(),
                &mut fd,
                &mut stride,
                &mut offset,
            )
        } == 0
        {
            return Err("eglExportDMABUFImageMESA failed".into());
        }
        println!("spike: dmabuf fourcc {fourcc:#x} modifier {modifier:#x} stride {stride} offset {offset}");
        let format = match fourcc {
            // egui-wgpu works in gamma space: its own textures are plain Rgba8Unorm (an sRGB view darkened
            // every colour by one decode, green 216 -> 175)
            DRM_FORMAT_ABGR8888 | DRM_FORMAT_XBGR8888 => vk::Format::R8G8B8A8_UNORM,
            f => return Err(format!("fourcc {f:#x} not handled").into()),
        };

        // Vulkan: an image on the dmabuf with its exact modifier and layout, on wgpu's device
        let hal = unsafe { self.rs.device.as_hal::<wgpu::hal::api::Vulkan>() }
            .ok_or("wgpu is not on Vulkan")?;
        let raw = hal.raw_device();
        let instance = hal.shared_instance().raw_instance();
        let plane = vk::SubresourceLayout {
            offset: offset as u64,
            size: 0,
            row_pitch: stride as u64,
            array_pitch: 0,
            depth_pitch: 0,
        };
        let planes_l = [plane];
        let mut modinfo = vk::ImageDrmFormatModifierExplicitCreateInfoEXT::default()
            .drm_format_modifier(modifier)
            .plane_layouts(&planes_l);
        let mut ext = vk::ExternalMemoryImageCreateInfo::default()
            .handle_types(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D {
                width: w as u32,
                height: h as u32,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT)
            .usage(vk::ImageUsageFlags::SAMPLED)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .push_next(&mut ext)
            .push_next(&mut modinfo);
        let image_vk = unsafe { raw.create_image(&info, None) }?;
        let fd_ext = ash::khr::external_memory_fd::Device::new(instance, raw);
        let mut props = vk::MemoryFdPropertiesKHR::default();
        unsafe {
            fd_ext.get_memory_fd_properties(
                vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT,
                fd,
                &mut props,
            )
        }?;
        let req = unsafe { raw.get_image_memory_requirements(image_vk) };
        let bits = req.memory_type_bits & props.memory_type_bits;
        if bits == 0 {
            return Err("no memory type fits both the image and the dmabuf".into());
        }
        let mut import = vk::ImportMemoryFdInfoKHR::default()
            .handle_type(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT)
            .fd(fd); // Vulkan owns the fd once the allocation succeeds
        let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image_vk);
        let alloc = vk::MemoryAllocateInfo::default()
            .allocation_size(req.size)
            .memory_type_index(bits.trailing_zeros())
            .push_next(&mut import)
            .push_next(&mut dedicated);
        let mem = unsafe { raw.allocate_memory(&alloc, None) }?;
        unsafe { raw.bind_image_memory(image_vk, mem, 0) }?;
        let size = wgpu::Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        };
        let hal_desc = wgpu::hal::TextureDescriptor {
            label: Some("mpv-dmabuf"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUses::RESOURCE,
            memory_flags: wgpu::hal::MemoryFlags::empty(),
            view_formats: vec![],
        };
        // wgpu-hal owns the image (destroyed with the texture); the memory stays the spike's (leaked at exit)
        let hal_tex = unsafe {
            hal.texture_from_raw(
                image_vk,
                &hal_desc,
                None,
                wgpu::hal::vulkan::TextureMemory::External,
            )
        };
        drop(hal);
        let tex = unsafe {
            self.rs
                .device
                .create_texture_from_hal::<wgpu::hal::api::Vulkan>(
                    hal_tex,
                    &wgpu::TextureDescriptor {
                        label: Some("mpv-dmabuf"),
                        size,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                    wgpu::TextureUses::UNINITIALIZED,
                )
        };
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let id = self.rs.renderer.write().register_native_texture(
            &self.rs.device,
            &view,
            wgpu::FilterMode::Linear,
        );
        Ok(Buffer { fbo, id, _tex: tex })
    }
}

impl eframe::App for Dmabuf {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        crate::keys(&ctx, &self.mpv);
        let r = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let size = (
            (r.width() * ppp).round() as i32,
            (r.height() * ppp).round() as i32,
        );
        if self
            .egl
            .make_current(self.display, None, None, Some(self.context))
            .is_err()
        {
            eprintln!("spike: EGL make_current failed");
            return;
        }
        unsafe { ffi::mpv_render_context_report_swap(self.rc) };
        if size != self.size {
            self.bufs.clear();
            for _ in 0..2 {
                match self.make_buffer(size.0, size.1) {
                    Ok(b) => self.bufs.push(b),
                    Err(e) => {
                        eprintln!("spike: dmabuf buffer: {e}");
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        return;
                    }
                }
            }
            self.size = size;
            self.wake.pending.store(true, Ordering::Release);
        }
        if self.wake.pending.swap(false, Ordering::AcqRel) {
            let flags = unsafe { ffi::mpv_render_context_update(self.rc) };
            if flags & ffi::UPDATE_FRAME != 0 {
                // draw into the buffer not on screen, then show it
                let next = 1 - self.shown;
                let started = Instant::now();
                let fbo = self.bufs[next].fbo;
                let mut f = ffi::mpv_opengl_fbo {
                    fbo: fbo.0.get() as i32,
                    w: size.0,
                    h: size.1,
                    internal_format: 0,
                };
                let mut flip: i32 = 0;
                let mut block: i32 = 0;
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
                let t_finish = Instant::now();
                unsafe { self.gl.finish() };
                self.finish_us += t_finish.elapsed().as_micros() as u64;
                if rr < 0 {
                    eprintln!("spike: dmabuf render: {}", crate::err(rr));
                } else {
                    self.stats.note_render(started);
                    self.shown = next;
                }
            }
        }
        let painter = ui.painter();
        painter.rect_filled(r, 0.0, egui::Color32::BLACK);
        if let Some(b) = self.bufs.get(self.shown) {
            // with FLIP_Y 0 libmpv writes the framebuffer top row first: shown as is (a v flip turned it over)
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(b.id, r, uv, egui::Color32::WHITE);
        }
    }

    fn on_exit(&mut self, _gl: Option<&glow::Context>) {
        let _ = self
            .egl
            .make_current(self.display, None, None, Some(self.context));
        unsafe { ffi::mpv_render_context_free(self.rc) };
        let n = self.stats.renders.load(Ordering::Relaxed).max(1);
        println!(
            "spike: glfinish_ms_mean {:.3}",
            self.finish_us as f64 / 1000.0 / n as f64
        );
        self.stats.print();
    }
}
