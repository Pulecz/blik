//! A grid HEIF / AVIF decoded tile by tile into blik's one RGBA buffer (T-148, D-216).
//!
//! libheif's whole-picture decode builds its own RGBA picture, which blik then copies into its buffer:
//! a 216 MP grid HEIF held both at once, 2.24x its RGBA (1840 MiB), and was killed under a 1.5 GiB
//! cap. Here each tile of the grid is decoded on its own and its rows are copied straight into the one
//! buffer blik keeps; S25 (journal 0191) measured 1.37x (1129 MiB) and 0.81x today's time with one
//! libheif context per worker on 4 workers (a shared context decodes one tile at a time), pixels equal.
//!
//! libheif-rs 1.1 cannot reach libheif's tile API (libheif >= 1.19), so this is blik's own FFI to the
//! seventeen functions it needs, as `webp.rs` does for libwebp; the S25 spike's code is not reused.
//!
//! [`decode`] answers `Ok(None)` for every picture it leaves to the whole-picture path: one tile (most
//! HEIF / AVIF files), a transformed picture (`irot` / `imir` / `clap`: its tiles sit in another
//! coordinate system), tiles that do not cover the picture, or extra dimensions.

use crate::{DecodeError, DecodedImage};
use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

/// Workers that decode tiles; S25: 4 match libheif's own 4 threads in time, each extra one costs
/// 15-28 MiB on 2048 px tiles.
const WORKERS: usize = 4;

#[repr(C)]
#[derive(Clone, Copy)]
struct HeifError {
    code: c_int,
    subcode: c_int,
    message: *const c_char,
}

/// `struct heif_image_tiling` (libheif/heif_tiling.h, version 1).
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

/// `struct heif_security_limits` (libheif/heif_security.h) up to its version 2 field
/// `max_total_memory` (libheif 1.20), the prefix blik reads and writes in the context's own struct
/// (T-422); the later versions' fields follow it there, untouched.
#[repr(C)]
struct Limits {
    version: u8,
    max_image_size_pixels: u64,
    max_number_of_tiles: u64,
    max_bayer_pattern_pixels: u32,
    max_items: u32,
    max_color_profile_size: u32,
    max_memory_block_size: u64,
    max_components: u32,
    max_iloc_extents_per_item: u32,
    max_size_entity_group: u32,
    max_children_per_box: u32,
    max_total_memory: u64,
}

enum Ctx {}
enum Handle {}
enum Image {}

/// heif_error_Memory_allocation_error: also what a passed limit of the context comes back as.
const MEMORY_ERROR: c_int = 6;
const COLORSPACE_RGB: c_int = 1; // heif_colorspace_RGB
const CHROMA_MONOCHROME: c_int = 0;
const CHROMA_420: c_int = 1;
const CHROMA_INTERLEAVED_RGBA: c_int = 11; // heif_chroma_interleaved_RGBA: 8 bits a channel, as today's path
const CHANNEL_INTERLEAVED: c_int = 10; // heif_channel_interleaved

#[link(name = "heif")]
extern "C" {
    fn heif_context_alloc() -> *mut Ctx;
    fn heif_context_free(ctx: *mut Ctx);
    fn heif_context_get_security_limits(ctx: *const Ctx) -> *mut Limits;
    fn heif_context_read_from_memory_without_copy(
        ctx: *mut Ctx,
        mem: *const c_void,
        size: usize,
        options: *const c_void,
    ) -> HeifError;
    fn heif_context_get_primary_image_handle(ctx: *mut Ctx, out: *mut *mut Handle) -> HeifError;
    fn heif_image_handle_release(handle: *const Handle);
    fn heif_image_handle_get_item_id(handle: *const Handle) -> u32;
    fn heif_item_get_transformation_properties(
        ctx: *const Ctx,
        id: u32,
        out_list: *mut u32,
        count: c_int,
    ) -> c_int;
    fn heif_image_handle_get_image_tiling(
        handle: *const Handle,
        process_image_transformations: c_int,
        out: *mut Tiling,
    ) -> HeifError;
    fn heif_image_handle_decode_image_tile(
        handle: *const Handle,
        out: *mut *mut Image,
        colorspace: c_int,
        chroma: c_int,
        options: *const c_void,
        tile_x: u32,
        tile_y: u32,
    ) -> HeifError;
    fn heif_image_handle_get_width(handle: *const Handle) -> c_int;
    fn heif_image_handle_get_height(handle: *const Handle) -> c_int;
    fn heif_image_handle_has_alpha_channel(handle: *const Handle) -> c_int;
    fn heif_image_handle_get_luma_bits_per_pixel(handle: *const Handle) -> c_int;
    fn heif_image_handle_get_preferred_decoding_colorspace(
        handle: *const Handle,
        out_colorspace: *mut c_int,
        out_chroma: *mut c_int,
    ) -> HeifError;
    fn heif_decode_image(
        handle: *const Handle,
        out: *mut *mut Image,
        colorspace: c_int,
        chroma: c_int,
        options: *const c_void,
    ) -> HeifError;
    fn heif_image_get_plane_readonly2(
        image: *const Image,
        channel: c_int,
        out_stride: *mut usize,
    ) -> *const u8;
    fn heif_image_get_width(image: *const Image, channel: c_int) -> c_int;
    fn heif_image_get_height(image: *const Image, channel: c_int) -> c_int;
    fn heif_image_release(image: *const Image);
}

fn check(e: HeifError, what: &str) -> Result<(), DecodeError> {
    if e.code == 0 {
        return Ok(());
    }
    let msg = if e.message.is_null() {
        String::new()
    } else {
        // SAFETY: libheif's error text is a NUL-terminated static string
        unsafe { CStr::from_ptr(e.message) }
            .to_string_lossy()
            .into_owned()
    };
    Err(DecodeError::Format(format!("heif {what}: {msg}")))
}

/// A libheif context over bytes the caller keeps alive, and its primary picture's handle.
struct Opened<'a> {
    ctx: *mut Ctx,
    handle: *mut Handle,
    _bytes: std::marker::PhantomData<&'a [u8]>,
}

impl<'a> Opened<'a> {
    fn new(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        // SAFETY: a fresh context; libheif reads `bytes` without copying, and `Opened` borrows them for
        // its whole life ('a), so they outlive the context
        let ctx = unsafe { heif_context_alloc() };
        if ctx.is_null() {
            return Err(DecodeError::Format("heif: no context".into()));
        }
        let mut opened = Opened {
            ctx,
            handle: std::ptr::null_mut(),
            _bytes: std::marker::PhantomData,
        };
        check(
            // SAFETY: a live context and a pointer / length of live bytes
            unsafe {
                heif_context_read_from_memory_without_copy(
                    ctx,
                    bytes.as_ptr().cast(),
                    bytes.len(),
                    std::ptr::null(),
                )
            },
            "read",
        )?;
        check(
            // SAFETY: a context that read the file; the handle is released in Drop
            unsafe { heif_context_get_primary_image_handle(ctx, &mut opened.handle) },
            "primary picture",
        )?;
        Ok(opened)
    }

    /// T-422 (auditer 5d0abcddd3adbefe): the context's own memory budget, `bytes` at most. A tile's
    /// coded stream larger than the size its grid declares is decoded by libheif at the coded size,
    /// allocated before blik sees it; libheif counts its context's allocations against
    /// `max_total_memory` and refuses the one past it, so a lying tile costs at most this worker's
    /// share of the ceiling. A libheif without the field (before 1.20) is refused, loudly.
    fn budget(&self, bytes: u64) -> Result<(), DecodeError> {
        // SAFETY: a live context; libheif hands out the context's own limits for the caller to change
        let limits = unsafe { heif_context_get_security_limits(self.ctx) };
        // SAFETY: a non-null pointer to the context's limits, alive with the context
        let Some(limits) = (unsafe { limits.as_mut() }) else {
            return Err(DecodeError::Format(
                "heif: no security limits on the context".into(),
            ));
        };
        if limits.version < 2 {
            return Err(DecodeError::Format(format!(
                "heif: libheif's limits are version {}, before 1.20: no memory budget for a grid",
                limits.version
            )));
        }
        // 0 is libheif's "no limit"
        let own = limits.max_total_memory;
        limits.max_total_memory = if own == 0 { bytes } else { own.min(bytes) };
        Ok(())
    }

    /// The bytes a pixel libheif takes at its peak beside blik's copy, measured with 1.23 on pictures of 15 megapixels
    /// (T-587): the colour planes, and what it makes of them on the way to RGBA. A picture that does not say is taken for the
    /// largest kind.
    fn bytes_a_pixel(&self) -> u64 {
        let (mut space, mut chroma) = (0, -1);
        // SAFETY: a live handle, and two numbers libheif writes
        let (alpha, bits, said) = unsafe {
            (
                heif_image_handle_has_alpha_channel(self.handle) != 0,
                heif_image_handle_get_luma_bits_per_pixel(self.handle),
                heif_image_handle_get_preferred_decoding_colorspace(
                    self.handle,
                    &mut space,
                    &mut chroma,
                ),
            )
        };
        let small = said.code == 0 && [CHROMA_MONOCHROME, CHROMA_420].contains(&chroma);
        match (small, bits == 8) {
            (true, true) if !alpha => 7,
            (true, true) => 12,
            (true, false) | (false, true) => 12,
            (false, false) => 24,
        }
    }

    /// The grid's tiling as stored, or None when blik leaves the picture to the whole-picture path.
    fn tiling(&self) -> Result<Option<Tiling>, DecodeError> {
        // SAFETY: a live handle and context
        let transforms = unsafe {
            heif_item_get_transformation_properties(
                self.ctx,
                heif_image_handle_get_item_id(self.handle),
                std::ptr::null_mut(),
                0,
            )
        };
        if transforms != 0 {
            return Ok(None);
        }
        let mut t = Tiling {
            version: 1,
            ..Tiling::default()
        };
        check(
            // SAFETY: a live handle and a version-1 struct to fill
            unsafe { heif_image_handle_get_image_tiling(self.handle, 0, &mut t) },
            "tiling",
        )?;
        Ok(usable(&t).then_some(t))
    }

    /// Decode tile (x, y) of the grid into a picture of its own (released when dropped).
    fn decode_tile(&self, x: u32, y: u32) -> Result<Tile, DecodeError> {
        let mut image = std::ptr::null_mut();
        check(
            // SAFETY: a live handle; libheif allocates the tile's picture, which `Tile` releases
            unsafe {
                heif_image_handle_decode_image_tile(
                    self.handle,
                    &mut image,
                    COLORSPACE_RGB,
                    CHROMA_INTERLEAVED_RGBA,
                    std::ptr::null(),
                    x,
                    y,
                )
            },
            "tile",
        )?;
        if image.is_null() {
            return Err(DecodeError::Format(format!(
                "heif tile {x},{y}: no picture"
            )));
        }
        Ok(Tile(image))
    }
}

/// Room for a coded picture larger than the declared one, as in a photo cropped without a new encode: for a whole picture
/// that did not fit without it, and for each tile of a grid.
const SPARE: u64 = 256 << 20;
const TILE_SPARE: u64 = 16 << 20;

/// The spare room of a whole picture's decode.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Room {
    /// For the edge that a coded picture has beside the declared one. With `SPARE` for each, a folder of 25 megapixel AVIFs
    /// took a third longer under a ceiling of 2048 MB, since fewer were decoded at once.
    Usual,
    Large,
}

/// What libheif may take for a whole picture beside blik's copy: `each` byte a pixel (`bytes_a_pixel`) and the spare room,
/// or what the ceiling leaves of it. With blik's copy that is what is counted in (auditer 7ce5d868).
fn whole_budget(
    (width, height): (u32, u32),
    each: u64,
    room: Room,
    max_mb: usize,
) -> Result<u64, DecodeError> {
    let pixels = crate::decode::rgba_bytes(width, height) / 4;
    let need = pixels.saturating_mul(4 + each);
    let spare = match room {
        Room::Usual => (pixels.saturating_mul(each) / 8 + (8 << 20)).min(SPARE),
        Room::Large => SPARE,
    };
    let held = need
        .saturating_add(spare)
        .min(crate::decode::most_bytes(max_mb));
    crate::decode::check_and_hold((width, height), need, held, max_mb)?;
    Ok(held - pixels * 4)
}

/// The file opened for a whole picture's decode, its declared size checked against blik's ceiling and
/// its context under a budget (auditer fb920b15): a coded picture larger than the declared one is
/// allocated by libheif before blik sees it.
fn open_whole(bytes: &[u8], room: Room, max_mb: usize) -> Result<Opened<'_>, DecodeError> {
    let opened = Opened::new(bytes)?;
    // SAFETY: a live handle
    let (w, h) = unsafe {
        (
            heif_image_handle_get_width(opened.handle),
            heif_image_handle_get_height(opened.handle),
        )
    };
    let (Ok(w), Ok(h)) = (u32::try_from(w), u32::try_from(h)) else {
        return Err(DecodeError::Format("heif: no size".into()));
    };
    // T-566: libheif's own copies are counted too, they were three times the ceiling for a picture just under it
    opened.budget(whole_budget((w, h), opened.bytes_a_pixel(), room, max_mb)?)?;
    Ok(opened)
}

/// One try of `decode_whole`: libheif's picture, for `Tile` to release, or its error, whose text lives with the context.
#[allow(clippy::type_complexity)]
fn whole_in(
    bytes: &[u8],
    room: Room,
    max_mb: usize,
) -> Result<(Opened<'_>, Result<*mut Image, HeifError>), DecodeError> {
    let opened = open_whole(bytes, room, max_mb)?;
    let mut image = std::ptr::null_mut();
    // SAFETY: a live handle; libheif allocates the picture, which `Tile` releases
    let said = unsafe {
        heif_decode_image(
            opened.handle,
            &mut image,
            COLORSPACE_RGB,
            CHROMA_INTERLEAVED_RGBA,
            std::ptr::null(),
        )
    };
    let made = if said.code == 0 { Ok(image) } else { Err(said) };
    Ok((opened, made))
}

/// The picture as libheif decodes it whole, every transformation done, copied into blik's buffer.
pub fn decode_whole(bytes: &[u8], max_mb: usize) -> Result<DecodedImage, DecodeError> {
    let (_opened, image) = match whole_in(bytes, Room::Usual, max_mb)? {
        (opened, Err(e)) if e.code == MEMORY_ERROR => {
            // what it took is freed before the larger room is waited for
            drop(opened);
            whole_in(bytes, Room::Large, max_mb)?
        }
        done => done,
    };
    let image = image.or_else(|e| check(e, "decode").map(|()| std::ptr::null_mut()))?;
    if image.is_null() {
        return Err(DecodeError::Format("heif: no picture".into()));
    }
    let image = Tile(image);
    let (data, stride, width, height) = image.plane()?;
    if height == 0 {
        return Err(DecodeError::Format("heif: no rows".into()));
    }
    // SAFETY: libheif's plane holds `height` rows of `stride` bytes, and `plane` checked that a row
    // fits its stride; it stays valid until `image` is dropped
    let plane = unsafe { std::slice::from_raw_parts(data, stride * (height - 1) + width * 4) };
    crate::decode::copy_rgba8_plane(
        "heif",
        crate::decode::PlaneGeometry {
            width: width as u32,
            height: height as u32,
            stride,
            // the chroma asked for: four channels of 8 bits
            storage_bits: 32,
            range_bits: 8,
        },
        plane,
    )
}

/// One decoded picture (a tile, or the whole), released once when dropped.
struct Tile(*mut Image);

impl Drop for Tile {
    fn drop(&mut self) {
        // SAFETY: the picture libheif gave `decode_tile` or `decode_whole`, released once
        unsafe { heif_image_release(self.0) };
    }
}

impl Tile {
    /// The RGBA plane: its first byte, the bytes from row to row, its width and height.
    fn plane(&self) -> Result<(*const u8, usize, usize, usize), DecodeError> {
        let mut stride = 0usize;
        // SAFETY: a live decoded picture; the plane stays valid until the picture is released
        let data =
            unsafe { heif_image_get_plane_readonly2(self.0, CHANNEL_INTERLEAVED, &mut stride) };
        // SAFETY: as above
        let (w, h) = unsafe {
            (
                heif_image_get_width(self.0, CHANNEL_INTERLEAVED),
                heif_image_get_height(self.0, CHANNEL_INTERLEAVED),
            )
        };
        let (Ok(w), Ok(h)) = (usize::try_from(w), usize::try_from(h)) else {
            return Err(DecodeError::Format("heif: a picture without a size".into()));
        };
        if data.is_null() || stride < w * 4 {
            return Err(DecodeError::Format("heif: no RGBA plane".into()));
        }
        Ok((data, stride, w, h))
    }

    /// Copy this tile, column `x` of the grid, into `band` (the picture's rows of its tile row,
    /// `width` pixels each), clipped where the grid overhangs the picture.
    fn paste(&self, x: u32, t: &Tiling, band: &mut [u8], width: usize) -> Result<(), DecodeError> {
        let (data, stride, tw, th) = self.plane()?;
        let x0 = x as usize * t.tile_width as usize;
        let rows_in_band = band.len() / (width * 4);
        let cols = (t.tile_width as usize).min(width.saturating_sub(x0));
        let rows = (t.tile_height as usize).min(rows_in_band);
        if tw < cols || th < rows {
            return Err(DecodeError::Format(format!(
                "heif tile column {x}: {tw} x {th}, smaller than its {cols} x {rows} place"
            )));
        }
        if rows == 0 || cols == 0 {
            return Ok(());
        }
        // SAFETY: libheif's plane holds `th` rows of `stride` bytes (stride >= tw * 4); the slice
        // covers the first `rows` rows up to `cols * 4` bytes in the last, all inside it
        let plane = unsafe { std::slice::from_raw_parts(data, stride * (rows - 1) + cols * 4) };
        for r in 0..rows {
            let dst = (r * width + x0) * 4;
            band[dst..dst + cols * 4].copy_from_slice(&plane[r * stride..r * stride + cols * 4]);
        }
        Ok(())
    }
}

impl Drop for Opened<'_> {
    fn drop(&mut self) {
        // SAFETY: release what `new` took, each once; a null handle (a failed read) is skipped
        unsafe {
            if !self.handle.is_null() {
                heif_image_handle_release(self.handle);
            }
            heif_context_free(self.ctx);
        }
    }
}

/// The picture's rows cut in one band per tile row: disjoint slices of the one buffer, each
/// behind its own lock, held only while a decoded tile is copied in.
type Bands<'b> = [Mutex<&'b mut [u8]>];

/// Whether blik cuts this grid in bands itself, else the whole-picture path answers for it.
/// More than one tile, and few enough to count in a u32 (a grid holds at most 256 x 256); a grid
/// whose own size is 0 wide or high is no picture to cut in bands (T-316: the bands of 0 bytes
/// panicked). T-373: the columns and rows are exactly the ones that cover the picture, no whole
/// spare row or column: a spare row has no band for `work` to paste into (it panicked), and a tile
/// far larger than its picture would be decoded whole at its coded size before `paste` clips it.
fn usable(t: &Tiling) -> bool {
    let plain = t.number_of_extra_dimensions == 0 && t.top_offset == 0 && t.left_offset == 0;
    let tiles = u64::from(t.num_columns) * u64::from(t.num_rows);
    let tiled = (2..=1 << 20).contains(&tiles)
        && t.tile_width > 0
        && t.tile_height > 0
        && t.image_width > 0
        && t.image_height > 0;
    tiled
        && plain
        && t.num_columns == t.image_width.div_ceil(t.tile_width)
        && t.num_rows == t.image_height.div_ceil(t.tile_height)
}

/// The workers for this grid: at most `WORKERS`, one a tile, one a core.
fn workers_for(t: &Tiling) -> usize {
    WORKERS
        .min((u64::from(t.num_columns) * u64::from(t.num_rows)) as usize)
        .min(std::thread::available_parallelism().map_or(1, |n| n.get()))
        .max(1)
}

/// T-373: the picture's buffer plus the tiles in flight (one decoded tile per worker, RGBA at its
/// coded size) under the decode ceiling (D-202), checked before either exists. Gives what libheif may take for each
/// worker's tile, which is counted in too.
fn in_flight_fits(
    t: &Tiling,
    each: u64,
    workers: usize,
    max_mb: usize,
) -> Result<u64, DecodeError> {
    let picture = crate::decode::rgba_bytes(t.image_width, t.image_height);
    let tiles =
        crate::decode::rgba_bytes(t.tile_width, t.tile_height).saturating_mul(workers as u64);
    let need = picture.saturating_add(tiles);
    if need > max_mb as u64 * 1024 * 1024 {
        return Err(DecodeError::Format(format!(
            "heif: {} x {} in {} x {} tiles needs {} MB with {workers} tiles in flight, over the \
             {max_mb} MB limit ([perf] decode_max_mb)",
            t.image_width,
            t.image_height,
            t.tile_width,
            t.tile_height,
            need.div_ceil(1024 * 1024)
        )));
    }
    // T-579: counted beside the other decodes with what libheif takes for those tiles (`each` byte a pixel)
    let own = (tiles / 4).saturating_mul(each);
    let held = (need.saturating_add(own))
        .saturating_add(TILE_SPARE * workers as u64)
        .min(crate::decode::most_bytes(max_mb));
    crate::decode::check_and_hold((t.image_width, t.image_height), need, held, max_mb)?;
    Ok((held - picture) / workers as u64)
}

/// One worker's loop: take the next tile in row order, decode it, copy it into its band. Tiles,
/// not tile rows, are handed out, so no worker idles while another finishes a row (a 12 MP phone
/// grid has 6 rows for 4 workers). On an error the counter is pushed past the end and the others
/// stop at their next tile.
fn work(
    opened: &Opened<'_>,
    bands: &Bands<'_>,
    next: &AtomicU32,
    t: &Tiling,
    width: usize,
) -> Result<(), DecodeError> {
    let total = t.num_columns * t.num_rows;
    loop {
        let i = next.fetch_add(1, Ordering::Relaxed);
        if i >= total {
            return Ok(());
        }
        let (x, y) = (i % t.num_columns, i / t.num_columns);
        let pasted = opened.decode_tile(x, y).and_then(|tile| {
            let mut band = bands[y as usize].lock().unwrap_or_else(|p| p.into_inner());
            tile.paste(x, t, &mut band, width)
        });
        if pasted.is_err() {
            next.store(total, Ordering::Relaxed);
            return pasted;
        }
    }
}

/// The grid picture of `bytes` decoded tile by tile into one RGBA buffer, upright as stored, or
/// `Ok(None)` when it is left to the whole-picture path (see the module note). `max_mb` is blik's
/// decode ceiling (D-202), checked before the buffer exists.
pub fn decode(bytes: &[u8], max_mb: usize) -> Result<Option<DecodedImage>, DecodeError> {
    let first = Opened::new(bytes)?;
    let Some(t) = first.tiling()? else {
        return Ok(None);
    };
    let workers = workers_for(&t);
    // T-422: each worker's context is held to its share of what is counted in
    let share = in_flight_fits(&t, first.bytes_a_pixel(), workers, max_mb)?;
    first.budget(share)?;
    let (width, height) = (t.image_width as usize, t.image_height as usize);
    let mut rgba = vec![0u8; width * height * 4];
    let bands: Vec<Mutex<&mut [u8]>> = rgba
        .chunks_mut(t.tile_height as usize * width * 4)
        .map(Mutex::new)
        .collect();
    let next = AtomicU32::new(0);
    let results: Vec<Result<(), DecodeError>> = std::thread::scope(|s| {
        // workers 1.. on their own threads, each with its own libheif context: a shared context
        // decodes one tile at a time (S25); this thread is worker 0, on the context it already has
        let spawned: Vec<_> = (1..workers)
            .map(|_| {
                let (bands, next, t) = (&bands[..], &next, &t);
                s.spawn(move || {
                    let opened = Opened::new(bytes)?;
                    opened.budget(share)?;
                    work(&opened, bands, next, t, width)
                })
            })
            .collect();
        let mut results = vec![work(&first, &bands, &next, &t, width)];
        results.extend(spawned.into_iter().map(|w| {
            w.join()
                .unwrap_or_else(|_| Err(DecodeError::Format("heif: a tile worker panicked".into())))
        }));
        results
    });
    drop(bands);
    for r in results {
        r?;
    }
    Ok(Some(DecodedImage {
        width: t.image_width,
        height: t.image_height,
        rgba,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(columns: u32, rows: u32, tile: (u32, u32), image: (u32, u32)) -> Tiling {
        Tiling {
            version: 1,
            num_columns: columns,
            num_rows: rows,
            tile_width: tile.0,
            tile_height: tile.1,
            image_width: image.0,
            image_height: image.1,
            ..Tiling::default()
        }
    }

    /// T-373: a grid is cut in bands only when its columns and rows are exactly the picture's; a
    /// phone's 512 px grid with a cropped last row and column is one.
    /// T-561: a declared size past 64 bits gives the largest budget, not a small one.
    #[test]
    fn a_whole_budget_never_wraps() {
        let budget = |size, room, max_mb| whole_budget(size, 7, room, max_mb);
        for room in [Room::Usual, Room::Large] {
            assert!(budget((1 << 31, 1 << 31), room, 1 << 20).is_err());
        }
        assert_eq!(budget((10, 10), Room::Large, 2048).unwrap(), 700 + SPARE);
    }

    /// auditer 7ce5d868 (T-591): what libheif may take was more than what was counted beside the other decodes.
    #[test]
    fn libheif_takes_no_more_than_is_counted_in() {
        for (w, h, max_mb) in [(4000, 3000, 2048), (4000, 3000, 256), (10, 10, 300)] {
            let _picture = crate::share::Scope::enter();
            let copy = u64::from(w * h * 4);
            for room in [Room::Usual, Room::Large] {
                let budget = whole_budget((w, h), 7, room, max_mb).unwrap();
                let held = crate::share::held();
                assert_eq!(held, copy + budget, "{w} x {h}, {room:?}, {max_mb} MB");
                assert!(budget >= u64::from(w * h * 7), "and it is enough");
            }
        }
        let phone = grid(8, 6, (512, 512), (4032, 3024));
        for max_mb in [64, 2048] {
            let _picture = crate::share::Scope::enter();
            let share = in_flight_fits(&phone, 7, 4, max_mb).unwrap();
            assert!(4032 * 3024 * 4 + 4 * share <= crate::share::held());
            assert!(share >= 512 * 512 * 11, "a tile and libheif's copies of it");
        }
    }

    #[test]
    fn a_grid_is_taken_only_when_its_tiles_cover_the_picture_exactly() {
        assert!(usable(&grid(8, 6, (512, 512), (4032, 3024))));
        // a spare row: `work` would index a band that does not exist
        assert!(!usable(&grid(8, 7, (512, 512), (4032, 3024))));
        // a spare column
        assert!(!usable(&grid(9, 6, (512, 512), (4032, 3024))));
        // a 2 x 2 picture declaring 2 x 2 tiles of 16384 px
        assert!(!usable(&grid(2, 2, (16384, 16384), (2, 2))));
        // too few tiles to cover is still refused
        assert!(!usable(&grid(7, 6, (512, 512), (4032, 3024))));
    }

    /// T-373: the tiles in flight count against the ceiling with the picture's own buffer.
    /// T-422 (auditer 5d0abcddd3adbefe): the budget lands in the context's own limits, and libheif
    /// holds a tile's decode to it: `grid-64.heic`'s 64 px tile decodes under the share a 64 MB
    /// ceiling gives and is refused under 1000 bytes, by libheif, before blik sees a pixel.
    #[test]
    fn a_workers_context_holds_its_tiles_to_its_share() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/grid-64.heic");
        let bytes = std::fs::read(path).unwrap();
        let roomy = Opened::new(&bytes).unwrap();
        roomy.budget(16 * 1024 * 1024).unwrap();
        // SAFETY: the live context's own limits
        let limits = unsafe { &*heif_context_get_security_limits(roomy.ctx) };
        assert!(limits.version >= 2, "libheif before 1.20");
        assert_eq!(limits.max_total_memory, 16 * 1024 * 1024);
        assert!(roomy.decode_tile(0, 0).is_ok());
        let tight = Opened::new(&bytes).unwrap();
        tight.budget(1000).unwrap();
        assert!(
            tight.decode_tile(0, 0).is_err(),
            "a 64 px tile under 1000 bytes"
        );
        // T-591: a whole HEIC needs no more than the usual room. It stands here, since the rpms leave out this test by name:
        // Fedora and openSUSE have no HEVC decoder
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/grid-alpha-64.heic");
        let heic = std::fs::read(path).unwrap();
        let (_opened, image) = whole_in(&heic, Room::Usual, 512).unwrap();
        drop(Tile(image.ok().expect("a HEIC in the usual room")));
    }

    /// T-587: 10 bits a colour and full colour planes take libheif 24 bytes a pixel, not 7: such a picture of 35 megapixels
    /// was refused by the budget.
    #[test]
    fn a_deep_picture_gets_the_memory_it_takes() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/yuv444-10bit.avif");
        let bytes = std::fs::read(path).unwrap();
        let opened = open_whole(&bytes, Room::Large, 256).unwrap();
        assert_eq!(opened.bytes_a_pixel(), 24);
        // SAFETY: the live context's own limits
        let limits = unsafe { &*heif_context_get_security_limits(opened.ctx) };
        assert_eq!(limits.max_total_memory, (256 << 20) - 16 * 16 * 4);
        assert!(decode_whole(&bytes, 256).is_ok());
    }

    /// T-591: a photo cropped without a new encode is coded larger than it says, here 2048 px a side for 16. The usual room is
    /// not enough for it, and it opens all the same; an ordinary one needs no second try.
    #[test]
    fn a_cropped_picture_gets_the_large_room() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
        let read = |name: &str| std::fs::read(data.join(name)).unwrap();
        let code = |bytes: &[u8], room| match whole_in(bytes, room, 512).unwrap() {
            (_opened, Ok(image)) => {
                drop(Tile(image));
                0
            }
            (_opened, Err(e)) => e.code,
        };
        let cropped = read("cropped-2048.avif");
        assert_eq!(code(&cropped, Room::Usual), MEMORY_ERROR);
        assert_eq!(code(&cropped, Room::Large), 0);
        let image = decode_whole(&cropped, 512).unwrap();
        assert_eq!((image.width, image.height), (16, 16));
        let _picture = crate::share::Scope::enter();
        decode_whole(&cropped, 512).unwrap();
        assert_eq!(crate::share::held(), 16 * 16 * 28 + SPARE, "and is counted");
        for name in ["yuv420.avif", "yuv444-10bit.avif", "yuv444-alpha.avif"] {
            assert_eq!(code(&read(name), Room::Usual), 0, "{name}");
        }
        // under a ceiling that has no room for it, it is refused
        assert!(decode_whole(&cropped, 10).is_err());
    }

    /// auditer fb920b15: a picture that is no grid is decoded under a budget too.
    #[test]
    fn a_whole_picture_has_a_memory_budget() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/yuv420.avif");
        let bytes = std::fs::read(path).unwrap();
        let opened = open_whole(&bytes, Room::Usual, 256).unwrap();
        // SAFETY: the live context's own limits
        let limits = unsafe { &*heif_context_get_security_limits(opened.ctx) };
        assert!(limits.max_total_memory < 9 * 1024 * 1024);
        assert!(decode_whole(&bytes, 256).is_ok());
        // T-566: libheif's share grows with the picture, whatever the ceiling, and counts against it
        assert_eq!(opened.bytes_a_pixel(), 7);
        let large = whole_budget((20_000, 20_000), 7, Room::Large, 1 << 14).unwrap();
        assert_eq!(large, 2_800_000_000 + SPARE);
        let small = open_whole(&bytes, Room::Usual, 0)
            .err()
            .map(|e| e.to_string());
        assert!(small.unwrap().contains("over the 0 MB limit"));
    }

    #[test]
    fn the_tiles_in_flight_count_against_the_ceiling() {
        let phone = grid(8, 6, (512, 512), (4032, 3024));
        assert!(in_flight_fits(&phone, 7, 4, 64).is_ok());
        // two 8192 px tiles of a 16384 x 8192 picture: 512 MB of picture, 256 MB a tile
        let wide = grid(2, 1, (8192, 8192), (16384, 8192));
        assert!(usable(&wide));
        assert!(in_flight_fits(&wide, 7, 1, 1000).is_ok(), "768 MB");
        assert!(in_flight_fits(&wide, 7, 2, 1000).is_err(), "1024 MB");
        // T-579 (auditer b0a71e3e): beside the other decodes with libheif's own copies of those tiles
        {
            let _picture = crate::share::Scope::enter();
            in_flight_fits(&phone, 7, 4, 256).unwrap();
            let tiles = 4 * 512 * 512 * 4;
            let all = 4032 * 3024 * 4 + tiles + tiles + tiles / 4 * 3 + 4 * TILE_SPARE;
            assert_eq!(crate::share::held(), all);
        }
        // T-566: a tile as large as a number goes came out as nothing
        let endless = grid(1, 1, (1 << 31, 1 << 31), (64, 64));
        assert!(in_flight_fits(&endless, 7, 4, 1000).is_err());
        assert!(
            crate::decode::check_size(16384, 8192, 1000).is_ok(),
            "the picture alone fits"
        );
    }
}
