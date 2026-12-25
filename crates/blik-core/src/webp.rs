//! Lossy WebP output (D-072): the system libwebp through a four-function FFI, plus the RIFF container
//! work that puts EXIF and the ICC profile next to libwebp's image data.
//!
//! libwebp's one-call encoders (`WebPEncodeRGB` / `WebPEncodeRGBA`) return a bare WebP - `VP8 `, or
//! `VP8X` + `ALPH` + `VP8 ` with transparency - and no metadata. [`with_metadata`] rebuilds the file
//! in the extended layout the container spec orders: `VP8X`, `ICCP`, the image chunks, `EXIF`.
//! Lossless WebP stays on the pure-Rust `image-webp` (exact pixels; libwebp's simple lossless call
//! rewrites the colour under transparent pixels).

/// Whether this build can write lossy WebP (the `libwebp` feature).
pub const LOSSY: bool = cfg!(feature = "libwebp");

/// The largest side a WebP can have.
pub const MAX_SIDE: u32 = 16383;

#[cfg(feature = "libwebp")]
mod ffi {
    use std::os::raw::{c_float, c_int, c_void};

    // From <webp/encode.h> and <webp/types.h> (libwebp >= 1.0; linked by build.rs via pkg-config).
    extern "C" {
        pub fn WebPEncodeRGB(
            rgb: *const u8,
            width: c_int,
            height: c_int,
            stride: c_int,
            quality_factor: c_float,
            output: *mut *mut u8,
        ) -> usize;
        pub fn WebPEncodeRGBA(
            rgba: *const u8,
            width: c_int,
            height: c_int,
            stride: c_int,
            quality_factor: c_float,
            output: *mut *mut u8,
        ) -> usize;
        pub fn WebPFree(ptr: *mut c_void);
    }
}

/// Encode straight RGBA pixels as lossy WebP at `quality` (1-100). Opaque images go in as RGB (no
/// alpha plane). The result has no metadata yet - see [`with_metadata`].
#[cfg(feature = "libwebp")]
pub fn encode_lossy(rgba: &[u8], width: u32, height: u32, quality: u8) -> Result<Vec<u8>, String> {
    check_size(width, height)?;
    if rgba.len() != width as usize * height as usize * 4 {
        return Err("pixel buffer does not match the image size".into());
    }
    let opaque = rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let rgb: Vec<u8>;
    let (pixels, stride) = if opaque {
        rgb = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        (rgb.as_slice(), width * 3)
    } else {
        (rgba, width * 4)
    };
    let mut out: *mut u8 = std::ptr::null_mut();
    let q = quality.clamp(1, 100) as f32;
    // SAFETY: `pixels` holds height rows of `stride` bytes (checked above: RGBA length, or the RGB
    // copy made from it); width / height fit in c_int (check_size caps them at 16383). libwebp writes
    // a malloc'ed buffer pointer into `out` and returns its length, or 0 with `out` untouched on
    // failure.
    let len = unsafe {
        if opaque {
            ffi::WebPEncodeRGB(
                pixels.as_ptr(),
                width as i32,
                height as i32,
                stride as i32,
                q,
                &mut out,
            )
        } else {
            ffi::WebPEncodeRGBA(
                pixels.as_ptr(),
                width as i32,
                height as i32,
                stride as i32,
                q,
                &mut out,
            )
        }
    };
    if len == 0 || out.is_null() {
        return Err("libwebp could not encode the image".into());
    }
    // SAFETY: libwebp returned `len` valid bytes at `out`; they are copied before the buffer is
    // released with libwebp's own free, exactly once.
    let bytes = unsafe {
        let v = std::slice::from_raw_parts(out, len).to_vec();
        ffi::WebPFree(out.cast());
        v
    };
    Ok(bytes)
}

/// A still WebP through libwebp (T-083): faster than the image crate's pure-Rust decoder (a 12 MP
/// lossless file took it 138 ms; qView, on libwebp, showed it in 167 against blik's 216, journal
/// 0149). `use_threads` is on, as swayimg sets it (RESEARCH_swayimg round 2). `None` without the
/// `libwebp` feature, for an animation (the image crate decodes those frame by frame) and for
/// anything libwebp refuses: the caller falls back to the image crate.
pub fn decode_still(bytes: &[u8]) -> Option<crate::DecodedImage> {
    decode_still_within(bytes, crate::decode::max_mb())
}

/// `decode_still` under the ceiling `max_mb` (T-299): `None` as well when the picture's RGBA would
/// pass it, as libwebp itself reads the size, before the buffer is made.
pub(crate) fn decode_still_within(bytes: &[u8], max_mb: usize) -> Option<crate::DecodedImage> {
    #[cfg(feature = "libwebp")]
    {
        dec::decode_still(bytes, max_mb)
    }
    #[cfg(not(feature = "libwebp"))]
    {
        let _ = (bytes, max_mb);
        None
    }
}

/// libwebp's own reading of a WebP's size (T-299): blik's ceiling check asks it when the image
/// crate's parser refuses a file libwebp would still decode (the fuzzer's 34-byte VP8L claims
/// 16142 x 16384). `None` without the `libwebp` feature or when libwebp refuses the bytes.
pub fn still_size(bytes: &[u8]) -> Option<(u32, u32)> {
    #[cfg(feature = "libwebp")]
    {
        dec::still_size(bytes)
    }
    #[cfg(not(feature = "libwebp"))]
    {
        let _ = bytes;
        None
    }
}

/// libwebp's advanced decoding API, from <webp/decode.h> (libwebp 1.6, decoder ABI 0x0210).
/// The structs mirror the C layout whole, so fields blik never reads stay (dead_code allowed).
#[cfg(feature = "libwebp")]
#[allow(dead_code)]
mod dec {
    use crate::DecodedImage;
    use std::os::raw::c_int;

    const DECODER_ABI: c_int = 0x0210;
    const MODE_RGBA: c_int = 1;
    /// `WebPBitstreamFeatures.format` of a lossless picture.
    const LOSSLESS: c_int = 2;
    const VP8_STATUS_OK: c_int = 0;

    #[repr(C)]
    struct WebPBitstreamFeatures {
        width: c_int,
        height: c_int,
        has_alpha: c_int,
        has_animation: c_int,
        format: c_int,
        pad: [u32; 5],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct WebPRGBABuffer {
        rgba: *mut u8,
        stride: c_int,
        size: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct WebPYUVABuffer {
        y: *mut u8,
        u: *mut u8,
        v: *mut u8,
        a: *mut u8,
        y_stride: c_int,
        u_stride: c_int,
        v_stride: c_int,
        a_stride: c_int,
        y_size: usize,
        u_size: usize,
        v_size: usize,
        a_size: usize,
    }

    #[repr(C)]
    union Planes {
        rgba: WebPRGBABuffer,
        yuva: WebPYUVABuffer,
    }

    #[repr(C)]
    struct WebPDecBuffer {
        colorspace: c_int,
        width: c_int,
        height: c_int,
        is_external_memory: c_int,
        u: Planes,
        pad: [u32; 4],
        private_memory: *mut u8,
    }

    #[repr(C)]
    struct WebPDecoderOptions {
        bypass_filtering: c_int,
        no_fancy_upsampling: c_int,
        use_cropping: c_int,
        crop_left: c_int,
        crop_top: c_int,
        crop_width: c_int,
        crop_height: c_int,
        use_scaling: c_int,
        scaled_width: c_int,
        scaled_height: c_int,
        use_threads: c_int,
        dithering_strength: c_int,
        flip: c_int,
        alpha_dithering_strength: c_int,
        pad: [u32; 5],
    }

    #[repr(C)]
    struct WebPDecoderConfig {
        input: WebPBitstreamFeatures,
        output: WebPDecBuffer,
        options: WebPDecoderOptions,
    }

    extern "C" {
        fn WebPInitDecoderConfigInternal(config: *mut WebPDecoderConfig, abi: c_int) -> c_int;
        fn WebPGetFeaturesInternal(
            data: *const u8,
            size: usize,
            features: *mut WebPBitstreamFeatures,
            abi: c_int,
        ) -> c_int;
        fn WebPDecode(data: *const u8, size: usize, config: *mut WebPDecoderConfig) -> c_int;
        fn WebPFreeDecBuffer(buffer: *mut WebPDecBuffer);
    }

    pub fn still_size(bytes: &[u8]) -> Option<(u32, u32)> {
        let mut config = std::mem::MaybeUninit::<WebPDecoderConfig>::zeroed();
        // SAFETY: as in decode_still below: the struct mirrors decoder ABI 0x0210, which libwebp
        // checks in both Internal calls; GetFeatures only reads `bytes` (which outlives the call)
        // and writes `config.input`.
        unsafe {
            if WebPInitDecoderConfigInternal(config.as_mut_ptr(), DECODER_ABI) == 0 {
                return None;
            }
            let mut config = config.assume_init();
            if WebPGetFeaturesInternal(bytes.as_ptr(), bytes.len(), &mut config.input, DECODER_ABI)
                != VP8_STATUS_OK
                || config.input.width <= 0
                || config.input.height <= 0
            {
                return None;
            }
            Some((config.input.width as u32, config.input.height as u32))
        }
    }

    pub fn decode_still(bytes: &[u8], max_mb: usize) -> Option<DecodedImage> {
        let mut config = std::mem::MaybeUninit::<WebPDecoderConfig>::zeroed();
        // SAFETY: the structs above mirror <webp/decode.h> of decoder ABI 0x0210 field for field;
        // libwebp checks that ABI in both Internal calls and refuses a mismatch (returns 0 / an
        // error status). The output points at our own buffer of exactly height rows of width * 4
        // bytes (is_external_memory = 1), which libwebp never frees; WebPFreeDecBuffer then frees
        // nothing of ours. `bytes` outlives every call.
        unsafe {
            if WebPInitDecoderConfigInternal(config.as_mut_ptr(), DECODER_ABI) == 0 {
                return None;
            }
            let mut config = config.assume_init();
            if WebPGetFeaturesInternal(bytes.as_ptr(), bytes.len(), &mut config.input, DECODER_ABI)
                != VP8_STATUS_OK
                || config.input.has_animation != 0
                || config.input.width <= 0
                || config.input.height <= 0
            {
                return None;
            }
            let (width, height) = (config.input.width as u32, config.input.height as u32);
            // T-299: the size libwebp itself read, held to blik's ceiling at the allocation
            let rgba = crate::decode::rgba_bytes(width, height);
            // T-587: a lossless picture stands in libwebp's own memory whole, beside ours
            // and of any other one its transparency
            let own = match (config.input.format, config.input.has_alpha) {
                (LOSSLESS, _) => rgba,
                (_, 0) => 0,
                _ => rgba / 4,
            };
            let all = rgba.saturating_add(own);
            crate::decode::check_and_hold((width, height), rgba, all, max_mb).ok()?;
            let stride = width as usize * 4;
            let mut rgba = vec![0u8; stride * height as usize];
            config.output.colorspace = MODE_RGBA;
            config.output.is_external_memory = 1;
            config.output.u.rgba = WebPRGBABuffer {
                rgba: rgba.as_mut_ptr(),
                stride: stride as c_int,
                size: rgba.len(),
            };
            config.options.use_threads = 1;
            let status = WebPDecode(bytes.as_ptr(), bytes.len(), &mut config);
            WebPFreeDecBuffer(&mut config.output);
            (status == VP8_STATUS_OK).then_some(DecodedImage {
                width,
                height,
                rgba,
            })
        }
    }
}

fn check_size(width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!(
            "WebP holds at most {MAX_SIDE} px per side ({width}x{height})"
        ));
    }
    Ok(())
}

/// One RIFF chunk of a WebP file.
pub(crate) struct Chunk<'a> {
    pub(crate) id: [u8; 4],
    pub(crate) data: &'a [u8],
}

pub(crate) fn chunks(webp: &[u8]) -> Result<Vec<Chunk<'_>>, String> {
    if webp.len() < 12 || &webp[0..4] != b"RIFF" || &webp[8..12] != b"WEBP" {
        return Err("not a WebP file".into());
    }
    let mut out = Vec::new();
    let mut pos = 12;
    while pos + 8 <= webp.len() {
        let id = [webp[pos], webp[pos + 1], webp[pos + 2], webp[pos + 3]];
        let size = u32::from_le_bytes([webp[pos + 4], webp[pos + 5], webp[pos + 6], webp[pos + 7]])
            as usize;
        let start = pos + 8;
        let end = start.checked_add(size).filter(|e| *e <= webp.len());
        let end = end.ok_or("WebP chunk overruns the file")?;
        out.push(Chunk {
            id,
            data: &webp[start..end],
        });
        pos = end + (size & 1);
    }
    Ok(out)
}

pub(crate) fn push_chunk(out: &mut Vec<u8>, id: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

/// [`with_all_metadata`] without XMP.
pub fn with_metadata(
    webp: &[u8],
    width: u32,
    height: u32,
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    with_all_metadata(webp, width, height, icc, exif, None)
}

/// Rebuild a single-image WebP with an ICC profile, an EXIF block (TIFF body) and / or an XMP packet,
/// in the order the container spec requires: `VP8X`, `ICCP`, `ALPH` + `VP8 ` (or `VP8L`), `EXIF`,
/// `XMP `. Returns the input unchanged when there is nothing to add.
pub fn with_all_metadata(
    webp: &[u8],
    width: u32,
    height: u32,
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
    xmp: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    if icc.is_none() && exif.is_none() && xmp.is_none() {
        return Ok(webp.to_vec());
    }
    check_size(width, height)?;
    let all = chunks(webp)?;
    let image: Vec<&Chunk> = all
        .iter()
        .filter(|c| matches!(&c.id, b"ALPH" | b"VP8 " | b"VP8L"))
        .collect();
    if !image.iter().any(|c| matches!(&c.id, b"VP8 " | b"VP8L")) {
        return Err("WebP without image data".into());
    }
    let alpha = image.iter().any(|c| &c.id == b"ALPH")
        || all
            .iter()
            .any(|c| &c.id == b"VP8X" && c.data.first().is_some_and(|f| f & 0x10 != 0));
    let mut flags = 0u8;
    if icc.is_some() {
        flags |= 0x20;
    }
    if alpha {
        flags |= 0x10;
    }
    if exif.is_some() {
        flags |= 0x08;
    }
    if xmp.is_some() {
        flags |= 0x04;
    }
    let mut vp8x = vec![flags, 0, 0, 0];
    vp8x.extend_from_slice(&(width - 1).to_le_bytes()[..3]);
    vp8x.extend_from_slice(&(height - 1).to_le_bytes()[..3]);
    let mut body = b"WEBP".to_vec();
    push_chunk(&mut body, b"VP8X", &vp8x);
    if let Some(p) = icc {
        push_chunk(&mut body, b"ICCP", p);
    }
    for c in &image {
        push_chunk(&mut body, &c.id, c.data);
    }
    if let Some(t) = exif {
        push_chunk(&mut body, b"EXIF", t);
    }
    if let Some(x) = xmp {
        push_chunk(&mut body, b"XMP ", x);
    }
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// Animated WebP (T-043, D-098): libwebp's `WebPAnimEncoder` from libwebpmux. The structs mirror
/// `<webp/encode.h>` / `<webp/mux.h>` (encoder ABI 0x0210, mux ABI 0x0109); their sizes are
/// asserted against the C compiler's (`anim::tests`), so a header change fails a test, not a file.
#[cfg(feature = "libwebp")]
pub mod anim {
    use std::os::raw::{c_char, c_float, c_int, c_void};

    const ENCODER_ABI: c_int = 0x0210;
    const MUX_ABI: c_int = 0x0109;

    #[repr(C)]
    pub struct WebPConfig {
        pub lossless: c_int,
        pub quality: c_float,
        pub method: c_int,
        pub image_hint: c_int,
        pub target_size: c_int,
        pub target_psnr: c_float,
        pub segments: c_int,
        pub sns_strength: c_int,
        pub filter_strength: c_int,
        pub filter_sharpness: c_int,
        pub filter_type: c_int,
        pub autofilter: c_int,
        pub alpha_compression: c_int,
        pub alpha_filtering: c_int,
        pub alpha_quality: c_int,
        pub pass: c_int,
        pub show_compressed: c_int,
        pub preprocessing: c_int,
        pub partitions: c_int,
        pub partition_limit: c_int,
        pub emulate_jpeg_size: c_int,
        pub thread_level: c_int,
        pub low_memory: c_int,
        pub near_lossless: c_int,
        pub exact: c_int,
        pub use_delta_palette: c_int,
        pub use_sharp_yuv: c_int,
        pub qmin: c_int,
        pub qmax: c_int,
    }

    #[repr(C)]
    pub struct WebPPicture {
        pub use_argb: c_int,
        pub colorspace: c_int,
        pub width: c_int,
        pub height: c_int,
        y: *mut u8,
        u: *mut u8,
        v: *mut u8,
        y_stride: c_int,
        uv_stride: c_int,
        a: *mut u8,
        a_stride: c_int,
        pad1: [u32; 2],
        argb: *mut u32,
        argb_stride: c_int,
        pad2: [u32; 3],
        writer: *mut c_void,
        custom_ptr: *mut c_void,
        extra_info_type: c_int,
        extra_info: *mut u8,
        stats: *mut c_void,
        pub error_code: c_int,
        progress_hook: *mut c_void,
        user_data: *mut c_void,
        pad3: [u32; 3],
        pad4: *mut u8,
        pad5: *mut u8,
        pad6: [u32; 8],
        memory_: *mut c_void,
        memory_argb_: *mut c_void,
        pad7: [*mut c_void; 2],
    }

    #[repr(C)]
    pub struct WebPMuxAnimParams {
        pub bgcolor: u32,
        pub loop_count: c_int,
    }

    #[repr(C)]
    pub struct WebPAnimEncoderOptions {
        pub anim_params: WebPMuxAnimParams,
        pub minimize_size: c_int,
        pub kmin: c_int,
        pub kmax: c_int,
        pub allow_mixed: c_int,
        pub verbose: c_int,
        padding: [u32; 4],
    }

    #[repr(C)]
    pub struct WebPData {
        pub bytes: *const u8,
        pub size: usize,
    }

    #[repr(C)]
    pub struct WebPAnimEncoder {
        _private: [u8; 0],
    }

    extern "C" {
        fn WebPConfigInitInternal(
            c: *mut WebPConfig,
            preset: c_int,
            quality: c_float,
            abi: c_int,
        ) -> c_int;
        fn WebPValidateConfig(c: *const WebPConfig) -> c_int;
        fn WebPPictureInitInternal(p: *mut WebPPicture, abi: c_int) -> c_int;
        fn WebPPictureImportRGBA(p: *mut WebPPicture, rgba: *const u8, stride: c_int) -> c_int;
        fn WebPPictureFree(p: *mut WebPPicture);
        fn WebPAnimEncoderOptionsInitInternal(o: *mut WebPAnimEncoderOptions, abi: c_int) -> c_int;
        fn WebPAnimEncoderNewInternal(
            w: c_int,
            h: c_int,
            o: *const WebPAnimEncoderOptions,
            abi: c_int,
        ) -> *mut WebPAnimEncoder;
        fn WebPAnimEncoderAdd(
            e: *mut WebPAnimEncoder,
            p: *mut WebPPicture,
            timestamp_ms: c_int,
            c: *const WebPConfig,
        ) -> c_int;
        fn WebPAnimEncoderAssemble(e: *mut WebPAnimEncoder, out: *mut WebPData) -> c_int;
        fn WebPAnimEncoderGetError(e: *mut WebPAnimEncoder) -> *const c_char;
        fn WebPAnimEncoderDelete(e: *mut WebPAnimEncoder);
        fn WebPFree(ptr: *mut c_void);
    }

    /// The encoder, deleted on every exit path.
    struct Encoder(*mut WebPAnimEncoder);

    impl Drop for Encoder {
        fn drop(&mut self) {
            // SAFETY: created by WebPAnimEncoderNewInternal, deleted exactly once here.
            unsafe { WebPAnimEncoderDelete(self.0) }
        }
    }

    impl Encoder {
        fn error(&self, what: &str) -> String {
            // SAFETY: the encoder is alive; libwebp returns a static or encoder-owned C string.
            let msg = unsafe { WebPAnimEncoderGetError(self.0) };
            let detail = if msg.is_null() {
                String::new()
            } else {
                // SAFETY: a NUL-terminated string owned by the encoder, read before it is freed.
                unsafe { std::ffi::CStr::from_ptr(msg) }
                    .to_string_lossy()
                    .into_owned()
            };
            format!("libwebp animation: {what}: {detail}")
        }
    }

    /// Encode `frames` (straight RGBA, all `width` x `height`, each shown `delay_ms`) as one
    /// animated WebP that loops forever. Lossy at `quality` (1-100), or `lossless`.
    pub fn encode(
        frames: &[(&[u8], u32)],
        width: u32,
        height: u32,
        quality: u8,
        lossless: bool,
    ) -> Result<Vec<u8>, String> {
        super::check_size(width, height)?;
        let (w, h) = (width as c_int, height as c_int);
        let mut config = std::mem::MaybeUninit::<WebPConfig>::zeroed();
        // SAFETY: init writes every field of the (zeroed) struct; ABI matches the mirrored layout.
        let mut config = unsafe {
            if WebPConfigInitInternal(
                config.as_mut_ptr(),
                0,
                f32::from(quality.clamp(1, 100)),
                ENCODER_ABI,
            ) == 0
            {
                return Err("libwebp: WebPConfig init refused (ABI)".into());
            }
            config.assume_init()
        };
        config.lossless = c_int::from(lossless);
        // Keep the colour under transparent pixels in lossless mode (exact pixels, like image-webp).
        config.exact = c_int::from(lossless);
        // SAFETY: a fully initialised config.
        if unsafe { WebPValidateConfig(&config) } == 0 {
            return Err("libwebp: invalid encoder settings".into());
        }
        let mut options = std::mem::MaybeUninit::<WebPAnimEncoderOptions>::zeroed();
        // SAFETY: init fills the options; loop_count 0 = forever.
        let options = unsafe {
            if WebPAnimEncoderOptionsInitInternal(options.as_mut_ptr(), MUX_ABI) == 0 {
                return Err("libwebp: animation options init refused (ABI)".into());
            }
            let mut o = options.assume_init();
            o.anim_params.loop_count = 0;
            o
        };
        // SAFETY: valid size and options; the result is owned by `Encoder`.
        let raw = unsafe { WebPAnimEncoderNewInternal(w, h, &options, MUX_ABI) };
        if raw.is_null() {
            return Err("libwebp: cannot create the animation encoder".into());
        }
        let enc = Encoder(raw);
        let mut timestamp: c_int = 0;
        for (i, (rgba, delay_ms)) in frames.iter().enumerate() {
            if rgba.len() != width as usize * height as usize * 4 {
                return Err(format!("frame {i}: size differs from the first frame"));
            }
            let mut pic = std::mem::MaybeUninit::<WebPPicture>::zeroed();
            // SAFETY: init fills the picture; import copies the pixels into libwebp's buffer, which
            // WebPPictureFree releases on every path below.
            unsafe {
                if WebPPictureInitInternal(pic.as_mut_ptr(), ENCODER_ABI) == 0 {
                    return Err("libwebp: picture init refused (ABI)".into());
                }
                let mut pic = pic.assume_init();
                pic.use_argb = 1;
                pic.width = w;
                pic.height = h;
                if WebPPictureImportRGBA(&mut pic, rgba.as_ptr(), w * 4) == 0 {
                    WebPPictureFree(&mut pic);
                    return Err(format!("libwebp: frame {i}: out of memory"));
                }
                let ok = WebPAnimEncoderAdd(enc.0, &mut pic, timestamp, &config);
                WebPPictureFree(&mut pic);
                if ok == 0 {
                    return Err(enc.error(&format!("frame {i}")));
                }
            }
            timestamp = timestamp.saturating_add(*delay_ms as c_int);
        }
        let mut data = WebPData {
            bytes: std::ptr::null(),
            size: 0,
        };
        // SAFETY: a NULL frame marks the end (its timestamp is the last frame's end); Assemble
        // allocates `data`, freed with WebPFree after the copy.
        unsafe {
            if WebPAnimEncoderAdd(enc.0, std::ptr::null_mut(), timestamp, std::ptr::null()) == 0 {
                return Err(enc.error("end of animation"));
            }
            if WebPAnimEncoderAssemble(enc.0, &mut data) == 0 {
                return Err(enc.error("assemble"));
            }
            let out = std::slice::from_raw_parts(data.bytes, data.size).to_vec();
            WebPFree(data.bytes as *mut c_void);
            Ok(out)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// The C sizes on this system (`cc` + the installed headers, 2026-10-07): WebPConfig 116,
        /// WebPPicture 256, WebPAnimEncoderOptions 44, WebPData 16 bytes (x86_64).
        #[test]
        fn mirrored_structs_match_the_c_headers() {
            assert_eq!(std::mem::size_of::<WebPConfig>(), 116);
            assert_eq!(std::mem::size_of::<WebPPicture>(), 256);
            assert_eq!(std::mem::size_of::<WebPAnimEncoderOptions>(), 44);
            assert_eq!(std::mem::size_of::<WebPData>(), 16);
            assert_eq!(std::mem::offset_of!(WebPPicture, error_code), 136);
            assert_eq!(std::mem::offset_of!(WebPConfig, exact), 96);
        }

        #[test]
        fn three_frames_round_trip_with_their_delays() {
            let frame = |v: u8| [v, 255 - v, 40, 255].repeat(16 * 12);
            let (a, b, c) = (frame(0), frame(120), frame(240));
            let frames = [(&a[..], 100u32), (&b[..], 250), (&c[..], 400)];
            for lossless in [false, true] {
                let webp = encode(&frames, 16, 12, 80, lossless).unwrap();
                assert_eq!(&webp[..4], b"RIFF");
                assert!(
                    webp.windows(4).any(|w| w == b"ANIM"),
                    "an animated container"
                );
                let dec =
                    image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(&webp)).unwrap();
                use image::AnimationDecoder;
                let got: Vec<image::Frame> = dec.into_frames().collect::<Result<_, _>>().unwrap();
                assert_eq!(got.len(), 3, "lossless {lossless}");
                let delays: Vec<u32> = got
                    .iter()
                    .map(|f| {
                        let (n, d) = f.delay().numer_denom_ms();
                        n / d
                    })
                    .collect();
                assert_eq!(delays, [100, 250, 400]);
                if lossless {
                    // Frame 0 is drawn as is; image-webp blends the later frames onto it and rounds
                    // 255 * x / 256 down (120 -> 119), so those compare within 1. Exactness through
                    // libwebp's own decoder is checked by hand in journal 0082.
                    assert_eq!(got[0].buffer().as_raw(), &a, "lossless frame 0 is exact");
                    let close = got[1]
                        .buffer()
                        .as_raw()
                        .iter()
                        .zip(&b)
                        .all(|(x, y)| x.abs_diff(*y) <= 1);
                    assert!(close, "frame 1 within the decoder's blend rounding");
                    assert!(
                        webp.windows(4).any(|w| w == b"VP8L"),
                        "lossless frames are VP8L"
                    );
                } else {
                    assert!(
                        !webp.windows(4).any(|w| w == b"VP8L"),
                        "lossy frames are VP8"
                    );
                }
            }
            assert!(encode(&[(&a[..2], 10)], 16, 12, 80, false)
                .unwrap_err()
                .contains("size differs"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(webp: &[u8]) -> Vec<String> {
        chunks(webp)
            .unwrap()
            .iter()
            .map(|c| String::from_utf8_lossy(&c.id).into_owned())
            .collect()
    }

    /// A tiny lossless WebP from image-webp (no libwebp needed): a VP8L image chunk.
    fn vp8l(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut out)
            .encode(
                &vec![90u8; (w * h * 3) as usize],
                w,
                h,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        out
    }

    #[test]
    fn metadata_chunks_are_placed_in_spec_order_with_flags() {
        let plain = vp8l(5, 3);
        assert_eq!(ids(&plain), ["VP8L"]);
        let icc = [1u8, 2, 3];
        let exif = b"II*\0\x08\0\0\0\0\0\0\0\0\0";
        let out = with_metadata(&plain, 5, 3, Some(&icc), Some(exif)).unwrap();
        assert_eq!(ids(&out), ["VP8X", "ICCP", "VP8L", "EXIF"]);
        let all = chunks(&out).unwrap();
        let vp8x = all[0].data;
        assert_eq!(vp8x[0], 0x20 | 0x08, "ICC + EXIF flags, no alpha");
        assert_eq!(&vp8x[4..7], &[4, 0, 0], "canvas width - 1");
        assert_eq!(&vp8x[7..10], &[2, 0, 0], "canvas height - 1");
        assert_eq!(all[1].data, icc, "odd-sized chunk padded, data intact");
        assert_eq!(
            u32::from_le_bytes(out[4..8].try_into().unwrap()) as usize,
            out.len() - 8,
            "RIFF size"
        );
        // still a valid image
        let img = image::load_from_memory(&out).unwrap();
        assert_eq!((img.width(), img.height()), (5, 3));
        // nothing to add = untouched
        assert_eq!(with_metadata(&plain, 5, 3, None, None).unwrap(), plain);
    }

    #[test]
    fn too_large_and_broken_inputs_are_refused() {
        assert!(check_size(16384, 10).is_err());
        assert!(check_size(16383, 16383).is_ok());
        assert!(with_metadata(b"RIFF\0\0\0\0WEBP", 1, 1, Some(&[1]), None).is_err());
        assert!(with_metadata(b"not webp", 1, 1, Some(&[1]), None).is_err());
    }

    #[cfg(feature = "libwebp")]
    #[test]
    fn lossy_round_trip_keeps_the_picture() {
        let (w, h) = (96u32, 64u32);
        let rgba: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                [(x * 255 / w) as u8, (y * 255 / h) as u8, 100, 255]
            })
            .collect();
        let out = encode_lossy(&rgba, w, h, 80).unwrap();
        assert_eq!(ids(&out), ["VP8 "]);
        let back = image::load_from_memory(&out).unwrap().to_rgba8();
        assert_eq!((back.width(), back.height()), (w, h));
        let mse: f64 = back
            .as_raw()
            .iter()
            .zip(&rgba)
            .map(|(a, b)| (*a as f64 - *b as f64).powi(2))
            .sum::<f64>()
            / rgba.len() as f64;
        let psnr = 10.0 * (255.0f64 * 255.0 / mse.max(1e-9)).log10();
        assert!(psnr > 35.0, "PSNR {psnr:.1} dB");
        // with transparency: ALPH + VP8 inside VP8X, and the flag survives a metadata rebuild
        let mut holes = rgba.clone();
        holes[3] = 0;
        let out = encode_lossy(&holes, w, h, 80).unwrap();
        let out = with_metadata(&out, w, h, None, Some(b"II*\0\x08\0\0\0\0\0\0\0\0\0")).unwrap();
        assert_eq!(ids(&out), ["VP8X", "ALPH", "VP8 ", "EXIF"]);
        assert_eq!(chunks(&out).unwrap()[0].data[0], 0x10 | 0x08);
    }

    /// T-083 (D-051): a still WebP through libwebp gives the image crate's pixels - exactly for
    /// lossless, within a few levels for lossy (two decoders of one bitstream), alpha exact.
    #[cfg(feature = "libwebp")]
    #[test]
    fn libwebp_still_decode_matches_the_image_crate() {
        let (w, h) = (37u32, 23u32);
        let rgb: Vec<u8> = (0..w * h * 3).map(|i| (i * 7 % 251) as u8).collect();
        let mut lossless = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut lossless)
            .encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
            .unwrap();
        let ours = decode_still(&lossless).expect("libwebp decodes a lossless still");
        let theirs = image::load_from_memory(&lossless).unwrap().to_rgba8();
        assert_eq!((ours.width, ours.height), (w, h));
        assert_eq!(ours.rgba, theirs.into_raw(), "lossless: the same pixels");

        let rgba: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                [
                    (i % 256) as u8,
                    (i * 3 % 256) as u8,
                    128,
                    (i * 5 % 256) as u8,
                ]
            })
            .collect();
        let lossy = encode_lossy(&rgba, w, h, 90).unwrap();
        let ours = decode_still(&lossy).expect("libwebp decodes a lossy still with alpha");
        let theirs = image::load_from_memory(&lossy)
            .unwrap()
            .to_rgba8()
            .into_raw();
        assert_eq!(ours.rgba.len(), theirs.len());
        let alpha = |v: &[u8]| v.iter().skip(3).step_by(4).copied().collect::<Vec<_>>();
        assert_eq!(alpha(&ours.rgba), alpha(&theirs), "lossy: alpha exact");
        let max = ours
            .rgba
            .iter()
            .zip(&theirs)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(
            max <= 3,
            "lossy: libwebp and image-webp differ by {max} levels"
        );
    }

    /// T-299: libwebp's still decode is held to blik's ceiling at its allocation (640 x 480 = 1.2 MB
    /// of RGBA: refused under 1 MB, decoded under 2); `still_size` reads the size libwebp sees.
    #[cfg(feature = "libwebp")]
    #[test]
    fn libwebp_still_decode_is_held_to_the_ceiling() {
        let (w, h) = (640u32, 480u32);
        let rgb = vec![90u8; (w * h * 3) as usize];
        let mut lossless = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut lossless)
            .encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
            .unwrap();
        assert_eq!(still_size(&lossless), Some((w, h)));
        assert!(decode_still_within(&lossless, 1).is_none());
        assert_eq!(
            decode_still_within(&lossless, 2).map(|i| (i.width, i.height)),
            Some((w, h))
        );
    }

    /// An animation, a damaged file and a non-WebP fall back to the image crate (None).
    #[test]
    fn libwebp_still_decode_refuses_animations_and_garbage() {
        assert!(decode_still(b"RIFF\x10\0\0\0WEBPVP8 junk").is_none());
        assert!(decode_still(b"\x89PNG\r\n\x1a\n").is_none());
        #[cfg(feature = "libwebp")]
        {
            let (w, h) = (8u32, 6u32);
            let a = vec![200u8; (w * h * 4) as usize];
            let b = vec![20u8; (w * h * 4) as usize];
            let anim = anim::encode(&[(&a[..], 100), (&b[..], 100)], w, h, 80, false).unwrap();
            assert!(
                decode_still(&anim).is_none(),
                "an animation stays with the image crate"
            );
        }
    }
}
