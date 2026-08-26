//! blik spike S2 - decode + lazy-load throughput.
//!
//! Answers DESIGN risk behind principle 1 ("open-to-pixels fast") and principle 2 ("riffle, do not
//! click"): how long to decode the first image, is EXIF orientation available, how fast can a folder be
//! scanned, and can a background thread keep decoded neighbors ready so "next" is instant.
//!
//! THROWAWAY. Prints numbers; the owner runs it on real folders and records results in RESULTS.md.
//! Usage: `cargo run --release -- <file-or-dir> [preload_count]`

use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const IMG_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "tiff", "tif", "avif", "qoi",
];

fn is_image(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| IMG_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Walk a directory (staying on one filesystem) collecting image paths; also time the scan.
fn scan_dir(root: &Path) -> (Vec<PathBuf>, Duration) {
    let t = Instant::now();
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .same_file_system(true)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && is_image(e.path()))
        .map(walkdir::DirEntry::into_path)
        .collect();
    files.sort();
    (files, t.elapsed())
}

/// Decode a file to pixels; return (width, height).
fn decode(path: &Path) -> Result<(u32, u32), Box<dyn Error>> {
    let img = image::ImageReader::open(path)?
        .with_guessed_format()?
        .decode()?;
    Ok((img.width(), img.height()))
}

/// Read the EXIF Orientation tag (1..8), if present.
fn read_orientation(path: &Path) -> Option<u32> {
    let file = std::fs::File::open(path).ok()?;
    let mut reader = std::io::BufReader::new(&file);
    let exif = exif::Reader::new().read_from_container(&mut reader).ok()?;
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?
        .value
        .get_uint(0)
}

fn main() -> Result<(), Box<dyn Error>> {
    let arg = std::env::args()
        .nth(1)
        .ok_or("usage: blik-spike-s2 <file-or-dir> [preload_count]")?;
    let preload: usize = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(8);
    let path = PathBuf::from(&arg);

    let files = if path.is_dir() {
        let (v, dur) = scan_dir(&path);
        println!("scan: {} image files in {:.3?}", v.len(), dur);
        v
    } else {
        vec![path.clone()]
    };
    if files.is_empty() {
        return Err("no image files found".into());
    }

    // 1) open-to-pixels: cold decode of the first image.
    let first = &files[0];
    let t = Instant::now();
    let (w, h) = decode(first)?;
    let cold = t.elapsed();
    let ori = read_orientation(first);
    let mp = (w as f64 * h as f64) / 1.0e6;
    let mib = std::fs::metadata(first).map(|m| m.len()).unwrap_or(0) as f64 / (1024.0 * 1024.0);
    println!(
        "open-to-pixels (cold): {:.3?}  {}x{} ({:.1} MP, {:.2} MiB)  exif_orientation={:?}  [{}]",
        cold,
        w,
        h,
        mp,
        mib,
        ori,
        first.display()
    );

    let n = files.len().min(preload.max(1));
    if n < 2 {
        println!("(only one image; skipping prefetch comparison)");
        return Ok(());
    }

    // 2) sequential decode of the first n images (baseline throughput).
    let t = Instant::now();
    let mut ok = 0usize;
    for f in &files[..n] {
        if decode(f).is_ok() {
            ok += 1;
        }
    }
    let seq = t.elapsed();
    println!(
        "sequential decode: {}/{} ok in {:.3?}  (avg {:.3?}/image)",
        ok,
        n,
        seq,
        seq / n as u32
    );

    // 3) background prefetch: a dedicated thread decodes the batch and streams results back, modeling
    //    swayimg's read-ahead thread. Measures wall time to have the whole batch ready off the main
    //    thread. If this is comfortably faster than the user's browse cadence, "next" feels instant.
    let batch: Vec<PathBuf> = files[..n].to_vec();
    let t = Instant::now();
    let (tx, rx) = std::sync::mpsc::channel::<(PathBuf, Option<(u32, u32)>)>();
    let worker = std::thread::spawn(move || {
        for f in batch {
            let dims = decode(&f).ok();
            if tx.send((f, dims)).is_err() {
                break;
            }
        }
    });
    let mut ready = 0usize;
    let mut first_ready: Option<Duration> = None;
    for _ in 0..n {
        if let Ok((_f, dims)) = rx.recv() {
            if dims.is_some() {
                ready += 1;
            }
            if first_ready.is_none() {
                first_ready = Some(t.elapsed());
            }
        }
    }
    worker.join().ok();
    let par = t.elapsed();
    println!(
        "threaded prefetch: {}/{} ready in {:.3?}  (first ready at {:.3?})",
        ready,
        n,
        par,
        first_ready.unwrap_or_default()
    );

    println!("\n--- copy into RESULTS.md ---");
    println!("open-to-pixels cold : {:.3?}   (budget: < 100ms warm, typical JPEG)", cold);
    println!("avg decode / image  : {:.3?}", seq / n as u32);
    println!("prefetch batch ({:>2}) : {:.3?}", n, par);
    println!("exif orientation    : {:?} (1 = normal; 3/6/8 = rotated -> must apply on display)", ori);
    println!("note: decodes frame 0 only; animated-GIF / HEIF / AVIF cost belongs to spike S3.");
    Ok(())
}
