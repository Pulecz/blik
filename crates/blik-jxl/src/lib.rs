//! `libblik_jxl.so` (T-347, D-338, DESIGN 37): blik's JPEG XL decoding and `recompress --restore`
//! through the system libjxl, in a module blik opens at its first JPEG XL. blik itself links no
//! libjxl, so a libjxl upgrade that moves its soname pauses JPEG XL instead of stopping blik before
//! its first line (POSTMORTEM 2026-11-20).
//!
//! One exported symbol, [`blik_jxl_vtable`]; every entry point catches a panic before the C boundary
//! (spike S35). Everything goes event by event through jpegxl-sys: blik's ceiling is checked at the
//! file's header, before libjxl makes a frame (blik's own `AllocFn` decides), libjxl writes into the
//! buffer blik keeps, so a picture costs its RGBA once (T-149, D-206), and what libjxl takes for
//! itself comes from a budget (T-566, D-464).

use blik_jxl_abi as abi;
use jpegxl_sys::common::memory_manager::JxlMemoryManager;
use jpegxl_sys::common::types::{JxlDataType, JxlEndianness, JxlPixelFormat};
use jpegxl_sys::decode::{
    JxlColorProfileTarget, JxlDecoder, JxlDecoderCloseInput, JxlDecoderCreate, JxlDecoderDestroy,
    JxlDecoderGetBasicInfo, JxlDecoderGetColorAsICCProfile, JxlDecoderGetICCProfileSize,
    JxlDecoderImageOutBufferSize, JxlDecoderProcessInput, JxlDecoderReleaseJPEGBuffer,
    JxlDecoderSetImageOutBuffer, JxlDecoderSetInput, JxlDecoderSetJPEGBuffer,
    JxlDecoderSetParallelRunner, JxlDecoderStatus, JxlDecoderSubscribeEvents, JxlSignature,
    JxlSignatureCheck,
};
use jpegxl_sys::metadata::codestream_header::JxlBasicInfo;
use jpegxl_sys::threads::resizable_parallel_runner::{
    JxlResizableParallelRunner, JxlResizableParallelRunnerCreate,
    JxlResizableParallelRunnerDestroy, JxlResizableParallelRunnerSetThreads,
    JxlResizableParallelRunnerSuggestThreads,
};
use std::ffi::c_void;
use std::mem::{ManuallyDrop, MaybeUninit};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::{Duration, Instant};

/// The longest one file may take; an animation is decoded to its last frame, and can name millions.
const TIME_MOST: Duration = Duration::from_secs(60);

/// Why a decode stopped.
#[derive(Debug)]
pub enum Fail {
    /// The buffer was refused (the caller's ceiling); the caller knows why.
    Refused,
    /// libjxl or the file: the reason, for the viewer's line.
    Msg(String),
}

fn fail(m: impl Into<String>) -> Fail {
    Fail::Msg(m.into())
}

fn ok(status: JxlDecoderStatus, what: &str) -> Result<(), Fail> {
    if status == JxlDecoderStatus::Success {
        Ok(())
    } else {
        Err(fail(format!("libjxl could not {what}")))
    }
}

/// The bytes libjxl may still take, and whether it asked for more.
struct Budget {
    most: u64,
    left: AtomicI64,
    short: AtomicBool,
}

/// The space before each block that holds its size: 16 bytes keep the alignment malloc gives.
const HEAD: usize = 16;

/// libjxl's malloc: null once the `budget` is used up, which libjxl answers with an error.
///
/// # Safety
/// `budget` is the [`Session`]'s live one.
unsafe extern "C-unwind" fn budget_alloc(budget: *mut c_void, size: usize) -> *mut c_void {
    // SAFETY: the caller's promise; atomics, for libjxl allocates on several threads
    let budget = unsafe { &*budget.cast::<Budget>() };
    let counted = size.checked_add(HEAD).and_then(|n| i64::try_from(n).ok());
    let Some((all, n)) = counted.map(|n| (n as usize, n)) else {
        return std::ptr::null_mut();
    };
    if budget.left.fetch_sub(n, Ordering::Relaxed) < n {
        budget.left.fetch_add(n, Ordering::Relaxed);
        budget.short.store(true, Ordering::Relaxed);
        return std::ptr::null_mut();
    }
    // SAFETY: a size above zero
    let block = unsafe { libc::malloc(all) };
    if block.is_null() {
        budget.left.fetch_add(n, Ordering::Relaxed);
        return block;
    }
    // SAFETY: `block` has at least HEAD bytes, aligned for a usize
    unsafe {
        block.cast::<usize>().write(all);
        block.cast::<u8>().add(HEAD).cast()
    }
}

/// libjxl's free, which gives the block's size back to the budget.
///
/// # Safety
/// `budget` as in [`budget_alloc`]; `at` null or a block it gave, freed once.
unsafe extern "C-unwind" fn budget_free(budget: *mut c_void, at: *mut c_void) {
    if at.is_null() {
        return;
    }
    // SAFETY: the caller's promises: the size stands HEAD bytes before what was given out
    unsafe {
        let block = at.cast::<u8>().sub(HEAD);
        let all = block.cast::<usize>().read();
        let budget = &*budget.cast::<Budget>();
        budget.left.fetch_add(all as i64, Ordering::Relaxed);
        libc::free(block.cast());
    }
}

/// One file in one decoder with its thread runner and its budget.
struct Session<'a> {
    dec: *mut JxlDecoder,
    /// libjxl's resizable thread runner (swayimg's way, spike S20: a thread count per picture).
    runner: *mut c_void,
    /// Boxed, for the decoder keeps its address.
    budget: Box<Budget>,
    until: Instant,
    _bytes: std::marker::PhantomData<&'a [u8]>,
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        // SAFETY: both made in `open` (or still null), destroyed once, the decoder before the runner it uses;
        // the budget is a field, so it outlives both
        unsafe {
            if !self.dec.is_null() {
                JxlDecoderDestroy(self.dec);
            }
            if !self.runner.is_null() {
                JxlResizableParallelRunnerDestroy(self.runner);
            }
        }
    }
}

impl<'a> Session<'a> {
    /// A decoder on `bytes` that stops at `events`; libjxl takes at most `most` bytes for itself.
    fn open(bytes: &'a [u8], events: &[JxlDecoderStatus], most: u64) -> Result<Session<'a>, Fail> {
        // SAFETY: a live slice of `bytes.len()` bytes
        let sig = unsafe { JxlSignatureCheck(bytes.as_ptr(), bytes.len()) };
        if !matches!(sig, JxlSignature::Codestream | JxlSignature::Container) {
            return Err(fail("not a JPEG XL file"));
        }
        let budget = Box::new(Budget {
            most,
            left: AtomicI64::new(i64::try_from(most).unwrap_or(i64::MAX)),
            short: AtomicBool::new(false),
        });
        let manager = JxlMemoryManager {
            opaque: std::ptr::from_ref(&*budget).cast_mut().cast(),
            alloc: Some(budget_alloc),
            free: Some(budget_free),
        };
        let mut s = Session {
            dec: std::ptr::null_mut(),
            runner: std::ptr::null_mut(),
            budget,
            until: Instant::now() + TIME_MOST,
            _bytes: std::marker::PhantomData,
        };
        // SAFETY: libjxl copies the manager; its functions and the budget live as long as the session. The runner
        // keeps to libjxl's own malloc: it holds threads, no pixels
        unsafe {
            s.runner = JxlResizableParallelRunnerCreate(std::ptr::null());
            s.dec = JxlDecoderCreate(&manager);
        }
        if s.runner.is_null() || s.dec.is_null() {
            return Err(fail("libjxl could not make a decoder"));
        }
        let events = events.iter().fold(0, |all, e| all | *e as i32);
        // SAFETY: a live decoder and runner; `bytes` outlives the session (its lifetime), and is the whole file
        unsafe {
            let status = JxlDecoderSetParallelRunner(s.dec, JxlResizableParallelRunner, s.runner);
            ok(status, "set its thread runner")?;
            ok(
                JxlDecoderSubscribeEvents(s.dec, events),
                "subscribe to its events",
            )?;
            let status = JxlDecoderSetInput(s.dec, bytes.as_ptr(), bytes.len());
            ok(status, "take the input")?;
            JxlDecoderCloseInput(s.dec);
        }
        Ok(s)
    }

    /// Runs to the next event; an error, a cut file and the end of the time are failures.
    fn next(&mut self) -> Result<JxlDecoderStatus, Fail> {
        if Instant::now() > self.until {
            return Err(fail(format!("jxl: more than {} s", TIME_MOST.as_secs())));
        }
        // SAFETY: a live decoder with its input set
        match unsafe { JxlDecoderProcessInput(self.dec) } {
            JxlDecoderStatus::NeedMoreInput => Err(fail("jxl: the file ends early")),
            JxlDecoderStatus::Error if self.budget.short.load(Ordering::Relaxed) => {
                Err(fail(format!(
                    "jxl: libjxl needs more than the {} MB limit ([perf] decode_max_mb)",
                    self.budget.most >> 20
                )))
            }
            JxlDecoderStatus::Error => Err(fail("jxl: libjxl could not decode the file")),
            event => Ok(event),
        }
    }

    /// The header, at the `BasicInfo` event; the runner gets the threads libjxl suggests for the size.
    fn info(&mut self) -> Result<JxlBasicInfo, Fail> {
        let mut info = MaybeUninit::<JxlBasicInfo>::uninit();
        // SAFETY: a live decoder past its basic info; `info` is written whole on Success
        let status = unsafe { JxlDecoderGetBasicInfo(self.dec, info.as_mut_ptr()) };
        ok(status, "read the basic info")?;
        // SAFETY: written by the call above, which returned Success
        let info = unsafe { info.assume_init() };
        let (w, h) = (u64::from(info.xsize), u64::from(info.ysize));
        // SAFETY: a live runner; the suggestion is a plain function of the size
        unsafe {
            let threads = JxlResizableParallelRunnerSuggestThreads(w, h) as usize;
            JxlResizableParallelRunnerSetThreads(self.runner, threads);
        }
        Ok(info)
    }
}

/// Decodes `bytes` to RGBA8, upright (libjxl applies the header's orientation), the last frame of the
/// file, in its own colour space (the viewer brings it to sRGB from the ICC profile, T-052), into the
/// buffer `alloc(width, height, size)` gives; null refuses it ([`Fail::Refused`]). `alloc` is called
/// once, at the header, before libjxl makes any frame; an animation's later frames overwrite the same
/// buffer. libjxl itself takes at most `most` bytes.
pub fn decode_into(
    bytes: &[u8],
    most: u64,
    alloc: &mut dyn FnMut(u32, u32, usize) -> *mut u8,
) -> Result<(u32, u32), Fail> {
    use JxlDecoderStatus::{BasicInfo, FullImage, NeedImageOutBuffer, Success};
    let mut s = Session::open(bytes, &[BasicInfo, FullImage], most)?;
    let format = JxlPixelFormat {
        num_channels: 4,
        data_type: JxlDataType::Uint8,
        endianness: JxlEndianness::Native,
        align: 0,
    };
    let mut out: Option<(*mut u8, usize)> = None;
    let mut size = (0, 0);
    let mut drawn = false;
    loop {
        match s.next()? {
            BasicInfo => {
                let info = s.info()?;
                // libjxl reports the size before orientation; 5-8 (transpose, rotate 90) swap it
                size = if info.orientation as u32 >= 5 {
                    (info.ysize, info.xsize)
                } else {
                    (info.xsize, info.ysize)
                };
                let need = (u64::from(size.0) * u64::from(size.1)).saturating_mul(4);
                let need = usize::try_from(need).map_err(|e| fail(e.to_string()))?;
                let at = alloc(size.0, size.1, need);
                if at.is_null() {
                    return Err(Fail::Refused);
                }
                out = Some((at, need));
            }
            NeedImageOutBuffer => {
                let (at, have) = out.ok_or_else(|| fail("no basic info before the picture"))?;
                let mut need = 0usize;
                // SAFETY: a live decoder asking for its buffer; `format` and `need` are live locals
                let status = unsafe { JxlDecoderImageOutBufferSize(s.dec, &format, &mut need) };
                ok(status, "size the picture's buffer")?;
                if need != have {
                    return Err(fail(format!("jxl: {need} bytes for {}x{}", size.0, size.1)));
                }
                // SAFETY: `at` holds `have` writable bytes for the rest of this call (the caller's
                // `AllocFn` promise); libjxl writes only there, only while this function runs
                let status =
                    unsafe { JxlDecoderSetImageOutBuffer(s.dec, &format, at.cast(), have) };
                ok(status, "take the picture's buffer")?;
            }
            FullImage => drawn = true,
            Success if drawn => return Ok(size),
            Success => return Err(fail("jxl: no picture in the file")),
            _ => {}
        }
    }
}

/// The ICC profile of the pixel data [`decode_into`] returns (T-052): sRGB for most files, the
/// original profile for one encoded in another space; `None` without one.
pub fn profile(bytes: &[u8], most: u64) -> Option<Vec<u8>> {
    use JxlDecoderStatus::{ColorEncoding, Success};
    let mut s = Session::open(bytes, &[ColorEncoding], most).ok()?;
    loop {
        match s.next().ok()? {
            ColorEncoding => break,
            Success => return None,
            _ => {}
        }
    }
    let target = JxlColorProfileTarget::Data;
    let mut size = 0usize;
    // SAFETY: a live decoder past its colour encoding; `size` is a live local
    let status = unsafe { JxlDecoderGetICCProfileSize(s.dec, target, &mut size) };
    if status != JxlDecoderStatus::Success || size == 0 || size as u64 > most {
        return None;
    }
    let mut icc = vec![0u8; size];
    // SAFETY: as above; `icc` holds the `size` bytes libjxl asked for
    let status = unsafe { JxlDecoderGetColorAsICCProfile(s.dec, target, icc.as_mut_ptr(), size) };
    (status == JxlDecoderStatus::Success).then_some(icc)
}

/// The JPEG a `cjxl --lossless_jpeg=1` file holds (T-040), `None` for a file of pixels only. A picture whose
/// JPEG would need more than `most` bytes in libjxl is refused at the header ([`Fail::Refused`]).
pub fn restore(bytes: &[u8], most: u64) -> Result<Option<Vec<u8>>, Fail> {
    use JxlDecoderStatus::{
        BasicInfo, FullImage, JPEGNeedMoreOutput, JPEGReconstruction, NeedImageOutBuffer, Success,
    };
    let events = [BasicInfo, JPEGReconstruction, FullImage];
    let mut s = Session::open(bytes, &events, most)?;
    let mut jpeg: Vec<u8> = Vec::new();
    // the bytes of `jpeg` written so far
    let mut done = 0;
    loop {
        match s.next()? {
            BasicInfo => {
                let info = s.info()?;
                // three colours in two bytes a sample each
                let need = (u64::from(info.xsize) * u64::from(info.ysize)).saturating_mul(6);
                if need > most {
                    return Err(Fail::Refused);
                }
            }
            event @ (JPEGReconstruction | JPEGNeedMoreOutput) => {
                if event == JPEGNeedMoreOutput {
                    // SAFETY: a live decoder; it lets go of `jpeg` and says how much of the buffer is unused
                    done = jpeg.len() - unsafe { JxlDecoderReleaseJPEGBuffer(s.dec) };
                }
                let more = jpeg.len().max(bytes.len()).max(1 << 16);
                if (jpeg.len() + more) as u64 > most {
                    return Err(Fail::Refused);
                }
                jpeg.resize(jpeg.len() + more, 0);
                let rest = &mut jpeg[done..];
                // SAFETY: a live decoder; `rest` stays where it is until the buffer is released
                let status =
                    unsafe { JxlDecoderSetJPEGBuffer(s.dec, rest.as_mut_ptr(), rest.len()) };
                ok(status, "take the JPEG's buffer")?;
            }
            // pixels only: asked for before the picture is decoded
            NeedImageOutBuffer => return Ok(None),
            FullImage | Success if jpeg.is_empty() => return Ok(None),
            FullImage => {
                // SAFETY: as above
                let unused = unsafe { JxlDecoderReleaseJPEGBuffer(s.dec) };
                jpeg.truncate(jpeg.len() - unused);
                return Ok(Some(jpeg));
            }
            Success => return Err(fail("jxl: the JPEG in the file is not whole")),
            _ => {}
        }
    }
}

// ---- the C side ----

/// `len` bytes at `data` as a slice; an empty one when `len` is 0 (its pointer may dangle).
///
/// # Safety
/// `data` points at `len` readable bytes that stay alive for the call.
unsafe fn input<'a>(data: *const u8, len: usize) -> &'a [u8] {
    if len == 0 || data.is_null() {
        &[]
    } else {
        // SAFETY: the caller's promise above
        unsafe { std::slice::from_raw_parts(data, len) }
    }
}

/// Hands `bytes` to the host through `buf` (given back by [`free`]).
///
/// # Safety
/// `buf` is null or points at a writable [`abi::Buf`].
unsafe fn give(buf: *mut abi::Buf, bytes: Vec<u8>) {
    if buf.is_null() {
        return;
    }
    let mut v = ManuallyDrop::new(bytes);
    // SAFETY: the caller's promise above; the Vec's parts now belong to the host until `free`
    unsafe {
        buf.write(abi::Buf {
            ptr: v.as_mut_ptr(),
            len: v.len(),
            cap: v.capacity(),
        });
    }
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> Vec<u8> {
    let what = p
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "no message".to_string());
    format!("a panic in libblik_jxl.so: {what}").into_bytes()
}

/// [`abi::DecodeFn`].
///
/// # Safety
/// The host's promises in [`abi::DecodeFn`]: `len` live bytes at `data`, `size` and `msg` null or
/// writable, `alloc` a function that takes `ctx`.
unsafe extern "C" fn c_decode(
    data: *const u8,
    len: usize,
    most: u64,
    ctx: *mut c_void,
    alloc: abi::AllocFn,
    size: *mut abi::Size,
    msg: *mut abi::Buf,
) -> i32 {
    // SAFETY: the host passes its own live bytes (abi::DecodeFn)
    let bytes = unsafe { input(data, len) };
    let mut host_alloc = |w: u32, h: u32, n: usize| {
        // SAFETY: the host's own callback with its own context, as abi::AllocFn says
        unsafe { alloc(ctx, w, h, n) }
    };
    match catch_unwind(AssertUnwindSafe(|| {
        decode_into(bytes, most, &mut host_alloc)
    })) {
        Ok(Ok((width, height))) => {
            if !size.is_null() {
                // SAFETY: non-null, the host's live `Size`
                unsafe { size.write(abi::Size { width, height }) };
            }
            abi::OK
        }
        Ok(Err(Fail::Refused)) => abi::REFUSED,
        Ok(Err(Fail::Msg(m))) => {
            // SAFETY: the host's live `Buf` (abi::DecodeFn)
            unsafe { give(msg, m.into_bytes()) };
            abi::ERROR
        }
        Err(p) => {
            // SAFETY: as above
            unsafe { give(msg, panic_text(&*p)) };
            abi::PANIC
        }
    }
}

/// [`abi::ProfileFn`].
///
/// # Safety
/// `len` live bytes at `data`; `out` null or a writable [`abi::Buf`].
unsafe extern "C" fn c_profile(data: *const u8, len: usize, most: u64, out: *mut abi::Buf) -> i32 {
    // SAFETY: the host passes its own live bytes (abi::ProfileFn)
    let bytes = unsafe { input(data, len) };
    match catch_unwind(|| profile(bytes, most)) {
        Ok(Some(icc)) => {
            // SAFETY: the host's live `Buf`
            unsafe { give(out, icc) };
            abi::OK
        }
        // a panic gives no profile, as a file without one (the picture still decodes)
        Ok(None) | Err(_) => abi::NONE,
    }
}

/// [`abi::RestoreFn`].
///
/// # Safety
/// `len` live bytes at `data`; `out` and `msg` null or writable [`abi::Buf`]s.
unsafe extern "C" fn c_restore(
    data: *const u8,
    len: usize,
    most: u64,
    out: *mut abi::Buf,
    msg: *mut abi::Buf,
) -> i32 {
    // SAFETY: the host passes its own live bytes (abi::RestoreFn)
    let bytes = unsafe { input(data, len) };
    match catch_unwind(|| restore(bytes, most)) {
        Ok(Ok(Some(jpeg))) => {
            // SAFETY: the host's live `Buf`
            unsafe { give(out, jpeg) };
            abi::OK
        }
        Ok(Ok(None)) => abi::NONE,
        Ok(Err(Fail::Refused)) => abi::REFUSED,
        Ok(Err(Fail::Msg(m))) => {
            // SAFETY: as above
            unsafe { give(msg, m.into_bytes()) };
            abi::ERROR
        }
        Err(p) => {
            // SAFETY: as above
            unsafe { give(msg, panic_text(&*p)) };
            abi::PANIC
        }
    }
}

/// [`abi::FreeFn`].
///
/// # Safety
/// `buf` null, or a [`abi::Buf`] this module filled (or EMPTY), given back once.
unsafe extern "C" fn c_free(buf: *mut abi::Buf) {
    if buf.is_null() {
        return;
    }
    // SAFETY: non-null, the host's `Buf`
    let b = unsafe { buf.read() };
    if !b.ptr.is_null() {
        // SAFETY: the parts `give` took from a Vec<u8> of this module's allocator, given back once
        drop(unsafe { Vec::from_raw_parts(b.ptr, b.len, b.cap) });
    }
    // SAFETY: as above
    unsafe { buf.write(abi::Buf::EMPTY) };
}

static VTABLE: abi::Vtable = abi::Vtable {
    abi: abi::ABI,
    decode: c_decode,
    profile: c_profile,
    restore: c_restore,
    free: c_free,
};

/// The module's one export ([`abi::ENTRY`]): its functions for blik's ABI `abi`, null for another.
/// Quiets this module's own panic hook first (its std is its own copy, so blik's hook is untouched):
/// a caught panic's text goes back to blik in `msg`, never to stderr (spike S35).
#[no_mangle]
pub extern "C" fn blik_jxl_vtable(abi: u32) -> *const abi::Vtable {
    static QUIET: std::sync::Once = std::sync::Once::new();
    if abi != abi::ABI {
        return std::ptr::null();
    }
    QUIET.call_once(|| std::panic::set_hook(Box::new(|_| {})));
    &VTABLE
}
