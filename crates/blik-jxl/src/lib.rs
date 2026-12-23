//! `libblik_jxl.so` (T-347, D-338, DESIGN 37): blik's JPEG XL decoding and `recompress --restore`
//! through the system libjxl, in a module blik opens at its first JPEG XL. blik itself links no
//! libjxl, so a libjxl upgrade that moves its soname pauses JPEG XL instead of stopping blik before
//! its first line (POSTMORTEM 2026-11-20).
//!
//! One exported symbol, [`blik_jxl_vtable`]; every entry point catches a panic before the C boundary
//! (spike S35). The picture is decoded event by event through jpegxl-sys, as T-149 (D-206) did through
//! jpegxl-rs: blik's ceiling is checked when the size is known, before any pixel buffer exists (blik's
//! own `AllocFn` decides), and libjxl writes into the buffer blik keeps, so a picture costs its RGBA once.

use blik_jxl_abi as abi;
use jpegxl_sys::common::types::{JxlDataType, JxlEndianness, JxlPixelFormat};
use jpegxl_sys::decode::{
    JxlDecoder, JxlDecoderCloseInput, JxlDecoderCreate, JxlDecoderDestroy, JxlDecoderGetBasicInfo,
    JxlDecoderImageOutBufferSize, JxlDecoderProcessInput, JxlDecoderSetImageOutBuffer,
    JxlDecoderSetInput, JxlDecoderSetParallelRunner, JxlDecoderStatus, JxlDecoderSubscribeEvents,
    JxlSignature, JxlSignatureCheck,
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

/// The decoder, destroyed when the decode ends however it ends.
struct Decoder(*mut JxlDecoder);

impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: a decoder JxlDecoderCreate gave, destroyed once, here
        unsafe { JxlDecoderDestroy(self.0) }
    }
}

/// libjxl's resizable thread runner (swayimg's way, spike S20: a thread count per picture).
struct Runner(*mut c_void);

impl Drop for Runner {
    fn drop(&mut self) {
        // SAFETY: a runner JxlResizableParallelRunnerCreate gave; the decoder that used it is already
        // gone (`Decoder` is declared after it in `decode_into`, so it drops first)
        unsafe { JxlResizableParallelRunnerDestroy(self.0) }
    }
}

fn ok(status: JxlDecoderStatus, what: &str) -> Result<(), Fail> {
    if status == JxlDecoderStatus::Success {
        Ok(())
    } else {
        Err(fail(format!("libjxl could not {what}")))
    }
}

/// Decodes `bytes` to RGBA8, upright (libjxl applies the header's orientation), the last frame of the
/// file, in its own colour space (the viewer brings it to sRGB from the ICC profile, T-052), into the
/// buffer `alloc(width, height, size)` gives; null refuses it ([`Fail::Refused`]). `alloc` is called
/// once, before libjxl writes a pixel; an animation's later frames overwrite the same buffer.
pub fn decode_into(
    bytes: &[u8],
    alloc: &mut dyn FnMut(u32, u32, usize) -> *mut u8,
) -> Result<(u32, u32), Fail> {
    // SAFETY: a live slice of `bytes.len()` bytes
    let sig = unsafe { JxlSignatureCheck(bytes.as_ptr(), bytes.len()) };
    if !matches!(sig, JxlSignature::Codestream | JxlSignature::Container) {
        return Err(fail("not a JPEG XL file"));
    }
    // SAFETY: a null memory manager means libjxl's own malloc
    let runner = Runner(unsafe { JxlResizableParallelRunnerCreate(std::ptr::null()) });
    if runner.0.is_null() {
        return Err(fail("libjxl's thread runner failed"));
    }
    // SAFETY: as above
    let dec = Decoder(unsafe { JxlDecoderCreate(std::ptr::null()) });
    if dec.0.is_null() {
        return Err(fail("libjxl could not make a decoder"));
    }
    // SAFETY: a live decoder and runner; the runner outlives the decoder (drop order above)
    let status =
        unsafe { JxlDecoderSetParallelRunner(dec.0, JxlResizableParallelRunner, runner.0) };
    ok(status, "set its thread runner")?;
    let events = JxlDecoderStatus::BasicInfo as i32 | JxlDecoderStatus::FullImage as i32;
    // SAFETY: a live decoder
    let status = unsafe { JxlDecoderSubscribeEvents(dec.0, events) };
    ok(status, "subscribe to its events")?;
    // SAFETY: `bytes` outlives the decoder, which reads it only inside this function
    let status = unsafe { JxlDecoderSetInput(dec.0, bytes.as_ptr(), bytes.len()) };
    ok(status, "take the input")?;
    // SAFETY: a live decoder; the whole file is its input
    unsafe { JxlDecoderCloseInput(dec.0) };
    let format = JxlPixelFormat {
        num_channels: 4,
        data_type: JxlDataType::Uint8,
        endianness: JxlEndianness::Native,
        align: 0,
    };
    let mut size: Option<(u32, u32)> = None;
    let mut out: Option<(*mut u8, usize)> = None;
    let mut drawn = false;
    loop {
        // SAFETY: a live decoder with its input set
        match unsafe { JxlDecoderProcessInput(dec.0) } {
            JxlDecoderStatus::BasicInfo => {
                let mut info = MaybeUninit::<JxlBasicInfo>::uninit();
                // SAFETY: a live decoder past its basic info; `info` is written whole on Success
                let status = unsafe { JxlDecoderGetBasicInfo(dec.0, info.as_mut_ptr()) };
                ok(status, "read the basic info")?;
                // SAFETY: written by the call above, which returned Success
                let info = unsafe { info.assume_init() };
                // libjxl reports the size before orientation; 5-8 (transpose, rotate 90) swap it
                size = Some(if info.orientation as u32 >= 5 {
                    (info.ysize, info.xsize)
                } else {
                    (info.xsize, info.ysize)
                });
                // SAFETY: a live runner; the suggestion is a plain function of the size
                unsafe {
                    JxlResizableParallelRunnerSetThreads(
                        runner.0,
                        JxlResizableParallelRunnerSuggestThreads(
                            u64::from(info.xsize),
                            u64::from(info.ysize),
                        ) as usize,
                    );
                }
            }
            JxlDecoderStatus::NeedImageOutBuffer => {
                let (w, h) = size.ok_or_else(|| fail("no basic info before the picture"))?;
                let mut need = 0usize;
                // SAFETY: a live decoder asking for its buffer; `format` and `need` are live locals
                let status = unsafe { JxlDecoderImageOutBufferSize(dec.0, &format, &mut need) };
                ok(status, "size the picture's buffer")?;
                if need as u64 != (u64::from(w) * u64::from(h)).saturating_mul(4) {
                    return Err(fail(format!("jxl: {need} bytes for {w}x{h}")));
                }
                let ptr = match out {
                    Some((p, n)) if n == need => p,
                    Some(_) => return Err(fail("jxl: a frame of another size")),
                    None => {
                        let p = alloc(w, h, need);
                        if p.is_null() {
                            return Err(Fail::Refused);
                        }
                        out = Some((p, need));
                        p
                    }
                };
                // SAFETY: `ptr` holds `need` writable bytes for the rest of this call (the caller's
                // `AllocFn` promise); libjxl writes only there, only while this function runs
                let status =
                    unsafe { JxlDecoderSetImageOutBuffer(dec.0, &format, ptr.cast(), need) };
                ok(status, "take the picture's buffer")?;
            }
            JxlDecoderStatus::FullImage => drawn = true,
            JxlDecoderStatus::Success => break,
            JxlDecoderStatus::NeedMoreInput => return Err(fail("jxl: the file ends early")),
            JxlDecoderStatus::Error => return Err(fail("jxl: libjxl could not decode the file")),
            _ => {}
        }
    }
    match size {
        Some(s) if drawn => Ok(s),
        _ => Err(fail("jxl: no picture in the file")),
    }
}

/// The ICC profile of the pixel data [`decode_into`] returns (T-052): sRGB for most files, the
/// original profile for one encoded in another space; `None` without one.
pub fn profile(bytes: &[u8]) -> Option<Vec<u8>> {
    use jpegxl_rs::decode::{ColorProfileTarget, Event, Events};
    let mut decoder = jpegxl_rs::decoder_builder().build().ok()?;
    let mut session = decoder.session(Events::COLOR_ENCODING).ok()?;
    let mut input = bytes;
    loop {
        match session.process(&mut input).ok()? {
            Event::ColorEncoding => {
                return session
                    .icc_profile(ColorProfileTarget::Data)
                    .ok()
                    .filter(|icc| !icc.is_empty());
            }
            Event::NeedMoreInput | Event::Success => return None,
            _ => {}
        }
    }
}

/// The JPEG a `cjxl --lossless_jpeg=1` file holds (T-040), `None` for a file of pixels only.
pub fn restore(bytes: &[u8]) -> Result<Option<Vec<u8>>, String> {
    use jpegxl_rs::decode::Data;
    let decoder = jpegxl_rs::decoder_builder()
        .build()
        .map_err(|e| format!("jxl: {e}"))?;
    match decoder
        .reconstruct(bytes)
        .map_err(|e| format!("jxl: {e}"))?
    {
        (_, Data::Jpeg(jpeg)) => Ok(Some(jpeg)),
        (_, Data::Pixels(_)) => Ok(None),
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
    match catch_unwind(AssertUnwindSafe(|| decode_into(bytes, &mut host_alloc))) {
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
unsafe extern "C" fn c_profile(data: *const u8, len: usize, out: *mut abi::Buf) -> i32 {
    // SAFETY: the host passes its own live bytes (abi::ProfileFn)
    let bytes = unsafe { input(data, len) };
    match catch_unwind(|| profile(bytes)) {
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
    out: *mut abi::Buf,
    msg: *mut abi::Buf,
) -> i32 {
    // SAFETY: the host passes its own live bytes (abi::RestoreFn)
    let bytes = unsafe { input(data, len) };
    match catch_unwind(|| restore(bytes)) {
        Ok(Ok(Some(jpeg))) => {
            // SAFETY: the host's live `Buf`
            unsafe { give(out, jpeg) };
            abi::OK
        }
        Ok(Ok(None)) => abi::NONE,
        Ok(Err(m)) => {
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
