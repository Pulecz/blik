//! Spike S9 - crop_transform: pin turbojpeg's TransformCrop semantics before the v0.6.x crop
//! slice is built (SPIKE GATE; DESIGN sec 6, spike S8 follow-up).
//!
//! Questions (RUN.md):
//!   R0  rect mapping - map a display-space rect through the inverse dihedral orient into
//!       stored space; verify against image-crate reference for all 8 orients. (After R1
//!       this mapping is NOT needed by the app - crop is dest-space - but it validates the
//!       reference math the other probes compare against.)
//!   R1  order - the turbojpeg crate doc says "Crop the input image before applying the
//!       transform"; the first run PROVED THE OPPOSITE: the region is applied AFTER the op,
//!       in DESTINATION space (the libjpeg-turbo jpegtran behavior). R1 pins that.
//!   R2  alignment - which x/y does perfect=true accept per subsampling; are arbitrary w/h
//!       accepted; R2b: crop can NOT rescue a rotate on an unaligned source (op runs on the
//!       whole image first); R2c: which grid applies after an axis-swapping op (4:2:2).
//!   R3  EXIF orientation 6 + crop composed into one Transform shows what the user framed.
//!   R4  metadata - APP1 is copied verbatim through a crop (so any EXIF pixel-dimension
//!       tags go stale; decide note-vs-patch).
//!   R5  speed - crop a 24MP synth at each subsampling.

use turbojpeg::{Subsamp, Transform, TransformCrop, TransformOp, Transformer};

// ---------- dihedral orient (fresh copy of the app's model: flip horizontally FIRST, then
// rotate clockwise `quarters`; spike code is never promoted) ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Orient {
    flip: bool,
    quarters: u8,
}

impl Orient {
    fn from_exif(o: u32) -> Orient {
        let (flip, quarters) = match o {
            2 => (true, 0),
            3 => (false, 2),
            4 => (true, 2),
            5 => (true, 1),
            6 => (false, 1),
            7 => (true, 3),
            8 => (false, 3),
            _ => (false, 0),
        };
        Orient { flip, quarters }
    }

    /// A reflection is its own inverse; a pure rotation inverts its angle.
    fn inverse(self) -> Orient {
        if self.flip {
            self
        } else {
            Orient {
                flip: false,
                quarters: (4 - self.quarters) % 4,
            }
        }
    }
}

fn orient_to_op(o: Orient) -> TransformOp {
    match (o.flip, o.quarters) {
        (false, 0) => TransformOp::None,
        (false, 1) => TransformOp::Rot90,
        (false, 2) => TransformOp::Rot180,
        (false, 3) => TransformOp::Rot270,
        (true, 0) => TransformOp::Hflip,
        (true, 1) => TransformOp::Transverse,
        (true, 2) => TransformOp::Vflip,
        _ => TransformOp::Transpose, // (true, 3)
    }
}

/// A rectangle in pixel space: x, y, w, h.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rect {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

/// Map `r`, given inside an image of `dims` = (w, h), to its place after `o` is applied to
/// that image. Flip first, then clockwise quarter turns (the same order the app's Orient uses).
fn map_rect(r: Rect, dims: (u32, u32), o: Orient) -> (Rect, (u32, u32)) {
    let (mut w, mut h) = dims;
    let mut r = r;
    if o.flip {
        r.x = w - r.x - r.w;
    }
    for _ in 0..o.quarters {
        // Rotate the image 90 degrees CW: point (x, y) -> (h - 1 - y, x); the rect's new
        // left edge comes from its old BOTTOM edge.
        r = Rect {
            x: h - r.y - r.h,
            y: r.x,
            w: r.h,
            h: r.w,
        };
        std::mem::swap(&mut w, &mut h);
    }
    (r, (w, h))
}

// ---------- pixel reference ops ----------

fn apply_orient(img: &image::RgbImage, o: Orient) -> image::RgbImage {
    use image::imageops::{flip_horizontal, rotate90};
    let mut out = if o.flip {
        flip_horizontal(img)
    } else {
        img.clone()
    };
    for _ in 0..o.quarters {
        out = rotate90(&out);
    }
    out
}

fn crop_ref(img: &image::RgbImage, r: Rect) -> image::RgbImage {
    image::imageops::crop_imm(img, r.x, r.y, r.w, r.h).to_image()
}

// ---------- JPEG helpers (S8 patterns) ----------

fn synth_pixels(w: u32, h: u32) -> Vec<u8> {
    let mut px = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            px.push((x * 255 / w) as u8);
            px.push((y * 255 / h) as u8);
            px.push(((x / 16 + y / 16) % 2 * 200) as u8); // 16px checker: crop offsets visible
        }
    }
    px
}

fn synth_jpeg(w: u32, h: u32, subsamp: Subsamp, quality: i32) -> Vec<u8> {
    let px = synth_pixels(w, h);
    let image = turbojpeg::Image {
        pixels: px.as_slice(),
        width: w as usize,
        pitch: (w * 3) as usize,
        height: h as usize,
        format: turbojpeg::PixelFormat::RGB,
    };
    let mut compressor = turbojpeg::Compressor::new().expect("compressor");
    compressor.set_subsamp(subsamp).expect("subsamp");
    compressor.set_quality(quality).expect("quality");
    compressor.compress_to_vec(image).expect("compress")
}

fn decode_rgb(jpeg: &[u8]) -> image::RgbImage {
    image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg)
        .expect("decode")
        .to_rgb8()
}

fn max_abs_diff(a: &image::RgbImage, b: &image::RgbImage) -> u8 {
    assert_eq!(a.dimensions(), b.dimensions(), "dims must match to diff");
    a.as_raw()
        .iter()
        .zip(b.as_raw())
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap_or(0)
}

/// Wrap `jpeg` with a minimal little-endian Exif APP1 whose IFD0 carries Orientation.
fn with_exif(jpeg: &[u8], orient: u16) -> Vec<u8> {
    let mut tiff: Vec<u8> = Vec::new();
    tiff.extend(b"II");
    tiff.extend(42u16.to_le_bytes());
    tiff.extend(8u32.to_le_bytes());
    tiff.extend(1u16.to_le_bytes());
    tiff.extend(0x0112u16.to_le_bytes());
    tiff.extend(3u16.to_le_bytes());
    tiff.extend(1u32.to_le_bytes());
    tiff.extend(orient.to_le_bytes());
    tiff.extend(0u16.to_le_bytes());
    tiff.extend(0u32.to_le_bytes());
    let mut app1 = vec![0xFF, 0xE1];
    app1.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
    app1.extend(b"Exif\0\0");
    app1.extend(tiff);
    let mut out = vec![0xFF, 0xD8];
    out.extend(app1);
    out.extend(&jpeg[2..]);
    out
}

fn crop_jpeg(jpeg: &[u8], op: TransformOp, r: Rect, perfect: bool) -> Result<Vec<u8>, String> {
    let mut t = Transform::op(op);
    t.perfect = perfect;
    t.crop = Some(TransformCrop {
        x: r.x as usize,
        y: r.y as usize,
        width: Some(r.w as usize),
        height: Some(r.h as usize),
    });
    Transformer::new()
        .expect("transformer")
        .transform_to_vec(&t, jpeg)
        .map_err(|e| e.to_string())
}

fn ok(name: &str, pass: bool, detail: &str) -> bool {
    println!("  [{}] {} - {}", if pass { "PASS" } else { "FAIL" }, name, detail);
    pass
}

fn main() {
    let mut all = true;

    // ---- R0: rect mapping vs pixel reference, all 8 orients ----
    println!("R0: display->stored rect mapping (all 8 orients, pixel reference)");
    {
        let base = image::RgbImage::from_fn(96, 64, |x, y| {
            image::Rgb([(x % 251) as u8, (y % 241) as u8, ((x * 7 + y * 13) % 255) as u8])
        });
        let mut pass = true;
        for flip in [false, true] {
            for q in 0..4u8 {
                let o = Orient { flip, quarters: q };
                let display = apply_orient(&base, o);
                let ddims = display.dimensions();
                let drect = Rect { x: 17, y: 9, w: 30, h: 22 };
                // Path A: crop the display image directly.
                let a = crop_ref(&display, drect);
                // Path B: map the rect into stored space, crop there, then orient the crop.
                let (srect, sdims) = map_rect(drect, ddims, o.inverse());
                assert_eq!(sdims, base.dimensions(), "inverse mapping returns stored dims");
                let b = apply_orient(&crop_ref(&base, srect), o);
                if a != b {
                    pass = false;
                    println!("    mismatch at flip={flip} q={q}: {srect:?}");
                }
            }
        }
        all &= ok("map_rect", pass, "crop(display) == orient(crop(stored, inverse-mapped))");
    }

    // ---- R1: crop region is in DESTINATION space, applied after the op ----
    println!("R1: crop-after-op (region in destination space; crate doc says the opposite)");
    {
        // 4:4:4: 4:2:0 chroma upsampling is not rotation-invariant (S8 finding 3), which
        // would swamp the compare with chroma edge error on the checker pattern.
        let jpeg = synth_jpeg(256, 128, Subsamp::None, 95);
        let stored = decode_rgb(&jpeg);
        let r = Rect { x: 32, y: 16, w: 64, h: 48 };
        let out = crop_jpeg(&jpeg, TransformOp::Rot90, r, true).expect("crop+rot90");
        let got = decode_rgb(&out);
        // Destination space: rotate the whole image first, then crop the rect as given.
        let rot = apply_orient(&stored, Orient { flip: false, quarters: 1 });
        let rot_then_crop = crop_ref(&rot, r);
        let pass_dims = got.dimensions() == rot_then_crop.dimensions();
        let d = if pass_dims { max_abs_diff(&got, &rot_then_crop) } else { 255 };
        all &= ok(
            "op then crop",
            pass_dims && d <= 4,
            &format!("out {:?} == rot90-then-crop {:?}, max diff {d} (crop rect = what the user sees)", got.dimensions(), rot_then_crop.dimensions()),
        );
    }

    // ---- R2: alignment rules per subsampling ----
    println!("R2: alignment per subsampling (perfect=true)");
    for (sub, name, mw, mh) in [
        (Subsamp::Sub2x2, "4:2:0", 16u32, 16u32),
        (Subsamp::Sub2x1, "4:2:2", 16, 8),
        (Subsamp::None, "4:4:4", 8, 8),
    ] {
        assert_eq!((sub.mcu_width() as u32, sub.mcu_height() as u32), (mw, mh), "crate MCU table");
        let jpeg = synth_jpeg(320, 240, sub, 95);
        // aligned x/y, arbitrary w/h (not reaching the edge)
        let r_ok = Rect { x: mw, y: mh, w: 70, h: 50 };
        let aligned = crop_jpeg(&jpeg, TransformOp::None, r_ok, true);
        let aligned_pass = match &aligned {
            Ok(out) => decode_rgb(out).dimensions() == (70, 50),
            Err(_) => false,
        };
        all &= ok(&format!("{name} aligned x/y + free w/h"), aligned_pass, &format!("x={mw} y={mh} w=70 h=50 -> {:?}", aligned.as_ref().map(|o| decode_rgb(o).dimensions())));
        // off-grid x
        let r_bad = Rect { x: mw / 2, y: 0, w: 64, h: 48 };
        let off = crop_jpeg(&jpeg, TransformOp::None, r_bad, true);
        all &= ok(&format!("{name} off-grid x refused"), off.is_err(), &format!("x={} -> {:?}", mw / 2, off.as_ref().err()));
    }

    // ---- R2b: crop can NOT rescue a rotate on an unaligned source (op runs first) ----
    println!("R2b: unaligned source + rotate stays refused even with a crop");
    {
        let jpeg = synth_jpeg(101, 71, Subsamp::Sub2x2, 95); // S8's refusal shape
        let plain_rot = Transformer::new().unwrap().transform_to_vec(
            &{
                let mut t = Transform::op(TransformOp::Rot90);
                t.perfect = true;
                t
            },
            &jpeg,
        );
        all &= ok("plain rot90 refused", plain_rot.is_err(), &format!("{:?}", plain_rot.as_ref().err()));
        let r = Rect { x: 0, y: 0, w: 64, h: 96 };
        let with_crop = crop_jpeg(&jpeg, TransformOp::Rot90, r, true);
        all &= ok(
            "crop + rot90 refused too",
            with_crop.is_err(),
            &format!("op transforms the WHOLE image first -> {:?}", with_crop.as_ref().err()),
        );
        // but crop with op None works on the unaligned source (None is always perfect)
        let r2 = Rect { x: 16, y: 16, w: 70, h: 50 };
        let none_crop = crop_jpeg(&jpeg, TransformOp::None, r2, true);
        let pass = matches!(&none_crop, Ok(out) if decode_rgb(out).dimensions() == (70, 50));
        all &= ok("op None crop on 101x71 ok", pass, &format!("{:?}", none_crop.as_ref().map(|o| decode_rgb(o).dimensions())));
    }

    // ---- R2c: after an axis-swapping op the grid is the DESTINATION image's grid ----
    println!("R2c: dest-space grid after rot90 on 4:2:2 (16x8 MCU becomes 8x16)");
    {
        let jpeg = synth_jpeg(320, 240, Subsamp::Sub2x1, 95);
        // dest after rot90 is 240x320 with subsampling transposed: expect x%8, y%16.
        let a = crop_jpeg(&jpeg, TransformOp::Rot90, Rect { x: 8, y: 16, w: 64, h: 64 }, true);
        let b = crop_jpeg(&jpeg, TransformOp::Rot90, Rect { x: 16, y: 8, w: 64, h: 64 }, true);
        println!("    x=8 y=16 -> {:?}", a.as_ref().map(|o| decode_rgb(o).dimensions()));
        println!("    x=16 y=8 -> {:?}", b.as_ref().err());
        all &= ok(
            "swapped grid probed",
            a.is_ok() || b.is_ok(),
            &format!("accepted: x8y16={} x16y8={} (records which grid the app must snap to)", a.is_ok(), b.is_ok()),
        );
    }

    // ---- R3: EXIF orientation 6 + crop composed - the display rect IS the crop region ----
    println!("R3: EXIF 6 source, display-space rect used directly (4:4:4 for exact chroma)");
    {
        let stored_jpeg = synth_jpeg(320, 240, Subsamp::None, 95);
        let jpeg = with_exif(&stored_jpeg, 6);
        let stored = decode_rgb(&stored_jpeg);
        let net = Orient::from_exif(6); // what makes the display upright
        let display = apply_orient(&stored, net); // 240x320 portrait
        // Crop is dest-space (R1): the rect the user framed on screen goes in as-is, snapped
        // to the destination grid (8x8 at 4:4:4).
        let drect = Rect { x: 24, y: 40, w: 64, h: 96 };
        let out = crop_jpeg(&jpeg, orient_to_op(net), drect, true).expect("exif crop");
        let got = decode_rgb(&out);
        let expect = crop_ref(&display, drect);
        let pass_dims = got.dimensions() == expect.dimensions();
        let d = if pass_dims { max_abs_diff(&got, &expect) } else { 255 };
        all &= ok("exif6 framed crop", pass_dims && d <= 4, &format!("{:?} max diff {d}", got.dimensions()));
        // R4 rides along: the APP1 (with its orientation value) is copied verbatim.
        let app1_in = jpeg.windows(6).position(|w| w == b"Exif\0\0").is_some();
        let app1_out = out.windows(6).position(|w| w == b"Exif\0\0").is_some();
        let reader = exif::Reader::new()
            .read_from_container(&mut std::io::Cursor::new(&out))
            .expect("exif parse");
        let orient_out = reader
            .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
            .and_then(|f| f.value.get_uint(0));
        all &= ok(
            "R4 APP1 verbatim",
            app1_in && app1_out && orient_out == Some(6),
            &format!("APP1 kept, Orientation still {orient_out:?} (app must patch; any pixel-dim tags stay stale)"),
        );
    }

    // ---- R5: speed on 24MP ----
    println!("R5: crop speed, 6000x4000 -> 4000x3000 at (16,16)");
    for (sub, name) in [
        (Subsamp::Sub2x2, "4:2:0"),
        (Subsamp::Sub2x1, "4:2:2"),
        (Subsamp::None, "4:4:4"),
    ] {
        let jpeg = synth_jpeg(6000, 4000, sub, 92);
        let r = Rect { x: 16, y: 16, w: 4000, h: 3000 };
        let t0 = std::time::Instant::now();
        let out = crop_jpeg(&jpeg, TransformOp::None, r, true).expect("24MP crop");
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        println!("  {name}: {ms:.0} ms, in {} KB out {} KB", jpeg.len() / 1024, out.len() / 1024);
    }

    println!();
    println!("VERDICT: {}", if all { "PASS" } else { "FAIL" });
    std::process::exit(if all { 0 } else { 1 });
}
