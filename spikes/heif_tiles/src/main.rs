//! Spike S25 heif_tiles (T-148): decode a grid HEIF tile by tile into one RGBA buffer, against
//! blik's way today (libheif's whole picture, then a copy into blik's buffer).
//!
//!   heif-tiles info FILE
//!   heif-tiles whole FILE              libheif decodes the whole picture; rows copied into a Vec
//!   heif-tiles tiles FILE THREADS      each tile decoded on its own, rows copied into one Vec
//!   heif-tiles tilesctx FILE THREADS   the same, one libheif context per worker thread
//!   heif-tiles diff FILE THREADS       both in one process: differing pixels, on a tile edge or not
//!
//! Every mode prints one `key=value` line: the decode's ms (file read excluded), a checksum of the
//! RGBA bytes and VmHWM. Spike code: never promoted into blik.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

#[repr(C)]
#[derive(Clone, Copy)]
struct HeifError {
    code: c_int,
    subcode: c_int,
    message: *const c_char,
}

#[repr(C)]
#[derive(Default)]
struct Tiling {
    version: c_int,
    num_columns: u32,
    num_rows: u32,
    tile_width: u32,
    tile_height: u32,
    image_width: u32,
    image_height: u32,
    top_offset: u32,
    left_offset: u32,
    number_of_extra_dimensions: u8,
    extra_dimension_size: [u32; 8],
}

enum Ctx {}
enum Handle {}
enum Image {}

const COLORSPACE_RGB: c_int = 1;
const CHROMA_INTERLEAVED_RGBA: c_int = 11;
const CHANNEL_INTERLEAVED: c_int = 10;

#[link(name = "heif")]
extern "C" {
    fn heif_init(params: *mut c_void) -> HeifError;
    fn heif_context_alloc() -> *mut Ctx;
    fn heif_context_free(ctx: *mut Ctx);
    fn heif_context_read_from_memory_without_copy(
        ctx: *mut Ctx,
        mem: *const c_void,
        size: usize,
        options: *const c_void,
    ) -> HeifError;
    fn heif_context_get_primary_image_handle(ctx: *mut Ctx, out: *mut *mut Handle) -> HeifError;
    fn heif_context_get_max_decoding_threads(ctx: *const Ctx) -> c_int;
    fn heif_image_handle_release(h: *const Handle);
    fn heif_image_handle_get_width(h: *const Handle) -> c_int;
    fn heif_image_handle_get_height(h: *const Handle) -> c_int;
    fn heif_image_handle_get_image_tiling(h: *const Handle, process: c_int, out: *mut Tiling) -> HeifError;
    fn heif_image_handle_decode_image_tile(
        h: *const Handle,
        out: *mut *mut Image,
        colorspace: c_int,
        chroma: c_int,
        options: *const c_void,
        tile_x: u32,
        tile_y: u32,
    ) -> HeifError;
    fn heif_decode_image(
        h: *const Handle,
        out: *mut *mut Image,
        colorspace: c_int,
        chroma: c_int,
        options: *const c_void,
    ) -> HeifError;
    fn heif_image_get_plane_readonly2(img: *const Image, channel: c_int, stride: *mut usize) -> *const u8;
    fn heif_image_get_width(img: *const Image, channel: c_int) -> c_int;
    fn heif_image_get_height(img: *const Image, channel: c_int) -> c_int;
    fn heif_image_release(img: *const Image);
}

fn check(e: HeifError, what: &str) -> Result<(), String> {
    if e.code == 0 {
        return Ok(());
    }
    let msg = if e.message.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(e.message) }.to_string_lossy().into_owned()
    };
    Err(format!("{what}: {msg} (code {} / {})", e.code, e.subcode))
}

/// The context and the primary handle, over bytes the caller keeps alive.
struct File {
    ctx: *mut Ctx,
    handle: *mut Handle,
    width: usize,
    height: usize,
}

// The spike's question is whether this holds: libheif decodes tiles of one handle on several threads.
unsafe impl Sync for File {}

impl File {
    fn open(bytes: &[u8]) -> Result<File, String> {
        unsafe {
            let ctx = heif_context_alloc();
            check(
                heif_context_read_from_memory_without_copy(ctx, bytes.as_ptr().cast(), bytes.len(), std::ptr::null()),
                "read",
            )?;
            let mut handle = std::ptr::null_mut();
            check(heif_context_get_primary_image_handle(ctx, &mut handle), "primary handle")?;
            let width = heif_image_handle_get_width(handle) as usize;
            let height = heif_image_handle_get_height(handle) as usize;
            Ok(File { ctx, handle, width, height })
        }
    }

    fn tiling(&self) -> Result<Tiling, String> {
        let mut t = Tiling { version: 1, ..Default::default() };
        check(unsafe { heif_image_handle_get_image_tiling(self.handle, 1, &mut t) }, "tiling")?;
        Ok(t)
    }
}

impl Drop for File {
    fn drop(&mut self) {
        unsafe {
            heif_image_handle_release(self.handle);
            heif_context_free(self.ctx);
        }
    }
}

/// Copies an RGBA image's rows (clipped to the output) into `out` at (x0, y0).
///
/// Safety: `out` points to `out_w * out_h * 4` bytes, and no other thread writes the same rectangle.
unsafe fn paste(img: *const Image, out: *mut u8, out_w: usize, out_h: usize, x0: usize, y0: usize) -> Result<(), String> {
    let mut stride = 0usize;
    let data = heif_image_get_plane_readonly2(img, CHANNEL_INTERLEAVED, &mut stride);
    if data.is_null() {
        return Err("no interleaved plane".into());
    }
    let w = heif_image_get_width(img, CHANNEL_INTERLEAVED) as usize;
    let h = heif_image_get_height(img, CHANNEL_INTERLEAVED) as usize;
    let cols = w.min(out_w.saturating_sub(x0));
    let rows = h.min(out_h.saturating_sub(y0));
    for r in 0..rows {
        std::ptr::copy_nonoverlapping(data.add(r * stride), out.add(((y0 + r) * out_w + x0) * 4), cols * 4);
    }
    Ok(())
}

/// blik today: libheif's whole picture, then its rows copied into blik's own Vec.
fn decode_whole(f: &File) -> Result<Vec<u8>, String> {
    unsafe {
        let mut img = std::ptr::null_mut();
        check(
            heif_decode_image(f.handle, &mut img, COLORSPACE_RGB, CHROMA_INTERLEAVED_RGBA, std::ptr::null()),
            "decode",
        )?;
        let mut out = Vec::with_capacity(f.width * f.height * 4);
        let r = paste(img, out.as_mut_ptr(), f.width, f.height, 0, 0);
        heif_image_release(img);
        r?;
        out.set_len(f.width * f.height * 4);
        Ok(out)
    }
}

struct OutPtr(*mut u8);
unsafe impl Sync for OutPtr {}

impl OutPtr {
    // A method, so a closure captures the whole wrapper (edition 2021 would capture the bare field).
    fn get(&self) -> *mut u8 {
        self.0
    }
}

/// Each tile decoded on its own (workers take the next tile index) and pasted into one Vec. With
/// `own_ctx` every worker opens its own context over the same bytes (no copy).
fn decode_tiles(f: &File, bytes: &[u8], threads: usize, own_ctx: bool) -> Result<Vec<u8>, String> {
    let t = f.tiling()?;
    let (cols, rows) = (t.num_columns as usize, t.num_rows as usize);
    let (tw, th) = (t.tile_width as usize, t.tile_height as usize);
    let mut out: Vec<u8> = Vec::with_capacity(f.width * f.height * 4);
    let ptr = OutPtr(out.as_mut_ptr());
    let next = AtomicUsize::new(0);
    let results: Vec<Result<(), String>> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| -> Result<(), String> {
                    let own = if own_ctx { Some(File::open(bytes)?) } else { None };
                    let handle = own.as_ref().map_or(f.handle, |o| o.handle);
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= cols * rows {
                            return Ok(());
                        }
                        let (tx, ty) = (i % cols, i / cols);
                        unsafe {
                            let mut img = std::ptr::null_mut();
                            check(
                                heif_image_handle_decode_image_tile(
                                    handle,
                                    &mut img,
                                    COLORSPACE_RGB,
                                    CHROMA_INTERLEAVED_RGBA,
                                    std::ptr::null(),
                                    tx as u32,
                                    ty as u32,
                                ),
                                "tile",
                            )?;
                            let r = paste(img, ptr.get(), f.width, f.height, tx * tw, ty * th);
                            heif_image_release(img);
                            r?;
                        }
                    }
                })
            })
            .collect();
        workers.into_iter().map(|w| w.join().unwrap_or_else(|_| Err("worker panicked".into()))).collect()
    });
    for r in results {
        r?;
    }
    // Every byte was written: the tiles cover the picture (num_columns * tile_width >= width).
    if cols * tw < f.width || rows * th < f.height {
        return Err(format!("tiles {cols}x{rows} of {tw}x{th} do not cover {}x{}", f.width, f.height));
    }
    unsafe { out.set_len(f.width * f.height * 4) };
    Ok(out)
}

fn checksum(b: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for c in b.chunks(8) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(w)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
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

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let usage = "usage: heif-tiles info|whole|tiles|tilesctx|diff FILE [THREADS]";
    let mode = args.get(1).ok_or(usage)?;
    let bytes = std::fs::read(args.get(2).ok_or(usage)?).map_err(|e| format!("read: {e}"))?;
    let threads: usize = args.get(3).map(|t| t.parse().map_err(|_| usage)).transpose()?.unwrap_or(1);
    check(unsafe { heif_init(std::ptr::null_mut()) }, "init")?;
    let t0 = Instant::now();
    let f = File::open(&bytes)?;
    match mode.as_str() {
        "info" => {
            let t = f.tiling()?;
            println!(
                "size={}x{} tiles={}x{} tile={}x{} offset={},{} libheif_threads={}",
                f.width,
                f.height,
                t.num_columns,
                t.num_rows,
                t.tile_width,
                t.tile_height,
                t.left_offset,
                t.top_offset,
                unsafe { heif_context_get_max_decoding_threads(f.ctx) }
            );
        }
        "whole" | "tiles" | "tilesctx" => {
            let out = match mode.as_str() {
                "whole" => decode_whole(&f)?,
                m => decode_tiles(&f, &bytes, threads, m == "tilesctx")?,
            };
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            println!(
                "mode={mode} threads={threads} ms={ms:.0} sum={:016x} vmhwm_mb={} rgba_mb={}",
                checksum(&out),
                vmhwm_kb() / 1024,
                out.len() / (1024 * 1024)
            );
        }
        "diff" => {
            let t = f.tiling()?;
            let (tw, th) = (t.tile_width as usize, t.tile_height as usize);
            let a = decode_whole(&f)?;
            let b = decode_tiles(&f, &bytes, threads, true)?;
            let (mut differ, mut off_edge, mut max) = (0u64, 0u64, 0u8);
            for (i, (pa, pb)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
                let d = pa.iter().zip(pb).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
                if d > 0 {
                    differ += 1;
                    max = max.max(d);
                    let (x, y) = (i % f.width, i / f.width);
                    let edge = x % tw == 0 || x % tw == tw - 1 || y % th == 0 || y % th == th - 1;
                    if !edge {
                        off_edge += 1;
                    }
                }
            }
            println!("mode=diff threads={threads} pixels={} differ={differ} off_edge={off_edge} max={max}", a.len() / 4);
        }
        _ => return Err(usage.into()),
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("heif-tiles: {e}");
        std::process::exit(1);
    }
}
