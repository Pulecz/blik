//! libjpeg-turbo under limits (T-566, D-464). A JPEG whose colours come one after another, or in finer and finer
//! passes, makes libjpeg-turbo keep the whole picture at full size, also for a thumbnail an eighth of it: a 200 KB file
//! took 8.4 GB. The turbojpeg crate gives no way to the library's own limit for that memory, so blik calls it itself.

use crate::decode::{check_need, rgba_bytes, DecodeError};
use turbojpeg_sys as sys;

/// The most passes over a picture; a real progressive JPEG has about ten, and each costs the time of a whole one.
pub(crate) const SCANS: i32 = 100;

/// What libjpeg-turbo may take beside a kept picture: its row buffers.
const ROOM_MB: u64 = 32;

/// The pixels asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pixels {
    Rgb,
    Rgba,
}

impl Pixels {
    fn bytes(self) -> usize {
        match self {
            Pixels::Rgb => 3,
            Pixels::Rgba => 4,
        }
    }

    fn format(self) -> i32 {
        match self {
            Pixels::Rgb => sys::TJPF_TJPF_RGB,
            Pixels::Rgba => sys::TJPF_TJPF_RGBA,
        }
    }
}

/// A TurboJPEG decompressor, destroyed on drop.
struct Handle(sys::tjhandle);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: created by tj3Init, destroyed exactly once here
        unsafe { sys::tj3Destroy(self.0) }
    }
}

impl Handle {
    fn get(&self, what: sys::TJPARAM) -> i32 {
        // SAFETY: a live handle; tj3Get only reads one of its parameters
        unsafe { sys::tj3Get(self.0, what as i32) }
    }

    fn set(&self, what: sys::TJPARAM, value: i32) -> Result<(), String> {
        // SAFETY: a live handle; tj3Set checks the value
        match unsafe { sys::tj3Set(self.0, what as i32, value) } {
            0 => Ok(()),
            _ => Err(self.error()),
        }
    }

    fn error(&self) -> String {
        // SAFETY: a live handle; the text is NUL-terminated and lives until the next call
        let text = unsafe { std::ffi::CStr::from_ptr(sys::tj3GetErrorStr(self.0)) };
        text.to_string_lossy().into_owned()
    }
}

/// A JPEG whose header libjpeg-turbo has read.
pub(crate) struct Jpeg<'a> {
    tj: Handle,
    bytes: &'a [u8],
    pub(crate) width: usize,
    pub(crate) height: usize,
    /// A picture in passes or without loss: no strip of it decodes alone.
    pub(crate) whole_only: bool,
    /// Without loss: decoded at full size only.
    lossless: bool,
    /// What libjpeg-turbo keeps of the whole picture, 0 when it reads row by row.
    kept: u64,
}

impl<'a> Jpeg<'a> {
    pub(crate) fn open(bytes: &'a [u8]) -> Result<Jpeg<'a>, String> {
        // SAFETY: tj3Init takes a plain integer and gives a handle or null
        let tj = Handle(unsafe { sys::tj3Init(sys::TJINIT_TJINIT_DECOMPRESS as i32) });
        if tj.0.is_null() {
            return Err("libjpeg-turbo gave no decoder".into());
        }
        tj.set(sys::TJPARAM_TJPARAM_SCANLIMIT, SCANS)?;
        let len = sys::size_t::try_from(bytes.len()).map_err(|e| e.to_string())?;
        // SAFETY: a live handle and a live slice of `len` bytes
        if unsafe { sys::tj3DecompressHeader(tj.0, bytes.as_ptr(), len) } != 0 {
            return Err(tj.error());
        }
        let side = |what| usize::try_from(tj.get(what)).map_err(|e| e.to_string());
        let width = side(sys::TJPARAM_TJPARAM_JPEGWIDTH)?;
        let height = side(sys::TJPARAM_TJPARAM_JPEGHEIGHT)?;
        if width == 0 || height == 0 {
            return Err("a JPEG without a size".into());
        }
        let passes = tj.get(sys::TJPARAM_TJPARAM_PROGRESSIVE) == 1;
        let lossless = tj.get(sys::TJPARAM_TJPARAM_LOSSLESS) == 1;
        let split = crate::jpeg_thumb::scans_apart(bytes);
        let whole_only = passes || lossless || split;
        let kept = if whole_only {
            // two bytes a sample; a second full plane for black, whole planes where the layout has no name
            let colours = tj.get(sys::TJPARAM_TJPARAM_COLORSPACE);
            let black = [sys::TJCS_TJCS_CMYK, sys::TJCS_TJCS_YCCK]
                .iter()
                .any(|c| i64::from(*c) == i64::from(colours));
            let halves = match tj.get(sys::TJPARAM_TJPARAM_SUBSAMP) {
                sys::TJSAMP_TJSAMP_GRAY => 2,
                sys::TJSAMP_TJSAMP_422 | sys::TJSAMP_TJSAMP_440 => 4,
                sys::TJSAMP_TJSAMP_420 | sys::TJSAMP_TJSAMP_411 | sys::TJSAMP_TJSAMP_441 => 3,
                sys::TJSAMP_TJSAMP_444 => 6,
                _ => 8,
            };
            width as u64 * height as u64 * (halves + if black { 2 } else { 0 })
        } else {
            0
        };
        Ok(Jpeg {
            tj,
            bytes,
            width,
            height,
            whole_only,
            lossless,
            kept,
        })
    }

    /// A test's way to a file that libjpeg-turbo reads otherwise than blik does.
    #[cfg(test)]
    pub(crate) fn forget_kept(&mut self) {
        self.kept = 0;
    }

    /// The size at `num` / `denom`, as libjpeg-turbo rounds it.
    pub(crate) fn scaled(&self, (num, denom): (usize, usize)) -> (usize, usize) {
        let to = |side: usize| (side * num).div_ceil(denom);
        (to(self.width), to(self.height))
    }

    /// Refuses the decode to `out` bytes of pixels when that and what libjpeg-turbo keeps pass the ceiling; else
    /// counts it in and tells libjpeg-turbo to hold to it.
    fn claim(&self, out: u64, max_mb: usize) -> Result<(), DecodeError> {
        let side = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        check_need(
            (side(self.width), side(self.height)),
            out.saturating_add(self.kept),
            max_mb,
        )?;
        // the parameter counts in a C long: on Windows at most 2047 MB
        let most = if cfg!(windows) { 2047 } else { i32::MAX as u64 };
        let mb = (self.kept.div_ceil(1 << 20) + ROOM_MB).min(most);
        self.tj
            .set(sys::TJPARAM_TJPARAM_MAXMEMORY, mb as i32)
            .map_err(DecodeError::Format)
    }

    /// The picture at `scale`, with its size, under the ceiling `max_mb`.
    pub(crate) fn decode(
        &self,
        scale: (usize, usize),
        pixels: Pixels,
        max_mb: usize,
    ) -> Result<(Vec<u8>, u32, u32), DecodeError> {
        let fail = |e: std::num::TryFromIntError| DecodeError::Format(e.to_string());
        // libjpeg-turbo takes any scale for one and then writes the full size all the same (T-577, D-473)
        if self.lossless && scale.0 != scale.1 {
            return Err(DecodeError::Format(
                "a lossless JPEG decodes at full size only".into(),
            ));
        }
        let (w, h) = self.scaled(scale);
        let (width, height) = (
            u32::try_from(w).map_err(fail)?,
            u32::try_from(h).map_err(fail)?,
        );
        self.claim(rgba_bytes(width, height), max_mb)?;
        let factor = sys::tjscalingfactor {
            num: i32::try_from(scale.0).map_err(fail)?,
            denom: i32::try_from(scale.1).map_err(fail)?,
        };
        // SAFETY: a live handle; the library checks the factor against its own list
        if unsafe { sys::tj3SetScalingFactor(self.tj.0, factor) } != 0 {
            return Err(DecodeError::Format(self.tj.error()));
        }
        let mut out = vec![0u8; w * h * pixels.bytes()];
        self.write(&mut out, w * pixels.bytes(), pixels)
            .map_err(DecodeError::Format)?;
        Ok((out, width, height))
    }

    /// Rows `y..y + rows`, every column, as RGBA into `out` (`width * rows * 4` bytes).
    pub(crate) fn rows(&self, y: usize, rows: usize, out: &mut [u8]) -> Option<()> {
        if self.whole_only || out.len() != self.width * rows * 4 || y + rows > self.height {
            return None;
        }
        let region = sys::tjregion {
            x: 0,
            y: i32::try_from(y).ok()?,
            w: i32::try_from(self.width).ok()?,
            h: i32::try_from(rows).ok()?,
        };
        self.tj
            .set(sys::TJPARAM_TJPARAM_MAXMEMORY, ROOM_MB as i32)
            .ok()?;
        let len = sys::size_t::try_from(self.bytes.len()).ok()?;
        // SAFETY: a live handle and slice; a cropping region needs the header read again before it
        let set = unsafe {
            sys::tj3DecompressHeader(self.tj.0, self.bytes.as_ptr(), len) == 0
                && sys::tj3SetCroppingRegion(self.tj.0, region) == 0
        };
        (set && self.write(out, self.width * 4, Pixels::Rgba).is_ok()).then_some(())
    }

    /// The decode itself; `out` holds what the scale or the region set before comes to, `pitch` bytes a row.
    fn write(&self, out: &mut [u8], pitch: usize, pixels: Pixels) -> Result<(), String> {
        let pitch = i32::try_from(pitch).map_err(|e| e.to_string())?;
        let len = sys::size_t::try_from(self.bytes.len()).map_err(|e| e.to_string())?;
        // SAFETY: a live handle and slice. libjpeg-turbo reads the header of these same bytes again and writes the
        // scaled picture, or the region's rows, at `pitch` bytes each: both callers sized `out` from that header, and
        // neither comes here with a scale or a region for a lossless JPEG, which knows none
        let rc = unsafe {
            sys::tj3Decompress8(
                self.tj.0,
                self.bytes.as_ptr(),
                len,
                out.as_mut_ptr(),
                pitch,
                pixels.format(),
            )
        };
        // a warning (cut off, a broken block) is an error here too, as in the turbojpeg crate (S12)
        if rc != 0 {
            return Err(self.tj.error());
        }
        Ok(())
    }
}
