//! S14 wgpu_start (journal 0107, H-40). blik's toolkit start swings by ~50 ms, all of it inside
//! egui-wgpu's `Painter::set_window` (journals 0104-0106). This program repeats that call's steps one
//! by one, as egui-wgpu 0.36.1 does them (winit.rs `set_window` / `add_surface` / `install_surface`,
//! lib.rs `RenderState::create`) with blik's default `[perf] renderer = vulkan` setup (blik main.rs
//! `gpu_renderer`) and the display handle eframe injects (`init_run_state`). It prints a stamp after
//! each step, `spike: t_<step>=<ms since main>`, presents one cleared frame, and exits.
//! Spike code: never promoted into blik (spikes/README.md).

use std::sync::Arc;
use std::time::Instant;

use egui_wgpu::wgpu;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

fn stamp(t0: Instant, step: &str) {
    println!("spike: t_{step}={:.1}", t0.elapsed().as_secs_f64() * 1000.0);
}

struct Spike {
    t0: Instant,
    started: bool,
}

impl ApplicationHandler for Spike {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.started {
            return;
        }
        self.started = true;
        let attrs = Window::default_attributes()
            .with_title("wgpu_start")
            .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 800.0));
        let window = Arc::new(event_loop.create_window(attrs).expect("create_window"));
        stamp(self.t0, "window");
        pollster::block_on(set_window(self.t0, event_loop, window));
        event_loop.exit();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

async fn set_window(t0: Instant, event_loop: &ActiveEventLoop, window: Arc<Window>) {
    // blik `gpu_renderer(Renderer::Vulkan)` + eframe's display-handle injection.
    let mut setup = egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    setup.display_handle = Some(Box::new(event_loop.owned_display_handle()));
    let base = setup.device_descriptor.clone();
    setup.device_descriptor = Arc::new(move |adapter| wgpu::DeviceDescriptor {
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..base(adapter)
    });
    let backends = setup.instance_descriptor.backends;
    let power_preference = setup.power_preference;
    let device_descriptor = Arc::clone(&setup.device_descriptor);

    // eframe: egui_wgpu::winit::Painter::new -> WgpuSetup::new_instance.
    let instance = egui_wgpu::WgpuSetup::CreateNew(setup).new_instance().await;
    stamp(t0, "instance");

    // Painter::set_window: create_surface, then add_surface -> RenderState::create.
    let size = window.inner_size();
    let surface = instance.create_surface(Arc::clone(&window)).expect("create_surface");
    stamp(t0, "surface");
    let adapters = instance.enumerate_adapters(backends).await;
    stamp(t0, "enumerate");
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })
        .await
        .expect("request_adapter");
    stamp(t0, "adapter");
    let (device, queue) = adapter
        .request_device(&(*device_descriptor)(&adapter))
        .await
        .expect("request_device");
    stamp(t0, "device");
    let formats = surface.get_capabilities(&adapter).formats;
    let format = egui_wgpu::preferred_framebuffer_format(&formats).expect("a surface format");
    stamp(t0, "caps");
    // eframe's RendererOptions for blik: msaa 0, no depth / stencil, dithering on = the defaults.
    let _renderer = egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());
    stamp(t0, "renderer");

    // install_surface -> configure_surface (alpha Auto: no transparent backbuffer; HIGH_THROUGHPUT).
    let mut config = surface
        .get_default_config(&adapter, size.width.max(1), size.height.max(1))
        .expect("the surface is supported by this adapter");
    config.format = format;
    config.present_mode = wgpu::PresentMode::AutoVsync;
    config.alpha_mode = wgpu::CompositeAlphaMode::Auto;
    config.view_formats = vec![format];
    config.desired_maximum_frame_latency = 2;
    surface.configure(&device, &config);
    stamp(t0, "configure");

    // One cleared frame, as eframe's first paint does after App::new.
    match surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
            let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
            }
            queue.submit([encoder.finish()]);
            window.pre_present_notify();
            queue.present(frame);
        }
        other => println!("spike: present skipped: {other:?}"),
    }
    stamp(t0, "present");

    let info = adapter.get_info();
    let all: Vec<String> = adapters
        .iter()
        .map(|a| {
            let i = a.get_info();
            format!("{} ({:?}, {:?})", i.name, i.device_type, i.backend)
        })
        .collect();
    println!(
        "spike: adapter {} ({:?}, {:?}); enumerated {}: {}",
        info.name,
        info.device_type,
        info.backend,
        all.len(),
        all.join(" | ")
    );
}

fn main() {
    let t0 = Instant::now();
    let event_loop = EventLoop::new().expect("event loop");
    stamp(t0, "event_loop");
    let mut app = Spike { t0, started: false };
    event_loop.run_app(&mut app).expect("run_app");
}
