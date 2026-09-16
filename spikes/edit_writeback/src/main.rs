//! S8 edit_writeback spike: can blik rotate/flip files ON DISK safely? (throwaway - never promoted)
//!
//! Answers, each with a printed PASS/FAIL line:
//! - R1 turbojpeg lossless transform: all five ops, time on a 24MP MCU-aligned JPEG (budget < 300 ms),
//!      and what `perfect` rejects on non-MCU-aligned dimensions (then what `trim` produces).
//! - R2 EXIF: the transform copies markers by default; after a physical rotate the Orientation tag
//!      must be reset to 1 - prove an in-place APP1/TIFF byte patch works (no extra dependency).
//! - R3 composition: stored pixels + EXIF orientation 6 + a user view-rotate compose into ONE
//!      physical op; validate two cases against reference pixel transforms.
//! - R4 PNG: image-crate rotate + re-encode is pixel-lossless; time a 4K PNG (budget < 1 s).
//! - R5 mtime: filetime restores the original mtime after an atomic tmp+rename overwrite.
//!
//! Run from this directory: `cargo run --release` (fixtures synthesized under
//! ../../bench/scratch/edit-writeback, gitignored; no real folders touched).

use std::path::{Path, PathBuf};
use std::time::Instant;

use turbojpeg::{Subsamp, Transform, TransformOp, Transformer};

fn main() {
    let scratch = PathBuf::from("../../bench/scratch/edit-writeback");
    std::fs::create_dir_all(&scratch).expect("mkdir scratch");
    let mut fails = 0usize;
    r1_lossless_and_perfect(&scratch, &mut fails);
    r2_exif_patch(&scratch, &mut fails);
    r3_composition(&mut fails);
    r4_png(&scratch, &mut fails);
    r5_mtime(&scratch, &mut fails);
    println!();
    if fails == 0 {
        println!("VERDICT: PASS (all R1-R5)");
    } else {
        println!("VERDICT: FAIL ({fails} check(s) failed)");
        std::process::exit(1);
    }
}

fn check(fails: &mut usize, ok: bool, label: &str, detail: String) {
    println!("{} {label}: {detail}", if ok { "PASS" } else { "FAIL" });
    if !ok {
        *fails += 1;
    }
}

// ---------- fixtures ----------

/// Synthesize an RGB gradient (deterministic, compresses like a photo-ish smooth image).
fn gradient_rgb(w: u32, h: u32) -> Vec<u8> {
    let mut px = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            px.push((x * 255 / w.max(1)) as u8);
            px.push((y * 255 / h.max(1)) as u8);
            px.push(((x + y) % 256) as u8);
        }
    }
    px
}

fn synth_jpeg(w: u32, h: u32, subsamp: Subsamp, quality: i32) -> Vec<u8> {
    let px = gradient_rgb(w, h);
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

/// Minimal EXIF APP1 (little-endian TIFF, IFD0 with one entry: Orientation = `orient`).
fn exif_app1(orient: u16) -> Vec<u8> {
    let mut tiff: Vec<u8> = Vec::new();
    tiff.extend(b"II"); // little-endian
    tiff.extend(42u16.to_le_bytes());
    tiff.extend(8u32.to_le_bytes()); // IFD0 at offset 8
    tiff.extend(1u16.to_le_bytes()); // 1 entry
    tiff.extend(0x0112u16.to_le_bytes()); // Orientation
    tiff.extend(3u16.to_le_bytes()); // SHORT
    tiff.extend(1u32.to_le_bytes()); // count
    tiff.extend(orient.to_le_bytes());
    tiff.extend(0u16.to_le_bytes()); // value padding
    tiff.extend(0u32.to_le_bytes()); // next IFD: none
    let payload_len = 6 + tiff.len(); // "Exif\0\0" + TIFF
    let mut app1 = vec![0xFF, 0xE1];
    app1.extend(((payload_len + 2) as u16).to_be_bytes());
    app1.extend(b"Exif\0\0");
    app1.extend(tiff);
    app1
}

/// Insert an APP1 right after SOI.
fn with_exif(jpeg: &[u8], orient: u16) -> Vec<u8> {
    assert_eq!(&jpeg[..2], &[0xFF, 0xD8], "not a JPEG");
    let mut out = vec![0xFF, 0xD8];
    out.extend(exif_app1(orient));
    out.extend(&jpeg[2..]);
    out
}

// ---------- the byte patch (the R2 mechanism the app would re-implement fresh) ----------

/// Find the Exif APP1 segment and patch the IFD0 Orientation (tag 0x0112, SHORT) in place.
/// Returns Err when there is no EXIF orientation to patch.
fn patch_orientation(jpeg: &mut [u8], new_value: u16) -> Result<(), String> {
    if jpeg.len() < 4 || jpeg[0] != 0xFF || jpeg[1] != 0xD8 {
        return Err("not a JPEG".into());
    }
    let mut pos = 2usize;
    while pos + 4 <= jpeg.len() {
        if jpeg[pos] != 0xFF {
            return Err(format!("marker sync lost at {pos}"));
        }
        let marker = jpeg[pos + 1];
        if marker == 0xDA {
            return Err("no Exif APP1 before SOS".into());
        }
        let seg_len = u16::from_be_bytes([jpeg[pos + 2], jpeg[pos + 3]]) as usize;
        let data_start = pos + 4;
        let data_end = pos + 2 + seg_len;
        if data_end > jpeg.len() {
            return Err("segment overruns file".into());
        }
        if marker == 0xE1 && jpeg[data_start..data_end].starts_with(b"Exif\0\0") {
            let tiff_start = data_start + 6;
            return patch_tiff_orientation(&mut jpeg[tiff_start..data_end], new_value);
        }
        pos = data_end;
    }
    Err("no Exif APP1 found".into())
}

fn patch_tiff_orientation(tiff: &mut [u8], new_value: u16) -> Result<(), String> {
    if tiff.len() < 8 {
        return Err("TIFF header short".into());
    }
    let little = match &tiff[..2] {
        b"II" => true,
        b"MM" => false,
        _ => return Err("bad TIFF byte order".into()),
    };
    let u16_at = |b: &[u8], o: usize| -> u16 {
        let raw = [b[o], b[o + 1]];
        if little { u16::from_le_bytes(raw) } else { u16::from_be_bytes(raw) }
    };
    let u32_at = |b: &[u8], o: usize| -> u32 {
        let raw = [b[o], b[o + 1], b[o + 2], b[o + 3]];
        if little { u32::from_le_bytes(raw) } else { u32::from_be_bytes(raw) }
    };
    let ifd0 = u32_at(tiff, 4) as usize;
    if ifd0 + 2 > tiff.len() {
        return Err("IFD0 offset out of range".into());
    }
    let count = u16_at(tiff, ifd0) as usize;
    for i in 0..count {
        let entry = ifd0 + 2 + i * 12;
        if entry + 12 > tiff.len() {
            return Err("IFD0 entry out of range".into());
        }
        let tag = u16_at(tiff, entry);
        let typ = u16_at(tiff, entry + 2);
        if tag == 0x0112 && typ == 3 {
            let value_off = entry + 8;
            let bytes = if little { new_value.to_le_bytes() } else { new_value.to_be_bytes() };
            tiff[value_off] = bytes[0];
            tiff[value_off + 1] = bytes[1];
            return Ok(());
        }
    }
    Err("no Orientation entry in IFD0".into())
}

fn read_orientation(jpeg: &[u8]) -> Option<u32> {
    let mut cursor = std::io::Cursor::new(jpeg);
    let exif = exif::Reader::new().read_from_container(&mut cursor).ok()?;
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?
        .value
        .get_uint(0)
}

// ---------- decode helpers ----------

fn decode_rgb(jpeg: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut decompressor = turbojpeg::Decompressor::new().expect("decompressor");
    let header = decompressor.read_header(jpeg).expect("header");
    let (w, h) = (header.width, header.height);
    let mut pixels = vec![0u8; w * h * 3];
    let image = turbojpeg::Image {
        pixels: pixels.as_mut_slice(),
        width: w,
        pitch: w * 3,
        height: h,
        format: turbojpeg::PixelFormat::RGB,
    };
    decompressor.decompress(jpeg, image).expect("decompress");
    (w as u32, h as u32, pixels)
}

fn rgb_image(w: u32, h: u32, px: Vec<u8>) -> image::RgbImage {
    image::RgbImage::from_raw(w, h, px).expect("raw len")
}

// ---------- R1 ----------

fn r1_lossless_and_perfect(scratch: &Path, fails: &mut usize) {
    println!("== R1 turbojpeg lossless transform ==");
    // 24MP, MCU-aligned for 4:2:0 (16x16): 6000 and 4000 are both multiples of 16.
    let big = synth_jpeg(6000, 4000, Subsamp::Sub2x2, 92);
    std::fs::write(scratch.join("big.jpg"), &big).expect("write big");
    let mut transformer = Transformer::new().expect("transformer");
    let ops = [
        ("rot90", TransformOp::Rot90),
        ("rot180", TransformOp::Rot180),
        ("rot270", TransformOp::Rot270),
        ("hflip", TransformOp::Hflip),
        ("vflip", TransformOp::Vflip),
    ];
    let mut worst_ms = 0.0f64;
    for (name, op) in ops {
        let mut t = Transform::op(op);
        t.perfect = true;
        let start = Instant::now();
        let out = transformer.transform_to_vec(&t, &big);
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        worst_ms = worst_ms.max(ms);
        match out {
            Ok(out) => println!("  {name}: {ms:.0} ms, {} -> {} bytes", big.len(), out.len()),
            Err(e) => println!("  {name}: ERROR {e}"),
        }
    }
    check(fails, worst_ms < 300.0, "R1 24MP budget", format!("worst op {worst_ms:.0} ms (budget 300)"));

    // Losslessness: rot90 then rot270 must give back the exact original pixels.
    let mut t90 = Transform::op(TransformOp::Rot90);
    t90.perfect = true;
    let rotated = transformer.transform_to_vec(&t90, &big).expect("rot90");
    let mut t270 = Transform::op(TransformOp::Rot270);
    t270.perfect = true;
    let back = transformer.transform_to_vec(&t270, &rotated).expect("rot270");
    let (w0, h0, px0) = decode_rgb(&big);
    let (w1, h1, px1) = decode_rgb(&back);
    check(
        fails,
        (w0, h0) == (w1, h1) && px0 == px1,
        "R1 roundtrip lossless",
        format!("rot90+rot270 pixels identical ({w0}x{h0})"),
    );

    // Non-MCU-aligned: what does `perfect` reject, what does `trim` produce?
    let odd = synth_jpeg(4001, 3001, Subsamp::Sub2x2, 90);
    std::fs::write(scratch.join("odd.jpg"), &odd).expect("write odd");
    let mut rejected = Vec::new();
    for (name, op) in ops {
        let mut t = Transform::op(op);
        t.perfect = true;
        if transformer.transform_to_vec(&t, &odd).is_err() {
            rejected.push(name);
        }
    }
    println!("  perfect=true rejects on 4001x3001: {rejected:?}");
    let mut t = Transform::op(TransformOp::Rot90);
    t.trim = true;
    match transformer.transform_to_vec(&t, &odd) {
        Ok(out) => {
            let header = turbojpeg::read_header(&out).expect("header");
            check(
                fails,
                true,
                "R1 trim fallback",
                format!("rot90+trim on 4001x3001 -> {}x{}", header.width, header.height),
            );
        }
        Err(e) => check(fails, false, "R1 trim fallback", format!("rot90+trim failed: {e}")),
    }
}

// ---------- R2 ----------

fn r2_exif_patch(scratch: &Path, fails: &mut usize) {
    println!("== R2 EXIF orientation reset ==");
    let base = synth_jpeg(1600, 1200, Subsamp::Sub2x2, 90);
    let tagged = with_exif(&base, 6);
    std::fs::write(scratch.join("exif6.jpg"), &tagged).expect("write exif6");
    check(
        fails,
        read_orientation(&tagged) == Some(6),
        "R2 fixture",
        "synthesized APP1 reads back as orientation 6 (kamadak-exif)".into(),
    );
    // Default transform copies markers: EXIF must survive.
    let mut transformer = Transformer::new().expect("transformer");
    let mut t = Transform::op(TransformOp::Rot90);
    t.perfect = true;
    let mut rotated = transformer.transform_to_vec(&t, &tagged).expect("rot90");
    let survived = read_orientation(&rotated);
    check(
        fails,
        survived == Some(6),
        "R2 markers copied",
        format!("orientation after transform (before patch) = {survived:?} (expect Some(6))"),
    );
    // The patch: reset to 1 in place, on the transformed bytes.
    let patched = patch_orientation(&mut rotated, 1);
    check(
        fails,
        patched.is_ok() && read_orientation(&rotated) == Some(1),
        "R2 byte patch",
        format!("patch result {patched:?}, re-read = {:?} (expect Some(1))", read_orientation(&rotated)),
    );
    std::fs::write(scratch.join("exif6-rotated-reset.jpg"), &rotated).expect("write result");
}

// ---------- R3 ----------

/// Reference: what the screen shows for stored pixels with EXIF orientation `o` (blik's
/// exif::apply_orientation table, re-stated here on image-crate RgbImage).
fn display_reference(img: &image::RgbImage, orientation: u32) -> image::RgbImage {
    use image::imageops::{flip_horizontal, flip_vertical, rotate180, rotate270, rotate90};
    match orientation {
        2 => flip_horizontal(img),
        3 => rotate180(img),
        4 => flip_vertical(img),
        5 => rotate90(&flip_horizontal(img)),
        6 => rotate90(img),
        7 => rotate270(&flip_horizontal(img)),
        8 => rotate270(img),
        _ => img.clone(),
    }
}

fn r3_composition(fails: &mut usize) {
    println!("== R3 orientation x view-rotate composition ==");
    // 4:4:4 here: with 4:2:0 the chroma UPSAMPLING filter is not rotation-invariant, so
    // decode-then-rotate differs from rotate-then-decode by a few chroma counts at edges even
    // though the transform itself is lossless (R1 proves that). 4:4:4 removes upsampling.
    let base = synth_jpeg(320, 240, Subsamp::None, 90);
    let tagged = with_exif(&base, 6);
    let (w, h, px) = decode_rgb(&tagged);
    let stored = rgb_image(w, h, px);
    let mut transformer = Transformer::new().expect("transformer");

    // Case A: orientation 6, no view rotate. Net physical op = Rot90; written file shows upright.
    let expect_a = display_reference(&stored, 6);
    let mut t = Transform::op(TransformOp::Rot90);
    t.perfect = true;
    let mut out = transformer.transform_to_vec(&t, &tagged).expect("rot90");
    patch_orientation(&mut out, 1).expect("patch");
    let (wa, ha, pxa) = decode_rgb(&out);
    let got_a = rgb_image(wa, ha, pxa);
    let diff_cw = max_abs_diff(&got_a, &expect_a);
    let alt_ccw = image::imageops::rotate270(&stored);
    let diff_ccw = max_abs_diff(&got_a, &alt_ccw);
    // Tolerance 4: a 90-degree transform transposes DCT coefficients, and libjpeg-turbo's integer
    // IDCT rounds rows-then-columns, so the decoded pixels differ from decode-then-rotate by up to
    // ~3 counts. The DCT data is identical (R1 roundtrip is exact); only decode rounding differs.
    check(
        fails,
        got_a.dimensions() == expect_a.dimensions() && diff_cw <= Some(4),
        "R3 case A",
        format!(
            "exif 6 + no view rotate: physical Rot90 vs on-screen pixels, max diff {diff_cw:?} (CCW ref {diff_ccw:?})"
        ),
    );

    // Case B: orientation 6 + user rotates the view CW once. Net physical op = Rot180.
    let expect_b = image::imageops::rotate90(&expect_a);
    let mut t = Transform::op(TransformOp::Rot180);
    t.perfect = true;
    let mut out = transformer.transform_to_vec(&t, &tagged).expect("rot180");
    patch_orientation(&mut out, 1).expect("patch");
    let (wb, hb, pxb) = decode_rgb(&out);
    let got_b = rgb_image(wb, hb, pxb);
    let diff_b = max_abs_diff(&got_b, &expect_b);
    check(
        fails,
        got_b.dimensions() == expect_b.dimensions() && diff_b <= Some(4),
        "R3 case B",
        format!("exif 6 + view CW: physical Rot180 vs on-screen-then-CW pixels, max diff {diff_b:?}"),
    );
}

/// Max absolute per-channel difference, or None when dimensions differ.
fn max_abs_diff(a: &image::RgbImage, b: &image::RgbImage) -> Option<u8> {
    if a.dimensions() != b.dimensions() {
        return None;
    }
    Some(
        a.as_raw()
            .iter()
            .zip(b.as_raw())
            .map(|(x, y)| x.abs_diff(*y))
            .max()
            .unwrap_or(0),
    )
}

// ---------- R4 ----------

fn r4_png(scratch: &Path, fails: &mut usize) {
    println!("== R4 PNG re-encode ==");
    let px = gradient_rgb(3840, 2160);
    let img = rgb_image(3840, 2160, px);
    let path = scratch.join("big.png");
    img.save(&path).expect("write png");
    let start = Instant::now();
    let loaded = image::open(&path).expect("open png").to_rgb8();
    let rotated = image::imageops::rotate90(&loaded);
    let out_path = scratch.join("big-rot.png");
    rotated.save(&out_path).expect("write rotated");
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    check(fails, ms < 1000.0, "R4 4K PNG budget", format!("decode+rotate+encode {ms:.0} ms (budget 1000)"));
    let back = image::imageops::rotate270(&image::open(&out_path).expect("reopen").to_rgb8());
    check(fails, back == loaded, "R4 lossless roundtrip", "rotate90 file + rotate270 == original pixels".into());
}

// ---------- R5 ----------

fn r5_mtime(scratch: &Path, fails: &mut usize) {
    println!("== R5 mtime restore over atomic rename ==");
    let target = scratch.join("mtime-probe.jpg");
    std::fs::write(&target, synth_jpeg(64, 64, Subsamp::Sub2x2, 80)).expect("write");
    let old = filetime::FileTime::from_unix_time(1_600_000_000, 0);
    filetime::set_file_mtime(&target, old).expect("set old mtime");
    // The app's write path: tmp beside the file, rename over, restore mtime.
    let tmp = scratch.join("mtime-probe.jpg.tmp");
    std::fs::write(&tmp, synth_jpeg(64, 64, Subsamp::Sub2x2, 80)).expect("write tmp");
    std::fs::rename(&tmp, &target).expect("rename");
    filetime::set_file_mtime(&target, old).expect("restore mtime");
    let meta = std::fs::metadata(&target).expect("metadata");
    let now = filetime::FileTime::from_last_modification_time(&meta);
    check(
        fails,
        now == old,
        "R5 mtime",
        format!("restored mtime {} == original {}", now.unix_seconds(), old.unix_seconds()),
    );
}
