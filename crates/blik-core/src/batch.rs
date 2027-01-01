//! The PRODUCE batch commands (v0.7, D-064, D-069, D-075): `blik shrink`, `blik convert`, `blik strip`
//! and `blik orient` read images and write NEW files into an output folder. Sources are only ever read; an existing file in the output is
//! never replaced (` (n)` names, created with create-new semantics so even a race cannot clobber one).
//! Every image is decoded upright (EXIF orientation applied), so outputs need no orientation tag; the
//! carried EXIF gets Orientation = 1. See DESIGN sec 5 "blik shrink + blik convert".

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::encode::{self, Format, Meta, Settings};
use crate::written::{Now, Written};
use crate::DecodedImage;

/// Built-in `[batch] shrink_size`: the long edge shrink fits into.
pub const DEFAULT_SHRINK_SIZE: u32 = 2048;
/// Built-in `[batch] jpeg_quality`.
pub const DEFAULT_JPEG_QUALITY: u8 = 85;
/// Built-in `[batch] webp_quality` (lossy WebP, D-072).
pub const DEFAULT_WEBP_QUALITY: u8 = 80;
/// Built-in `[batch] avif_quality`.
pub const DEFAULT_AVIF_QUALITY: u8 = 70;
/// Built-in `[batch] avif_speed` (1 slowest/smallest - 10 fastest).
pub const DEFAULT_AVIF_SPEED: u8 = 6;
/// `--max-size` never searches below this quality: under it a photo stops looking like itself.
pub const MIN_BUDGET_QUALITY: u8 = 30;
/// `[batch] jobs = 0` means this many workers at most (each holds a full-size RGBA frame).
const AUTO_JOBS_CAP: usize = 4;

/// What a run does to each image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// Fit inside `size` (never enlarge), or with `fill` centre-crop to that aspect and scale to it.
    Shrink {
        size: (u32, u32),
        fill: Option<(u32, u32)>,
        max_bytes: Option<u64>,
    },
    /// Same pixels, another format (`Job::to` is required).
    Convert,
    /// Metadata removed without decoding ([`crate::strip`]): all but ICC, or only GPS.
    Strip { gps_only: bool },
    /// The EXIF orientation baked into the pixels, the tag reset: JPEG losslessly; a JPEG that cannot
    /// turn losslessly is skipped, or re-encoded at `lossy_quality` (`--allow-lossy`).
    Orient { lossy_quality: Option<u8> },
    /// Smaller files, same pixels (T-038, D-094): JPEG Huffman tables rebuilt by libjpeg-turbo
    /// (`progressive` = progressive coding), PNG recompressed by oxipng at `level` 0-6; every
    /// marker / chunk kept. A result that is not smaller is the source copied as it is.
    Optimize { progressive: bool, level: u8 },
    /// A JPEG into a JPEG XL holding its exact bytes (`cjxl --lossless_jpeg=1`, T-040, D-100), or with
    /// `restore` such a JPEG XL back to the identical JPEG ([`crate::recompress`]).
    Recompress { restore: bool },
}

impl Op {
    pub fn name(&self) -> &'static str {
        match self {
            Op::Shrink { .. } => "shrink",
            Op::Convert => "convert",
            Op::Strip { .. } => "strip",
            Op::Orient { .. } => "orient",
            Op::Optimize { .. } => "optimize",
            Op::Recompress { restore: false } => "recompress",
            Op::Recompress { restore: true } => "restore",
        }
    }
}

/// One run of a produce command.
#[derive(Debug, Clone)]
pub struct Job {
    pub op: Op,
    pub inputs: Vec<PathBuf>,
    pub out: PathBuf,
    pub recursive: bool,
    /// The output format; `None` = shrink's own rule ([`target_format`]).
    pub to: Option<Format>,
    /// `--quality`; `None` = the format's configured default.
    pub quality: Option<u8>,
    pub jpeg_quality: u8,
    pub avif_quality: u8,
    pub webp_quality: u8,
    /// Write WebP lossless (`--lossless`, chooser `W`) instead of lossy.
    pub webp_lossless: bool,
    pub avif_speed: u8,
    /// Carry the source metadata (`[batch] metadata = "all"`), or write none.
    pub metadata: bool,
    /// Write the first frame of an animated input instead of skipping it.
    pub first_frame: bool,
    /// `--srgb` (T-041, D-105): pixels in an embedded ICC profile's colour space are rewritten
    /// as sRGB and the profile is dropped; an untagged picture is already sRGB.
    pub srgb: bool,
    /// Worker threads; 0 = min(cores, 4).
    pub jobs: usize,
}

/// One image to process and the folder its output goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub src: PathBuf,
    pub dest_dir: PathBuf,
    /// The folder the user named that `dest_dir` is or lies below, or the picture's own for one beside it (`export`): a
    /// link between the two came with the pictures or was there before, and is not followed (D-467, D-484).
    pub below: PathBuf,
}

/// Expand the inputs: a file is itself (output flat in `out`), a folder is its images (`recursive`: and
/// its subfolders', mirrored under `out`). A missing input or a folder without images is an error - a
/// typo must not look like "0 written".
pub fn plan(job: &Job) -> Result<Vec<Item>, String> {
    let mut items = Vec::new();
    for input in &job.inputs {
        if input.is_dir() {
            let files = crate::scan::scan_dir_with(input, job.recursive);
            if files.is_empty() {
                return Err(format!("no images in {}", input.display()));
            }
            for f in files {
                let rel = f
                    .parent()
                    .and_then(|p| p.strip_prefix(input).ok())
                    .unwrap_or(Path::new(""));
                items.push(Item {
                    dest_dir: job.out.join(rel),
                    below: job.out.clone(),
                    src: f,
                });
            }
        } else if input.is_file() {
            items.push(Item {
                src: input.clone(),
                dest_dir: job.out.clone(),
                below: job.out.clone(),
            });
        } else {
            return Err(format!("not found: {}", input.display()));
        }
    }
    Ok(items)
}

/// What became of one image.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Written {
        dest: PathBuf,
        bytes_in: u64,
        bytes_out: u64,
        lost: Vec<&'static str>,
        /// Written differently from what was asked (e.g. lossless WebP without libwebp).
        notes: Vec<&'static str>,
    },
    /// Already fit, same format: the source bytes copied unchanged.
    Copied {
        dest: PathBuf,
        bytes: u64,
    },
    SkippedAnimated,
    SkippedVector,
    /// Not written, for the reason given (counted per reason in the summary).
    Skipped(&'static str),
    Failed(String),
}

/// Skip reason: strip has no lossless path for this format.
pub const SKIP_NO_STRIP: &str = "format without a lossless strip";
/// Skip reason: orient cannot turn this format without a lossy re-encode.
pub const SKIP_NO_TURN: &str = "format without a lossless turn";
/// Skip reason: a JPEG whose edges are not MCU-aligned (D-075).
pub const SKIP_UNALIGNED: &str = "JPEG not MCU-aligned, --allow-lossy re-encodes";
/// Note: orient re-encoded an unaligned JPEG (`--allow-lossy`).
pub const NOTE_REENCODED: &str = "re-encoded (not MCU-aligned)";

/// The counts a run prints.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Summary {
    pub written: usize,
    pub copied: usize,
    pub skipped_animated: usize,
    pub skipped_vector: usize,
    /// [`Outcome::Skipped`] per reason.
    pub skipped_other: std::collections::BTreeMap<&'static str, usize>,
    pub failed: usize,
    /// Files whose output lacks some of the source's metadata.
    pub metadata_lost: usize,
    /// The same, per kind of metadata ("ICC" -> 3 files), for the summary line.
    pub lost_kinds: std::collections::BTreeMap<&'static str, usize>,
    /// Notes per kind ([`encode::NOTE_WEBP_LOSSLESS`] -> files).
    pub notes: std::collections::BTreeMap<&'static str, usize>,
    pub bytes_in: u64,
    pub bytes_out: u64,
}

impl Summary {
    fn add(&mut self, outcome: &Outcome) {
        match outcome {
            Outcome::Written {
                bytes_in,
                bytes_out,
                lost,
                notes,
                ..
            } => {
                self.written += 1;
                for note in notes {
                    *self.notes.entry(note).or_default() += 1;
                }
                self.bytes_in += bytes_in;
                self.bytes_out += bytes_out;
                if !lost.is_empty() {
                    self.metadata_lost += 1;
                }
                for kind in lost {
                    *self.lost_kinds.entry(kind).or_default() += 1;
                }
            }
            Outcome::Copied { bytes, .. } => {
                self.copied += 1;
                self.bytes_in += bytes;
                self.bytes_out += bytes;
            }
            Outcome::SkippedAnimated => self.skipped_animated += 1,
            Outcome::SkippedVector => self.skipped_vector += 1,
            Outcome::Skipped(why) => *self.skipped_other.entry(why).or_default() += 1,
            Outcome::Failed(_) => self.failed += 1,
        }
    }

    /// The one-line report, e.g. `shrink: 12 written, 3 copied as-is, 1 skipped (animated 1), 0 failed;
    /// 61.2 MB -> 8.4 MB`.
    pub fn line(&self, op: &str) -> String {
        let mb = |b: u64| b as f64 / 1_000_000.0;
        let other: usize = self.skipped_other.values().sum();
        let mut s = format!(
            "{op}: {} written, {} copied as-is, {} skipped",
            self.written,
            self.copied,
            self.skipped_animated + self.skipped_vector + other
        );
        if self.skipped_animated + self.skipped_vector > 0 {
            s += &format!(
                " (animated {}, vector {})",
                self.skipped_animated, self.skipped_vector
            );
        }
        if other > 0 {
            let why: Vec<String> = self
                .skipped_other
                .iter()
                .map(|(k, n)| format!("{k} {n}"))
                .collect();
            s += &format!(" ({})", why.join(", "));
        }
        s += &format!(
            ", {} failed; {:.1} MB -> {:.1} MB",
            self.failed,
            mb(self.bytes_in),
            mb(self.bytes_out)
        );
        if !self.lost_kinds.is_empty() {
            let kinds: Vec<String> = self
                .lost_kinds
                .iter()
                .map(|(k, n)| format!("{k} {n}"))
                .collect();
            s += &format!(
                "; not carried: {} (the target format cannot hold it; -v lists the files)",
                kinds.join(", ")
            );
        }
        for (note, n) in &self.notes {
            s += &format!("; {note}: {n}");
        }
        s
    }
}

/// Run `items` on `job.jobs` workers. `report` is called once per item as it finishes (from a worker
/// thread) - the CLI prints failures and lost metadata through it.
pub fn run(job: &Job, items: &[Item], report: &(dyn Fn(&Item, &Outcome) + Sync)) -> Summary {
    run_until(&AtomicBool::new(false), job, items, report)
}

/// [`run`], until `stop`: no image is begun after that, and those under way are finished, so no cut file stays.
pub fn run_until(
    stop: &AtomicBool,
    job: &Job,
    items: &[Item],
    report: &(dyn Fn(&Item, &Outcome) + Sync),
) -> Summary {
    let workers = match job.jobs {
        0 => std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(AUTO_JOBS_CAP),
        n => n,
    }
    .clamp(1, items.len().max(1));
    let next = AtomicUsize::new(0);
    let summary = Mutex::new(Summary::default());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(i).filter(|_| !stop.load(Ordering::Relaxed)) else {
                    break;
                };
                let outcome = process(job, item);
                report(item, &outcome);
                summary
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .add(&outcome);
            });
        }
    });
    summary.into_inner().unwrap_or_else(|p| p.into_inner())
}

/// The format shrink writes when no `--to` is given: JPEG stays JPEG, PNG stays PNG, anything else
/// becomes JPEG - or PNG when it has transparency JPEG would lose.
pub fn target_format(source: Option<Format>, has_alpha: bool) -> Format {
    match source {
        Some(Format::Jpeg) => Format::Jpeg,
        Some(Format::Png) => Format::Png,
        _ if has_alpha => Format::Png,
        _ => Format::Jpeg,
    }
}

/// The format of a source by its magic bytes (only the four blik writes matter here).
fn sniff(bytes: &[u8]) -> Option<Format> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Format::Jpeg)
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(Format::Png)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(Format::Webp)
    } else if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" && &bytes[8..12] == b"avif" {
        Some(Format::Avif)
    } else {
        None
    }
}

/// Process one image: decode, size, encode, write. Never touches `item.src` beyond reading it.
pub fn process(job: &Job, item: &Item) -> Outcome {
    // An encoder or decoder panic fails this image, not the whole run (T-030 audit F1: a panic in a
    // scoped worker thread ended the CLI with every other image unprocessed).
    match crate::decode::guarded(|| Ok(process_inner(job, item))) {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => Outcome::Failed(e),
        Err(crashed) => Outcome::Failed(crashed.to_string()),
    }
}

impl Item {
    fn no_link(&self) -> Result<(), String> {
        crate::os::no_link(&self.below, &self.dest_dir)
    }

    /// [`write_new`] into this one's folder. The first look at it was before the decode, which may take a minute: it is
    /// looked at again (T-581).
    fn put(
        &self,
        name: &OsStr,
        bytes: &[u8],
        from: &[impl AsRef<Path>],
    ) -> Result<PathBuf, String> {
        write_new(&self.below, &self.dest_dir, name, bytes, from)
    }
}

fn process_inner(job: &Job, item: &Item) -> Result<Outcome, String> {
    item.no_link()?;
    let bytes =
        crate::os::read_file(&item.src).map_err(|e| format!("read {}: {e}", item.src.display()))?;
    match job.op {
        Op::Strip { gps_only } => return strip_one(item, &bytes, gps_only),
        Op::Orient { lossy_quality } => return orient_one(job, item, &bytes, lossy_quality),
        Op::Optimize { progressive, level } => {
            return optimize_one(item, &bytes, progressive, level)
        }
        Op::Recompress { restore } => return recompress_one(item, &bytes, restore),
        Op::Shrink { .. } | Op::Convert => {}
    }
    let ext = item
        .src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    if crate::decode::is_vector(ext.as_deref(), &bytes) {
        return Ok(Outcome::SkippedVector);
    }
    // a second frame says that it is an animation; only what stays one needs the rest
    let keeps_moving = matches!(job.op, Op::Convert) && job.to == Some(Format::Webp);
    let most = if keeps_moving { usize::MAX } else { 2 };
    let frames = crate::decode::decode_up_to(ext.as_deref(), &bytes, most)
        .map_err(|e| format!("decode {}: {e}", item.src.display()))?;
    // --srgb needs the profile even when no metadata is carried
    let profile = if job.srgb {
        Meta::read(&bytes).icc
    } else {
        None
    };
    if profile.is_some() && frames.frames.len() > 1 && !job.first_frame {
        return Err("--srgb: converting an animation's profile is not supported".into());
    }
    if frames.frames.len() > 1 && !job.first_frame {
        // convert --to webp keeps the animation (T-043, D-098); everything else needs a still.
        if keeps_moving {
            return animated_webp(job, item, &bytes, &frames);
        }
        return Ok(Outcome::SkippedAnimated);
    }
    let mut img = frames
        .frames
        .into_iter()
        .next()
        .map(|f| f.image)
        .ok_or_else(|| format!("decode {}: no frame", item.src.display()))?;
    if let Some(icc) = &profile {
        crate::srgb::to_srgb(&mut img, icc).map_err(|e| format!("--srgb: {e}"))?;
    }
    let source = sniff(&bytes);
    let has_alpha = img.rgba.as_chunks::<4>().0.iter().any(|p| p[3] != 255);
    let format = match (job.op, job.to) {
        (_, Some(f)) => f,
        (Op::Shrink { .. }, None) => target_format(source, has_alpha),
        (Op::Convert, None) => return Err("convert needs a target format (--to)".into()),
        (
            Op::Strip { .. } | Op::Orient { .. } | Op::Optimize { .. } | Op::Recompress { .. },
            None,
        ) => {
            unreachable!("handled before decoding")
        }
    };

    let (fill, size, max_bytes) = match job.op {
        Op::Shrink {
            size,
            fill,
            max_bytes,
        } => (fill, Some(size), max_bytes),
        Op::Convert
        | Op::Strip { .. }
        | Op::Orient { .. }
        | Op::Optimize { .. }
        | Op::Recompress { .. } => (None, None, None),
    };
    let (img, cropped) = match fill {
        Some((fw, fh)) => crop_to_aspect(&img, fw, fh),
        None => (img, false),
    };
    let (nw, nh) = match (fill, size) {
        (Some((fw, fh)), _) if img.width >= fw && img.height >= fh => (fw, fh),
        (Some(_), _) => (img.width, img.height),
        (None, Some((w, h))) => crate::fit_dims(img.width, img.height, w, h),
        (None, None) => (img.width, img.height),
    };

    // Already right: same format, same size, upright, metadata wanted, under the budget -> the
    // original bytes, untouched by any encoder.
    let upright = crate::exif::read_orientation_bytes(&bytes).unwrap_or(1) == 1;
    let unchanged = !cropped && (nw, nh) == (img.width, img.height);
    if matches!(job.op, Op::Shrink { .. })
        && profile.is_none()
        && unchanged
        && source == Some(format)
        && upright
        && job.metadata
        && max_bytes.is_none_or(|m| bytes.len() as u64 <= m)
    {
        let dest = item.put(&output_name(&item.src, format), &bytes, &[&item.src])?;
        return Ok(Outcome::Copied {
            dest,
            bytes: bytes.len() as u64,
        });
    }

    let img = crate::scale_for_output(&img, nw, nh);
    let meta = job.metadata.then(|| {
        let mut m = Meta::read(&bytes);
        if profile.is_some() {
            m.icc = None;
            m.jpeg_segments = m
                .jpeg_segments
                .map(|s| crate::jpeg_meta::without_icc(&s))
                .filter(|s| !s.is_empty());
        }
        m
    });
    let base_quality = job.quality.unwrap_or(match format {
        Format::Avif => job.avif_quality,
        Format::Webp => job.webp_quality,
        _ => job.jpeg_quality,
    });
    let settings = Settings {
        quality: base_quality,
        avif_speed: job.avif_speed,
        webp_lossless: job.webp_lossless,
    };
    let encoded = match max_bytes {
        None => encode::encode(&img, format, settings, meta.as_ref())?,
        Some(budget) => fit_budget(&img, format, settings, meta.as_ref(), budget)?,
    };
    let dest = item.put(
        &output_name(&item.src, format),
        &encoded.bytes,
        &[&item.src],
    )?;
    let mut notes = encoded.notes;
    if profile.is_some() {
        notes.push(NOTE_SRGB);
    }
    Ok(Outcome::Written {
        dest,
        bytes_in: bytes.len() as u64,
        bytes_out: encoded.bytes.len() as u64,
        lost: encoded.lost,
        notes,
    })
}

/// The source's own file name: strip and orient keep the format, so the name stays as it was.
fn same_name(src: &Path) -> &OsStr {
    src.file_name().unwrap_or(OsStr::new("image"))
}

/// Note: the picture's ICC profile was converted to sRGB (`--srgb`).
pub const NOTE_SRGB: &str = "converted to sRGB";

/// Skip reason: an animation to WebP without libwebp's animation encoder in the build.
pub const SKIP_ANIM_NEEDS_LIBWEBP: &str = "animated WebP needs the libwebp feature";
/// Note: the output kept every frame and its delay.
pub const NOTE_ANIMATED: &str = "animated (all frames kept)";

/// `convert --to webp` of an animated GIF / WebP: every frame with its delay, looping forever,
/// lossy at the WebP quality or `--lossless` (T-043, D-098). Metadata does not travel (counted).
fn animated_webp(
    job: &Job,
    item: &Item,
    bytes: &[u8],
    frames: &crate::Frames,
) -> Result<Outcome, String> {
    if !crate::webp::LOSSY {
        return Ok(Outcome::Skipped(SKIP_ANIM_NEEDS_LIBWEBP));
    }
    let first = &frames.frames[0].image;
    let list: Vec<(&[u8], u32)> = frames
        .frames
        .iter()
        .map(|f| (f.image.rgba.as_slice(), u32::from(f.delay_ms)))
        .collect();
    let out = encode_animation(&list, first.width, first.height, job)?;
    let mut lost = Vec::new();
    if job.metadata {
        let meta = Meta::read(bytes);
        for (has, name) in [
            (meta.exif.is_some(), "EXIF"),
            (meta.icc.is_some(), "ICC"),
            (meta.xmp.is_some(), "XMP"),
        ] {
            if has {
                lost.push(name);
            }
        }
    }
    let dest = item.put(&output_name(&item.src, Format::Webp), &out, &[&item.src])?;
    Ok(Outcome::Written {
        dest,
        bytes_in: bytes.len() as u64,
        bytes_out: out.len() as u64,
        lost,
        notes: vec![NOTE_ANIMATED],
    })
}

#[cfg(feature = "libwebp")]
fn encode_animation(frames: &[(&[u8], u32)], w: u32, h: u32, job: &Job) -> Result<Vec<u8>, String> {
    let quality = job.quality.unwrap_or(job.webp_quality);
    crate::webp::anim::encode(frames, w, h, quality, job.webp_lossless)
}

#[cfg(not(feature = "libwebp"))]
fn encode_animation(_: &[(&[u8], u32)], _: u32, _: u32, _: &Job) -> Result<Vec<u8>, String> {
    Err(SKIP_ANIM_NEEDS_LIBWEBP.into())
}

/// Skip reason: optimize has no lossless path for this format.
pub const SKIP_NO_OPTIMIZE: &str = "format without a lossless optimize";
/// Skip reason: the JPEG / PNG optimizer is not in this build.
pub const SKIP_OPTIMIZE_NOT_BUILT: &str = "optimizer not compiled in";

/// Whether this build squeezes PNGs (the `png-squeeze` feature, D-094).
pub const PNG_SQUEEZE: bool = cfg!(feature = "png-squeeze");

/// The threads oxipng tries filters on.
#[cfg(feature = "png-squeeze")]
fn rayon_width() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// A PNG's rows unpacked: its size times the bits its header gives a pixel.
#[cfg(feature = "png-squeeze")]
fn png_bytes(png: &[u8], w: u32, h: u32) -> u64 {
    let (depth, colour) = (png.get(24).copied(), png.get(25).copied());
    let samples = match colour {
        Some(0 | 3) => 1,
        Some(4) => 2,
        Some(2) => 3,
        _ => 4,
    };
    let bits = u64::from(w).saturating_mul(samples * u64::from(depth.unwrap_or(16)));
    bits.div_ceil(8).saturating_mul(u64::from(h))
}

#[cfg(feature = "png-squeeze")]
fn squeeze_png(bytes: &[u8], level: u8) -> Result<Option<Vec<u8>>, String> {
    // Options::from_preset keeps every chunk (strip = None) and checks nothing is lost.
    let mut options = oxipng::Options::from_preset(level.min(6));
    let max_mb = crate::decode::max_mb();
    // T-566: oxipng keeps the picture as read, as reduced and once for every filter it tries at a time, each with
    // the size the header claims
    if let Some((w, h)) = crate::decode::header_size(bytes) {
        let copies = 2 + options.filters.len().min(rayon_width()) as u64;
        let need = png_bytes(bytes, w, h).saturating_mul(copies);
        crate::decode::check_need((w, h), need, max_mb).map_err(|e| e.to_string())?;
    }
    options.max_decompressed_size = Some(max_mb.saturating_mul(1024 * 1024));
    oxipng::optimize_from_memory(bytes, &options)
        .map(Some)
        .map_err(|e| format!("oxipng: {e}"))
}

#[cfg(not(feature = "png-squeeze"))]
fn squeeze_png(_: &[u8], _: u8) -> Result<Option<Vec<u8>>, String> {
    Ok(None)
}

/// `blik optimize`: the same pixels in fewer bytes, under the source's own name; never larger.
fn optimize_one(
    item: &Item,
    bytes: &[u8],
    progressive: bool,
    level: u8,
) -> Result<Outcome, String> {
    let smaller = match sniff(bytes) {
        Some(Format::Jpeg) => crate::edit::optimize_jpeg(bytes, progressive)?,
        Some(Format::Png) => squeeze_png(bytes, level)?,
        _ => return Ok(Outcome::Skipped(SKIP_NO_OPTIMIZE)),
    };
    let Some(out) = smaller else {
        return Ok(Outcome::Skipped(SKIP_OPTIMIZE_NOT_BUILT));
    };
    if out.len() >= bytes.len() {
        let dest = item.put(same_name(&item.src), bytes, &[&item.src])?;
        return Ok(Outcome::Copied {
            dest,
            bytes: bytes.len() as u64,
        });
    }
    let dest = item.put(same_name(&item.src), &out, &[&item.src])?;
    Ok(Outcome::Written {
        dest,
        bytes_in: bytes.len() as u64,
        bytes_out: out.len() as u64,
        lost: Vec::new(),
        notes: Vec::new(),
    })
}

/// Skip reason: recompress takes JPEGs only.
pub const SKIP_NOT_JPEG: &str = "not a JPEG";
/// Skip reason: restore takes JPEG XL only.
pub const SKIP_NOT_JXL: &str = "not a JPEG XL";
/// Skip reason: a JPEG XL of pixels has no original JPEG to give back.
pub const SKIP_NO_JPEG_DATA: &str = "JPEG XL without a stored JPEG";

/// `blik recompress`: JPEG -> `<stem>.jxl`, or with `restore` JPEG XL -> `<stem>.jpg`.
fn recompress_one(item: &Item, bytes: &[u8], restore: bool) -> Result<Outcome, String> {
    let (out, ext) = if restore {
        if !crate::decode::looks_like_jxl(bytes) {
            return Ok(Outcome::Skipped(SKIP_NOT_JXL));
        }
        match crate::recompress::restore_jpeg(bytes)? {
            Some(jpeg) => (jpeg, "jpg"),
            None => return Ok(Outcome::Skipped(SKIP_NO_JPEG_DATA)),
        }
    } else {
        if sniff(bytes) != Some(Format::Jpeg) {
            return Ok(Outcome::Skipped(SKIP_NOT_JPEG));
        }
        (crate::recompress::to_jxl(&item.src, bytes)?, "jxl")
    };
    let mut name = item
        .src
        .file_stem()
        .unwrap_or(OsStr::new("image"))
        .to_os_string();
    name.push(".");
    name.push(ext);
    let dest = item.put(&name, &out, &[&item.src])?;
    Ok(Outcome::Written {
        dest,
        bytes_in: bytes.len() as u64,
        bytes_out: out.len() as u64,
        lost: Vec::new(),
        notes: Vec::new(),
    })
}

/// `blik strip`: filter the bytes, write them under the source's own name.
fn strip_one(item: &Item, bytes: &[u8], gps_only: bool) -> Result<Outcome, String> {
    let Some(stripped) = crate::strip::strip(bytes, gps_only)? else {
        return Ok(Outcome::Skipped(SKIP_NO_STRIP));
    };
    let dest = item.put(same_name(&item.src), &stripped.bytes, &[&item.src])?;
    Ok(Outcome::Written {
        dest,
        bytes_in: bytes.len() as u64,
        bytes_out: stripped.bytes.len() as u64,
        lost: Vec::new(),
        notes: stripped.notes,
    })
}

/// `blik orient`: an upright file is copied as it is; a JPEG turns losslessly (or is skipped / re-encoded
/// when unaligned); a PNG is decoded upright and written as PNG again (lossless by nature, EXIF + ICC
/// carried, Orientation reset); other formats would need a lossy re-encode and are skipped.
fn orient_one(
    job: &Job,
    item: &Item,
    bytes: &[u8],
    lossy_quality: Option<u8>,
) -> Result<Outcome, String> {
    let orientation = crate::exif::read_orientation_bytes(bytes).unwrap_or(1);
    let copy = |bytes: &[u8]| -> Result<Outcome, String> {
        let dest = item.put(same_name(&item.src), bytes, &[&item.src])?;
        Ok(Outcome::Copied {
            dest,
            bytes: bytes.len() as u64,
        })
    };
    if !(2..=8).contains(&orientation) {
        return copy(bytes);
    }
    let (out, notes, lost) = match sniff(bytes) {
        Some(Format::Jpeg) => match crate::edit::upright_jpeg(bytes, lossy_quality)? {
            crate::edit::Upright::Already => return copy(bytes),
            crate::edit::Upright::Unaligned => return Ok(Outcome::Skipped(SKIP_UNALIGNED)),
            crate::edit::Upright::Lossless(out) => (out, Vec::new(), Vec::new()),
            crate::edit::Upright::Reencoded(out) => (out, vec![NOTE_REENCODED], Vec::new()),
        },
        Some(Format::Png) => {
            let frames = crate::decode::decode_up_to(Some("png"), bytes, 2)
                .map_err(|e| format!("decode {}: {e}", item.src.display()))?;
            if frames.frames.len() > 1 && !job.first_frame {
                return Ok(Outcome::SkippedAnimated);
            }
            let img = frames
                .frames
                .into_iter()
                .next()
                .map(|f| f.image)
                .ok_or_else(|| format!("decode {}: no frame", item.src.display()))?;
            let settings = Settings {
                quality: job.jpeg_quality,
                avif_speed: job.avif_speed,
                webp_lossless: true,
            };
            let mut encoded =
                encode::encode(&img, Format::Png, settings, Some(&Meta::read(bytes)))?;
            if crate::strip::png_has_text(bytes) {
                encoded.lost.push("PNG text");
            }
            (encoded.bytes, encoded.notes, encoded.lost)
        }
        _ => return Ok(Outcome::Skipped(SKIP_NO_TURN)),
    };
    let dest = item.put(same_name(&item.src), &out, &[&item.src])?;
    Ok(Outcome::Written {
        dest,
        bytes_in: bytes.len() as u64,
        bytes_out: out.len() as u64,
        lost,
        notes,
    })
}

/// Encode at the highest quality in [`MIN_BUDGET_QUALITY`, settings.quality] that fits `budget` bytes
/// (binary search: at most 7 encodes). Still too big at the floor = an error, nothing written.
fn fit_budget(
    img: &DecodedImage,
    format: Format,
    settings: Settings,
    meta: Option<&Meta>,
    budget: u64,
) -> Result<encode::Encoded, String> {
    let at = |q: u8| {
        encode::encode(
            img,
            format,
            Settings {
                quality: q,
                ..settings
            },
            meta,
        )
    };
    let top = at(settings.quality)?;
    if top.bytes.len() as u64 <= budget {
        return Ok(top);
    }
    if !format.has_quality(settings.webp_lossless) {
        return Err(format!(
            "{} bytes is over --max-size {budget}, and lossless {} has no quality to lower (use --to jpeg, avif or lossy webp)",
            top.bytes.len(),
            format.ext()
        ));
    }
    let floor = MIN_BUDGET_QUALITY.min(settings.quality);
    let low = at(floor)?;
    if low.bytes.len() as u64 > budget {
        return Err(format!(
            "over --max-size {budget}: {} bytes even at quality {floor} - not written (lower --size)",
            low.bytes.len()
        ));
    }
    // Invariant: `best` fits at quality `lo`; quality `hi` does not.
    let (mut lo, mut hi, mut best) = (floor, settings.quality, low);
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        let e = at(mid)?;
        if e.bytes.len() as u64 <= budget {
            lo = mid;
            best = e;
        } else {
            hi = mid;
        }
    }
    Ok(best)
}

/// Centre-crop `img` to the aspect `w:h`. Returns the image and whether anything was cut.
fn crop_to_aspect(img: &DecodedImage, w: u32, h: u32) -> (DecodedImage, bool) {
    if w == 0 || h == 0 || img.width == 0 || img.height == 0 {
        return (img.clone(), false);
    }
    // Widest crop with w:h that fits: compare img.w/img.h against w/h without floats.
    let (cw, ch) = if img.width as u64 * h as u64 > img.height as u64 * w as u64 {
        (
            ((img.height as u64 * w as u64) / h as u64).max(1) as u32,
            img.height,
        )
    } else {
        (
            img.width,
            ((img.width as u64 * h as u64) / w as u64).max(1) as u32,
        )
    };
    if (cw, ch) == (img.width, img.height) {
        return (img.clone(), false);
    }
    let (x0, y0) = ((img.width - cw) / 2, (img.height - ch) / 2);
    let row = img.width as usize * 4;
    let mut rgba = Vec::with_capacity(cw as usize * ch as usize * 4);
    for y in y0..y0 + ch {
        let start = y as usize * row + x0 as usize * 4;
        rgba.extend_from_slice(&img.rgba[start..start + cw as usize * 4]);
    }
    (
        DecodedImage {
            width: cw,
            height: ch,
            rgba,
        },
        true,
    )
}

/// The output file name: the source stem with the format's extension; a JPEG source written as JPEG
/// keeps its own spelling (`.JPG`, `.jpeg`).
fn output_name(src: &Path, format: Format) -> std::ffi::OsString {
    let stem = src.file_stem().unwrap_or(OsStr::new("image"));
    let own = src.extension().and_then(|e| e.to_str());
    let ext = match own {
        Some(e) if e.parse::<Format>() == Ok(format) => e,
        _ => format.ext(),
    };
    let mut name = stem.to_os_string();
    name.push(".");
    name.push(ext);
    name
}

/// Write `bytes` to a NEW file in `dir`, made below `below` when missing ([`crate::os::make_below`]), named `name`, or `name (n)` when taken, with the rights of the
/// files `from` it was made of.
pub fn write_new(
    below: &Path,
    dir: &Path,
    name: &OsStr,
    bytes: &[u8],
    from: &[impl AsRef<Path>],
) -> Result<PathBuf, String> {
    crate::os::make_below(below, dir)?;
    crate::fileops::write_new_retrying(dir, name, bytes, from)
}

// ---- GUI exports (v0.7 slice 2, D-070): alt+s / alt+x write copies into an export folder ----

/// The folder a GUI export of an image in `image_dir` goes to. `setting` is `[batch] export_dir`:
/// empty = `<image_dir>/export`; a relative path = under `image_dir`; `~/...` = under the home folder; an
/// absolute path = as given.
pub fn export_dir(image_dir: &Path, setting: &str) -> PathBuf {
    export_place(image_dir, setting, crate::os::home()).0
}

/// [`export_dir`], and whether it is one beside the picture ([`Item::below`]).
fn export_place(image_dir: &Path, setting: &str, home: Option<PathBuf>) -> (PathBuf, bool) {
    let setting = setting.trim();
    if setting.is_empty() {
        return (image_dir.join("export"), true);
    }
    if let Some(dir) = crate::os::below_home(setting, home) {
        return (dir, false);
    }
    let p = Path::new(setting);
    (image_dir.join(p), !p.is_absolute())
}

/// A GUI export job from the `[batch]` config: `to` = the chooser's pick (convert) or `None` (shrink).
pub fn gui_job(
    op: Op,
    to: Option<Format>,
    webp_lossless: bool,
    cfg: &crate::config::BatchConfig,
) -> Job {
    Job {
        op,
        inputs: Vec::new(),
        out: PathBuf::new(),
        recursive: false,
        to,
        quality: None,
        jpeg_quality: cfg.jpeg_quality,
        avif_quality: cfg.avif_quality,
        webp_quality: cfg.webp_quality,
        webp_lossless,
        avif_speed: cfg.avif_speed,
        metadata: cfg.metadata,
        first_frame: false,
        srgb: false,
        jobs: cfg.jobs,
    }
}

/// The CLI's fix verbs as the GUI runs them on the marked files (T-337), at the CLI's defaults:
/// optimize at level 2 without progressive coding, strip all but the ICC profile, orient losslessly
/// only (an unaligned JPEG is skipped), recompress a JPEG into a JPEG XL.
pub fn gui_fix_op(name: &str) -> Option<Op> {
    match name {
        "optimize" => Some(Op::Optimize {
            progressive: false,
            level: 2,
        }),
        "strip" => Some(Op::Strip { gps_only: false }),
        "orient" => Some(Op::Orient {
            lossy_quality: None,
        }),
        "recompress" => Some(Op::Recompress { restore: false }),
        _ => None,
    }
}

/// The line on the plate before a GUI fix verb runs (T-337): what it makes, how many files, where
/// the copies go and that u deletes them; Enter runs it.
pub fn confirm_line(op: &Op, files: usize, dest: &str) -> String {
    let what = match op {
        Op::Optimize { .. } => "optimized copies (lossless)",
        Op::Strip { .. } => "copies without metadata (the ICC profile kept)",
        Op::Orient { .. } => {
            "copies with EXIF rotation applied (lossless; an unaligned JPEG skipped)"
        }
        Op::Recompress { .. } => "JPEG XL copies holding each JPEG's exact bytes",
        Op::Shrink { .. } | Op::Convert => "copies",
    };
    format!(
        "export {files} file{}: {what}, into {dest}  (u deletes the copies)  Enter runs, Esc cancels",
        if files == 1 { "" } else { "s" }
    )
}

/// The items of a GUI export: each image's output goes to its own [`export_dir`].
pub fn gui_items(paths: &[PathBuf], export_setting: &str) -> Vec<Item> {
    paths
        .iter()
        .map(|p| {
            let dir = p.parent().unwrap_or(Path::new("."));
            let (dest_dir, beside) = export_place(dir, export_setting, crate::os::home());
            Item {
                src: p.clone(),
                below: if beside { dir.into() } else { dest_dir.clone() },
                dest_dir,
            }
        })
        .collect()
}

/// A finished GUI export, as the undo history keeps it: the files it made and what to run again on redo.
#[derive(Debug, Clone)]
pub struct Export {
    pub made: Vec<Written>,
    pub job: Job,
    pub items: Vec<Item>,
}

/// Undo an export: delete each file it made that nobody touched since ([`Written::now`]); a file
/// changed since is KEPT and named - it may be someone's work now. Returns the status line and the
/// files kept (an already-deleted file counts as undone).
pub fn undo_export(made: &[Written]) -> (String, Vec<PathBuf>) {
    let mut removed = 0;
    let mut kept = Vec::new();
    let mut error = None;
    for file in made {
        let path = file.path();
        let left = match file.now() {
            _ if !crate::fileops::occupied(path) => Ok(()),
            Now::AsWritten => crate::fileops::permanent_delete(path),
            Now::Changed => Err("changed since the export".to_string()),
            Now::Unknown(why) => Err(format!("it may have changed since the export: {why}")),
        };
        match left {
            Ok(()) => removed += 1,
            Err(why) => {
                error.get_or_insert(why);
                kept.push(path.to_path_buf());
            }
        }
    }
    let mut msg = format!("undo: removed {removed} of {} exported files", made.len());
    if let Some(first) = kept.first() {
        let why = error.unwrap_or_default();
        msg += &format!(
            "; kept {} ({why}: {})",
            kept.len(),
            first.file_name().unwrap_or_default().to_string_lossy()
        );
    }
    (msg, kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// auditer aa50e0d8 (T-566): a PNG's claimed size is asked before oxipng makes room for it.
    #[cfg(feature = "png-squeeze")]
    #[test]
    fn a_png_that_claims_too_much_is_not_squeezed() {
        let mut png = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13];
        png.extend(b"IHDR");
        png.extend(40_000u32.to_be_bytes());
        png.extend(40_000u32.to_be_bytes());
        png.extend([16, 6, 0, 0, 0]);
        assert_eq!(png_bytes(&png, 40_000, 40_000), 12_800_000_000);
        png[24] = 1;
        png[25] = 0;
        assert_eq!(png_bytes(&png, 9, 2), 4);
    }

    fn scratch(name: &str) -> crate::testutil::Scratch {
        crate::testutil::Scratch::new("batch", name)
    }

    fn photo(w: u32, h: u32) -> DecodedImage {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                // structure, so JPEG sizes respond to quality
                let v = ((x * 7 + y * 13) ^ (x * y / 5)) as u8;
                rgba.extend_from_slice(&[v, (x * 255 / w) as u8, (y * 255 / h) as u8, 255]);
            }
        }
        DecodedImage {
            width: w,
            height: h,
            rgba,
        }
    }

    fn settings() -> Settings {
        Settings {
            quality: 90,
            avif_speed: 10,
            webp_lossless: false,
        }
    }

    /// A JPEG file with an EXIF block (orientation `o`, camera make "TestCam").
    fn jpeg_file(dir: &Path, name: &str, w: u32, h: u32, o: u16) -> PathBuf {
        let tiff = exif_tiff(o);
        let meta = Meta {
            exif: Some(tiff),
            icc: Some(vec![9u8; 300]),
            xmp: None,
            jpeg_segments: None,
            other: false,
        };
        let mut bytes = encode::encode(&photo(w, h), Format::Jpeg, settings(), Some(&meta))
            .unwrap()
            .bytes;
        // encode() resets Orientation to 1 (its outputs are upright); a fixture needs the real tag back
        crate::jpeg_meta::patch_exif_orientation(&mut bytes, o).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    /// TIFF with IFD0 = Orientation (SHORT) + Make (ASCII "TestCam").
    fn exif_tiff(o: u16) -> Vec<u8> {
        let mut t = b"II\x2a\x00\x08\x00\x00\x00".to_vec();
        t.extend_from_slice(&2u16.to_le_bytes());
        // Make: tag 0x010F, ASCII, 8 bytes at offset 38
        t.extend_from_slice(&0x010Fu16.to_le_bytes());
        t.extend_from_slice(&2u16.to_le_bytes());
        t.extend_from_slice(&8u32.to_le_bytes());
        t.extend_from_slice(&38u32.to_le_bytes());
        t.extend_from_slice(&0x0112u16.to_le_bytes());
        t.extend_from_slice(&3u16.to_le_bytes());
        t.extend_from_slice(&1u32.to_le_bytes());
        t.extend_from_slice(&o.to_le_bytes());
        t.extend_from_slice(&[0, 0]);
        t.extend_from_slice(&0u32.to_le_bytes());
        t.extend_from_slice(b"TestCam\0");
        t
    }

    fn job(op: Op, inputs: Vec<PathBuf>, out: &Path) -> Job {
        Job {
            op,
            inputs,
            out: out.to_path_buf(),
            recursive: false,
            to: None,
            quality: None,
            jpeg_quality: DEFAULT_JPEG_QUALITY,
            avif_quality: DEFAULT_AVIF_QUALITY,
            webp_quality: DEFAULT_WEBP_QUALITY,
            webp_lossless: false,
            avif_speed: 10,
            metadata: true,
            first_frame: false,
            srgb: false,
            jobs: 2,
        }
    }

    fn shrink(size: u32) -> Op {
        Op::Shrink {
            size: (size, size),
            fill: None,
            max_bytes: None,
        }
    }

    fn run_all(job: &Job) -> (Summary, Vec<Outcome>) {
        let items = plan(job).unwrap();
        let outcomes = Mutex::new(Vec::new());
        let s = run(job, &items, &|_, o| {
            outcomes.lock().unwrap().push(match o {
                Outcome::Written { dest, .. } => Outcome::Copied {
                    dest: dest.clone(),
                    bytes: 0,
                },
                Outcome::Copied { dest, .. } => Outcome::Copied {
                    dest: dest.clone(),
                    bytes: 1,
                },
                Outcome::Failed(e) => Outcome::Failed(e.clone()),
                Outcome::SkippedAnimated => Outcome::SkippedAnimated,
                Outcome::SkippedVector => Outcome::SkippedVector,
                Outcome::Skipped(why) => Outcome::Skipped(why),
            })
        });
        (s, outcomes.into_inner().unwrap())
    }

    fn dims(p: &Path) -> (u32, u32) {
        image::image_dimensions(p).unwrap()
    }

    fn only_file(dir: &Path) -> PathBuf {
        let mut v: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.is_file())
            .collect();
        assert_eq!(v.len(), 1, "{v:?}");
        v.pop().unwrap()
    }

    #[test]
    fn shrink_fits_the_long_edge_and_keeps_exif_and_icc() {
        let d = scratch("fit");
        let src = jpeg_file(&d, "a.jpg", 400, 300, 1);
        let out = d.join("out");
        let (s, _) = run_all(&job(shrink(200), vec![src], &out));
        assert_eq!((s.written, s.failed, s.metadata_lost), (1, 0, 0), "{s:?}");
        let o = only_file(&out);
        assert_eq!(o.file_name().unwrap(), "a.jpg");
        assert_eq!(dims(&o), (200, 150));
        let bytes = std::fs::read(&o).unwrap();
        assert!(bytes.windows(7).any(|w| w == b"TestCam"), "EXIF Make kept");
        assert_eq!(crate::jpeg_meta::icc(&bytes), Some(vec![9u8; 300]));
    }

    #[test]
    fn rotated_source_comes_out_upright_with_orientation_1() {
        let d = scratch("orient");
        // stored 400x300 landscape, EXIF 6 = shown rotated 90 CW -> 300x400 portrait
        let src = jpeg_file(&d, "r.jpg", 400, 300, 6);
        let out = d.join("out");
        run_all(&job(shrink(200), vec![src], &out));
        let o = only_file(&out);
        assert_eq!(dims(&o), (150, 200));
        assert_eq!(
            crate::exif::read_orientation_bytes(&std::fs::read(&o).unwrap()),
            Some(1)
        );
    }

    #[test]
    fn already_small_same_format_is_copied_byte_for_byte_never_enlarged() {
        let d = scratch("copy");
        let src = jpeg_file(&d, "s.JPG", 120, 80, 1);
        let out = d.join("out");
        let (s, _) = run_all(&job(shrink(2048), vec![src.clone()], &out));
        assert_eq!((s.copied, s.written), (1, 0));
        let o = only_file(&out);
        assert_eq!(
            o.file_name().unwrap(),
            "s.JPG",
            "own extension spelling kept"
        );
        assert_eq!(std::fs::read(&o).unwrap(), std::fs::read(&src).unwrap());
        // same size, other format: re-encoded, still not enlarged
        let mut j = job(shrink(2048), vec![src], &d.join("out2"));
        j.to = Some(Format::Png);
        run_all(&j);
        assert_eq!(dims(&only_file(&d.join("out2"))), (120, 80));
    }

    #[test]
    fn sources_are_untouched_and_existing_outputs_never_replaced() {
        let d = scratch("safe");
        let src = jpeg_file(&d, "x.jpg", 300, 300, 1);
        let before = std::fs::read(&src).unwrap();
        let out = d.join("out");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("x.jpg"), b"precious").unwrap();
        let (s, _) = run_all(&job(shrink(100), vec![src.clone()], &out));
        assert_eq!(s.written, 1);
        assert_eq!(std::fs::read(out.join("x.jpg")).unwrap(), b"precious");
        assert_eq!(dims(&out.join("x (1).jpg")), (100, 100));
        assert_eq!(
            std::fs::read(&src).unwrap(),
            before,
            "source byte-identical"
        );
        // the source folder itself as output: still a new name, never the source
        let (s, _) = run_all(&job(shrink(100), vec![src.clone()], &d));
        assert_eq!(s.written, 1);
        assert_eq!(std::fs::read(&src).unwrap(), before);
        assert!(d.join("x (1).jpg").is_file());
    }

    #[test]
    fn folders_mirror_their_subfolders_files_land_flat() {
        let d = scratch("layout");
        let tree = d.join("in");
        std::fs::create_dir_all(tree.join("2024/summer")).unwrap();
        jpeg_file(&tree, "top.jpg", 64, 64, 1);
        jpeg_file(&tree.join("2024/summer"), "deep.jpg", 64, 64, 1);
        let loose = jpeg_file(&d, "loose.jpg", 64, 64, 1);
        let out = d.join("out");
        let mut j = job(shrink(32), vec![tree.clone(), loose], &out);
        j.recursive = true;
        let (s, _) = run_all(&j);
        assert_eq!(s.written, 3, "{s:?}");
        assert!(out.join("top.jpg").is_file());
        assert!(out.join("2024/summer/deep.jpg").is_file());
        assert!(out.join("loose.jpg").is_file());
        // without -r only the folder's own images
        j.recursive = false;
        j.out = d.join("out2");
        assert_eq!(plan(&j).unwrap().len(), 2);
    }

    #[test]
    fn missing_input_and_empty_folder_are_errors() {
        let d = scratch("missing");
        let j = job(shrink(10), vec![d.join("nope.jpg")], &d.join("o"));
        assert!(plan(&j).unwrap_err().contains("not found"));
        let j = job(shrink(10), vec![d.to_path_buf()], &d.join("o"));
        assert!(plan(&j).unwrap_err().contains("no images"));
    }

    #[test]
    fn animated_gif_is_skipped_unless_first_frame() {
        let d = scratch("anim");
        let p = d.join("a.gif");
        {
            let f = std::fs::File::create(&p).unwrap();
            let mut enc = image::codecs::gif::GifEncoder::new(f);
            for c in [10u8, 200] {
                let buf = image::RgbaImage::from_pixel(8, 8, image::Rgba([c, c, c, 255]));
                enc.encode_frame(image::Frame::new(buf)).unwrap();
            }
        }
        let mut j = job(Op::Convert, vec![p], &d.join("out"));
        j.to = Some(Format::Png);
        let (s, _) = run_all(&j);
        assert_eq!((s.skipped_animated, s.written), (1, 0));
        assert!(s.line("convert").contains("animated 1"));
        j.first_frame = true;
        let (s, _) = run_all(&j);
        assert_eq!(s.written, 1);
        // --to webp keeps the animation with libwebp, else says why it skipped.
        j.first_frame = false;
        j.to = Some(Format::Webp);
        j.out = d.join("webp");
        let (s, _) = run_all(&j);
        if crate::webp::LOSSY {
            assert_eq!(s.written, 1, "{}", s.line("convert"));
            let webp = std::fs::read(d.join("webp/a.webp")).unwrap();
            assert!(webp.windows(4).any(|w| w == b"ANIM"), "an animated WebP");
            assert!(
                s.line("convert").contains(NOTE_ANIMATED),
                "{}",
                s.line("convert")
            );
        } else {
            assert_eq!(s.skipped_other.get(SKIP_ANIM_NEEDS_LIBWEBP), Some(&1));
        }
    }

    #[test]
    fn max_size_meets_the_budget_or_refuses() {
        let d = scratch("budget");
        let src = jpeg_file(&d, "b.jpg", 512, 512, 1);
        let out = d.join("out");
        let full = encode::encode(&photo(256, 256), Format::Jpeg, settings(), None)
            .unwrap()
            .bytes
            .len() as u64;
        let budget = full * 2 / 3;
        let mut j = job(
            Op::Shrink {
                size: (256, 256),
                fill: None,
                max_bytes: Some(budget),
            },
            vec![src.clone()],
            &out,
        );
        let (s, _) = run_all(&j);
        assert_eq!(s.written, 1, "{s:?}");
        assert!(std::fs::metadata(only_file(&out)).unwrap().len() <= budget);
        j.op = Op::Shrink {
            size: (256, 256),
            fill: None,
            max_bytes: Some(500),
        };
        j.out = d.join("out2");
        let (s, outcomes) = run_all(&j);
        assert_eq!((s.written, s.failed), (0, 1));
        assert!(matches!(&outcomes[0], Outcome::Failed(e) if e.contains("not written")));
        assert!(!d.join("out2").join("b.jpg").exists());
    }

    /// auditer 153dee83: what is made of a private photo is private.
    #[cfg(unix)]
    #[test]
    fn an_export_of_a_private_photo_is_private() {
        use crate::testutil::{file_with_mode, mode_of};
        let d = scratch("private");
        let bytes = encode::encode(&photo(64, 48), Format::Jpeg, settings(), None)
            .unwrap()
            .bytes;
        file_with_mode(&d.join("p.jpg"), 0o600, &bytes);
        let small = Op::Shrink {
            size: (32, 32),
            fill: None,
            max_bytes: None,
        };
        for (n, op) in [Op::Strip { gps_only: false }, small]
            .into_iter()
            .enumerate()
        {
            let out = d.join(format!("out{n}"));
            let (s, _) = run_all(&job(op, vec![d.join("p.jpg")], &out));
            assert_eq!(s.written, 1, "{s:?}");
            assert_eq!(mode_of(&only_file(&out)), 0o600);
        }
    }

    #[test]
    fn fill_gives_exact_dimensions_by_centre_crop() {
        let d = scratch("fill");
        let src = jpeg_file(&d, "f.jpg", 400, 300, 1);
        let mut j = job(
            Op::Shrink {
                size: (2048, 2048),
                fill: Some((100, 100)),
                max_bytes: None,
            },
            vec![src],
            &d.join("out"),
        );
        j.to = Some(Format::Png);
        run_all(&j);
        assert_eq!(dims(&only_file(&d.join("out"))), (100, 100));
        let img = photo(400, 300);
        let (c, cut) = crop_to_aspect(&img, 1, 1);
        assert!(cut);
        assert_eq!((c.width, c.height), (300, 300));
        // centre: first pixel of the crop is source column 50
        assert_eq!(&c.rgba[..4], &img.rgba[50 * 4..50 * 4 + 4]);
    }

    #[test]
    fn convert_round_trips_per_target_and_default_rule() {
        let d = scratch("convert");
        let src = jpeg_file(&d, "c.jpg", 64, 48, 1);
        for f in [Format::Png, Format::Webp, Format::Jpeg, Format::Avif] {
            if f == Format::Avif && !encode::AVIF_OUT {
                continue;
            }
            let out = d.join(format!("out-{}", f.ext()));
            let mut j = job(Op::Convert, vec![src.clone()], &out);
            j.to = Some(f);
            let (s, _) = run_all(&j);
            assert_eq!(s.written, 1, "{f:?} {s:?}");
            let o = only_file(&out);
            assert_eq!(o.extension().unwrap(), f.ext());
            if f == Format::Avif {
                assert_eq!(s.metadata_lost, 1, "AVIF cannot hold the ICC");
            } else {
                assert_eq!(dims(&o), (64, 48));
            }
        }
        assert_eq!(target_format(Some(Format::Webp), false), Format::Jpeg);
        assert_eq!(target_format(None, true), Format::Png);
        assert_eq!(target_format(Some(Format::Png), false), Format::Png);
    }

    #[test]
    fn metadata_none_writes_none() {
        let d = scratch("nometa");
        let src = jpeg_file(&d, "n.jpg", 300, 200, 1);
        let mut j = job(shrink(100), vec![src], &d.join("out"));
        j.metadata = false;
        run_all(&j);
        let bytes = std::fs::read(only_file(&d.join("out"))).unwrap();
        assert!(!bytes.windows(7).any(|w| w == b"TestCam"));
        assert_eq!(crate::jpeg_meta::icc(&bytes), None);
    }

    #[test]
    fn summary_line_counts_losses_per_kind() {
        let mut s = Summary::default();
        for lost in [vec!["ICC"], vec![encode::LOST_OTHER, "ICC"], vec![]] {
            s.add(&Outcome::Written {
                dest: PathBuf::new(),
                bytes_in: 0,
                bytes_out: 0,
                lost,
                notes: vec![],
            });
        }
        assert_eq!(s.metadata_lost, 2);
        assert!(
            s.line("convert")
                .ends_with("; not carried: ICC 2, IPTC/comments/vendor blocks 1 (the target format cannot hold it; -v lists the files)"),
            "{}",
            s.line("convert")
        );
    }

    #[test]
    fn summary_line_reads_well() {
        let s = Summary {
            written: 2,
            copied: 1,
            skipped_animated: 1,
            failed: 0,
            bytes_in: 3_000_000,
            bytes_out: 1_000_000,
            ..Summary::default()
        };
        assert_eq!(
            s.line("shrink"),
            "shrink: 2 written, 1 copied as-is, 1 skipped (animated 1, vector 0), 0 failed; 3.0 MB -> 1.0 MB"
        );
    }

    /// auditer 4f63e668: `export` in a stranger's folder may be a link to anywhere.
    #[cfg(unix)]
    #[test]
    fn an_export_goes_through_no_link() {
        let d = scratch("export-link");
        std::fs::create_dir_all(d.join("in")).unwrap();
        std::fs::create_dir_all(d.join("out")).unwrap();
        std::os::unix::fs::symlink(d.join("out"), d.join("in/export")).unwrap();
        let src = d.join("in/a.jpg");
        std::fs::write(
            &src,
            encode::encode(&photo(64, 48), Format::Jpeg, settings(), None)
                .unwrap()
                .bytes,
        )
        .unwrap();
        let job = gui_job(
            Op::Convert,
            Some(Format::Png),
            false,
            &crate::config::BatchConfig::default(),
        );
        let go = |setting: &str| {
            let why = Mutex::new(String::new());
            let s = run(
                &job,
                &gui_items(std::slice::from_ref(&src), setting),
                &|_, o| {
                    if let Outcome::Failed(e) = o {
                        why.lock().unwrap().push_str(e);
                    }
                },
            );
            (s.written, why.into_inner().unwrap())
        };
        let (written, why) = go("");
        assert!(written == 0 && why.contains("is a link"), "{why}");
        assert_eq!(std::fs::read_dir(d.join("out")).unwrap().count(), 0);
        // the folder the user's config names whole may be one
        assert_eq!(go(d.join("in/export").to_str().unwrap()).0, 1);
        // auditer c9a54418 (T-581): put there after the first look, while the picture was decoded
        let item = &gui_items(std::slice::from_ref(&src), "later")[0];
        item.no_link().unwrap();
        std::os::unix::fs::symlink(d.join("out"), d.join("in/later")).unwrap();
        let e = item.put("b.png".as_ref(), b"x", &[&src]).unwrap_err();
        assert!(e.contains("is a link"), "{e}");
        assert!(!d.join("out/b.png").exists());
    }

    /// T-588: a folder below `--out` that is a link is not written through, by any of the three that make one there.
    #[cfg(unix)]
    #[test]
    fn nothing_below_the_output_folder_goes_through_a_link() {
        let d = scratch("out-link");
        let (tree, out, away) = (d.join("tree"), d.join("out"), d.join("away"));
        for dir in [&tree.join("2024/summer"), &out, &away] {
            std::fs::create_dir_all(dir).unwrap();
        }
        for name in ["2024", "tree"] {
            std::os::unix::fs::symlink(&away, out.join(name)).unwrap();
        }
        // the user may name a link
        let named = d.join("named");
        std::os::unix::fs::symlink(&out, &named).unwrap();
        let jpg = encode::encode(&photo(64, 48), Format::Jpeg, settings(), None)
            .unwrap()
            .bytes;
        std::fs::write(tree.join("top.jpg"), &jpg).unwrap();
        std::fs::write(tree.join("2024/summer/x.jpg"), &jpg).unwrap();
        let mut job = gui_job(
            Op::Convert,
            Some(Format::Png),
            false,
            &crate::config::BatchConfig::default(),
        );
        job.inputs = vec![tree.clone()];
        job.recursive = true;
        job.out = named.clone();
        let s = run(&job, &plan(&job).unwrap(), &|_, _| {});
        assert_eq!((s.written, s.failed), (1, 1));
        let books = crate::pack::plan(&[tree], true).unwrap();
        let book =
            (books.iter()).find(|b| b.name.parent().is_some_and(|p| !p.as_os_str().is_empty()));
        let book = book.expect("a book in a folder below the output folder");
        let e = crate::pack::write(crate::pack::Kind::Cbz, book, &named).unwrap_err();
        assert!(e.contains("is a link"), "{e}");
        let layout = crate::sheet::Layout::default();
        let sheets = crate::sheet::write_all(std::slice::from_ref(book), &layout, 80, &named, 1);
        assert!(
            sheets.failed[0].contains("is a link"),
            "{:?}",
            sheets.failed
        );
        assert_eq!(std::fs::read_dir(&away).unwrap().count(), 0);
    }

    #[test]
    fn export_dir_resolves_every_setting_form() {
        let d = Path::new("/photos/2024");
        assert_eq!(export_dir(d, ""), PathBuf::from("/photos/2024/export"));
        assert_eq!(export_dir(d, "web"), PathBuf::from("/photos/2024/web"));
        assert_eq!(export_dir(d, "/srv/out"), PathBuf::from("/srv/out"));
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap();
        assert_eq!(export_dir(d, "~/exp"), home.join("exp"));
        let items = gui_items(&[d.join("a.jpg")], "");
        assert_eq!(items[0].dest_dir, d.join("export"));
        // auditer 72864fc5 (T-581): without a home folder `~` is a folder beside the picture
        let place =
            |setting: &str, home: Option<&str>| export_place(d, setting, home.map(Into::into));
        assert_eq!(place("~/exp", None), (d.join("~/exp"), true));
        assert_eq!(place(" ~/exp", Some("/h")), ("/h/exp".into(), false));
        assert_eq!(place("/srv/out", None), ("/srv/out".into(), false));
    }

    #[test]
    fn the_gui_fix_verbs_write_copies_and_leave_the_sources() {
        // T-337: each verb the palette runs, on generated files, through the GUI's own job and items
        let d = scratch("gui-fix");
        let a = jpeg_file(&d, "a.jpg", 160, 96, 6); // MCU-aligned, turned 90 degrees, "TestCam" + ICC
                                                    // recompress on a plain JPEG: cjxl refuses jpeg_file's 300-byte stand-in ICC profile as
                                                    // corrupt (measured: "Error while decoding the JPEG image")
        let plain = d.join("plain.jpg");
        let bytes = encode::encode(&photo(160, 96), Format::Jpeg, settings(), None)
            .unwrap()
            .bytes;
        std::fs::write(&plain, bytes).unwrap();
        let cfg = crate::config::BatchConfig::default();
        for name in ["optimize", "strip", "orient", "recompress"] {
            let op = gui_fix_op(name).unwrap();
            assert_eq!(op.name(), name);
            if name == "recompress" && crate::recompress::ready(false).is_err() {
                eprintln!("SKIP recompress in the_gui_fix_verbs_write_copies_and_leave_the_sources: no cjxl");
                continue;
            }
            let src = if name == "recompress" { &plain } else { &a };
            let before = std::fs::read(src).unwrap();
            let out = d.join("export");
            if out.exists() {
                std::fs::remove_dir_all(&out).unwrap();
            }
            let items = gui_items(std::slice::from_ref(src), "");
            assert_eq!(items[0].dest_dir, out);
            let why = Mutex::new(Vec::new());
            let s = run(&gui_job(op, None, false, &cfg), &items, &|_, o| {
                if let Outcome::Failed(e) = o {
                    why.lock().unwrap().push(e.clone());
                }
            });
            if name == "optimize" && !cfg!(feature = "turbo") {
                // the minimal build has no JPEG optimizer: skipped and said, nothing written
                assert_eq!(s.skipped_other.get(SKIP_OPTIMIZE_NOT_BUILT), Some(&1));
                continue;
            }
            if name == "orient" && !cfg!(feature = "turbo") {
                // nor a lossless JPEG turn: the file fails with the reason, as `blik orient`'s does
                assert_eq!(s.failed, 1);
                assert!(why.lock().unwrap()[0].contains("not compiled in"));
                continue;
            }
            assert_eq!(
                s.written + s.copied,
                1,
                "{name}: {} {:?}",
                s.line(name),
                why.lock().unwrap()
            );
            let made: Vec<PathBuf> = std::fs::read_dir(&out)
                .unwrap()
                .map(|e| e.unwrap().path())
                .collect();
            assert_eq!(made.len(), 1, "{name}: {made:?}");
            let copy = std::fs::read(&made[0]).unwrap();
            match name {
                "strip" => assert!(
                    !copy.windows(7).any(|w| w == b"TestCam"),
                    "strip: EXIF gone"
                ),
                "orient" => {
                    assert_eq!(dims(&made[0]), (96, 160));
                    assert_eq!(crate::exif::read_orientation_bytes(&copy), Some(1));
                }
                "recompress" => assert_eq!(made[0].extension().unwrap(), "jxl"),
                _ => assert!(copy.len() <= before.len(), "optimize: no bigger"),
            }
            assert_eq!(
                std::fs::read(src).unwrap(),
                before,
                "{name}: the source untouched"
            );
        }
        assert_eq!(gui_fix_op("shrink"), None);
        assert_eq!(
            confirm_line(&gui_fix_op("strip").unwrap(), 3, "/p/export"),
            "export 3 files: copies without metadata (the ICC profile kept), into /p/export  \
             (u deletes the copies)  Enter runs, Esc cancels"
        );
        assert!(confirm_line(&gui_fix_op("orient").unwrap(), 1, "x").starts_with("export 1 file: "));
    }

    #[test]
    fn export_undo_removes_unchanged_outputs_and_keeps_edited_ones() {
        let d = scratch("export-undo");
        let a = jpeg_file(&d, "a.jpg", 200, 100, 1);
        let b = jpeg_file(&d, "b.jpg", 200, 100, 1);
        let job = gui_job(
            shrink(64),
            None,
            false,
            &crate::config::BatchConfig::default(),
        );
        let items = gui_items(&[a.clone(), b.clone()], "");
        let made = std::sync::Mutex::new(Vec::new());
        let s = run(&job, &items, &|_, o| {
            if let Outcome::Written { dest, .. } = o {
                made.lock()
                    .unwrap()
                    .push(Written::new(dest.clone()).unwrap());
            }
        });
        assert_eq!(s.written, 2);
        let made = made.into_inner().unwrap();
        // someone edits one export afterwards
        let edited = &made[1].path().to_path_buf();
        std::fs::write(edited, b"my retouch").unwrap();
        let (msg, kept) = undo_export(&made);
        assert_eq!(kept, vec![edited.clone()], "{msg}");
        assert!(!made[0].path().exists());
        assert_eq!(std::fs::read(edited).unwrap(), b"my retouch");
        assert!(
            msg.contains("removed 1 of 2") && msg.contains("changed since"),
            "{msg}"
        );
        // the sources never moved
        assert!(a.is_file() && b.is_file());
    }

    /// auditer ad53e85c (T-645) and d3a417fe (T-649): a program that saves as many bytes and sets the old time again, on a disk
    /// that keeps two times and on one that keeps one.
    #[test]
    fn export_undo_keeps_a_file_saved_under_its_old_time() {
        let d = scratch("export_old_time");
        for disk in ["", crate::testutil::CARD] {
            let dir = d.join(disk);
            std::fs::create_dir_all(&dir).unwrap();
            let files = [dir.join("a.webp"), dir.join("b.webp")];
            let made = files.clone().map(|f| {
                std::fs::write(&f, b"an export").unwrap();
                Written::new(f).unwrap()
            });
            let work = crate::testutil::save_under_the_old_time(&files[1]);
            let (msg, kept) = undo_export(&made);
            assert_eq!(kept, [files[1].clone()], "{msg}");
            assert!(msg.contains("changed since the export"), "{msg}");
            assert!(!files[0].exists());
            assert_eq!(std::fs::read(&files[1]).unwrap(), work);
        }
    }

    /// A PNG whose eXIf says Orientation = `o` (written by hand: encode() would reset it).
    #[cfg(feature = "turbo")]
    fn png_file(dir: &Path, name: &str, w: u32, h: u32, o: u16) -> PathBuf {
        let mut bytes = Vec::new();
        image::RgbImage::from_fn(w, h, |x, y| image::Rgb([x as u8 * 9, y as u8 * 5, 77]))
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        let exif = crate::strip::png_chunk(b"eXIf", &exif_tiff(o));
        bytes.splice(33..33, exif);
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    fn gif_file(dir: &Path) -> PathBuf {
        let p = dir.join("g.gif");
        image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]))
            .save(&p)
            .unwrap();
        p
    }

    /// A baseline JPEG WITHOUT optimized Huffman tables (libjpeg-turbo's default), with an EXIF
    /// APP1 after SOI - what a camera or an old tool writes.
    #[cfg(feature = "turbo")]
    fn plain_jpeg(dir: &Path, name: &str) -> PathBuf {
        let img = photo(320, 240);
        let image = turbojpeg::Image {
            pixels: img.rgba.as_slice(),
            width: 320,
            pitch: 320 * 4,
            height: 240,
            format: turbojpeg::PixelFormat::RGBA,
        };
        let mut c = turbojpeg::Compressor::new().unwrap();
        c.set_quality(90).unwrap();
        let jpeg = c.compress_to_vec(image).unwrap();
        let tiff = exif_tiff(1);
        let mut out = jpeg[..2].to_vec();
        out.extend([0xFF, 0xE1]);
        out.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
        out.extend(b"Exif\0\0");
        out.extend(tiff);
        out.extend(&jpeg[2..]);
        let p = dir.join(name);
        std::fs::write(&p, out).unwrap();
        p
    }

    #[cfg(feature = "turbo")]
    fn rgba_of(path: &Path) -> Vec<u8> {
        crate::decode::decode(&crate::source::Source::File(path.to_path_buf()))
            .unwrap()
            .frames
            .remove(0)
            .image
            .rgba
    }

    #[cfg(feature = "turbo")]
    #[test]
    fn optimize_shrinks_keeps_pixels_and_markers_and_never_grows() {
        let dir = scratch("optimize-op");
        let src = dir.join("in");
        std::fs::create_dir_all(&src).unwrap();
        let plain = plain_jpeg(&src, "plain.jpg");
        let png = src.join("big.png");
        image::RgbImage::from_fn(200, 150, |x, y| image::Rgb([x as u8, y as u8, 40]))
            .save(&png)
            .unwrap();
        gif_file(&src);
        let out = dir.join("out");
        let op = |progressive| Op::Optimize {
            progressive,
            level: 2,
        };
        let (s, _) = run_all(&job(op(false), vec![src.clone()], &out));
        assert_eq!(
            s.skipped_other.get(SKIP_NO_OPTIMIZE),
            Some(&1),
            "{}",
            s.line("optimize")
        );
        let opt = out.join("plain.jpg");
        let (a, b) = (std::fs::read(&plain).unwrap(), std::fs::read(&opt).unwrap());
        assert!(
            b.len() < a.len(),
            "optimized Huffman tables are smaller: {} -> {}",
            a.len(),
            b.len()
        );
        assert_eq!(rgba_of(&opt), rgba_of(&plain), "the same pixels");
        assert_eq!(
            crate::jpeg_meta::metadata_segments(&b),
            crate::jpeg_meta::metadata_segments(&a),
            "every marker copied"
        );
        if PNG_SQUEEZE {
            let small = std::fs::read(out.join("big.png")).unwrap();
            assert!(small.len() < std::fs::metadata(&png).unwrap().len() as usize);
            assert_eq!(rgba_of(&out.join("big.png")), rgba_of(&png));
            assert_eq!(s.written, 2);
        } else {
            assert_eq!(s.skipped_other.get(SKIP_OPTIMIZE_NOT_BUILT), Some(&1));
        }
        // Optimizing the optimized file gains nothing: the source is copied, never grown.
        let again = dir.join("again");
        let (s, _) = run_all(&job(op(false), vec![opt.clone()], &again));
        assert_eq!((s.written, s.copied), (0, 1), "{}", s.line("optimize"));
        assert_eq!(std::fs::read(again.join("plain.jpg")).unwrap(), b);
        // --progressive writes a progressive frame (SOF2).
        let prog = dir.join("prog");
        run_all(&job(op(true), vec![plain.clone()], &prog));
        let p = std::fs::read(prog.join("plain.jpg")).unwrap();
        assert!(p.windows(2).any(|w| w == [0xFF, 0xC2]), "SOF2 present");
        assert_eq!(rgba_of(&prog.join("plain.jpg")), rgba_of(&plain));
    }

    #[test]
    fn strip_keeps_names_and_skips_formats_without_a_lossless_strip() {
        let dir = scratch("strip-op");
        let src = dir.join("in");
        std::fs::create_dir_all(&src).unwrap();
        let rot = jpeg_file(&src, "rot.JPG", 64, 48, 6);
        gif_file(&src);
        let out = dir.join("out");
        let (s, _) = run_all(&job(Op::Strip { gps_only: false }, vec![src.clone()], &out));
        assert_eq!((s.written, s.copied, s.failed), (1, 0, 0));
        assert_eq!(s.skipped_other.get(SKIP_NO_STRIP), Some(&1));
        let line = s.line("strip");
        assert!(
            line.contains("1 skipped (format without a lossless strip 1)"),
            "{line}"
        );
        assert!(
            line.contains("kept Orientation only (rotated photo): 1"),
            "{line}"
        );
        let written = std::fs::read(out.join("rot.JPG")).unwrap();
        assert!(!written.windows(7).any(|w| w == b"TestCam"));
        assert_eq!(crate::exif::read_orientation_bytes(&written), Some(6));
        assert_eq!(crate::jpeg_meta::icc(&written), Some(vec![9u8; 300]));
        assert!(rot.is_file(), "the source stays");
    }

    #[cfg(feature = "turbo")]
    #[test]
    fn orient_turns_copies_and_skips() {
        let dir = scratch("orient-op");
        let src = dir.join("in");
        std::fs::create_dir_all(&src).unwrap();
        jpeg_file(&src, "rot.jpg", 160, 96, 6);
        jpeg_file(&src, "up.jpg", 160, 96, 1);
        jpeg_file(&src, "odd.jpg", 100, 70, 6);
        png_file(&src, "p.png", 6, 4, 8);
        gif_file(&src);
        let out = dir.join("out");
        let orient = |q| Op::Orient { lossy_quality: q };
        let (s, _) = run_all(&job(orient(None), vec![src.clone()], &out));
        assert_eq!(
            (s.written, s.copied, s.failed),
            (2, 2, 0),
            "{}",
            s.line("orient")
        );
        assert_eq!(s.skipped_other.get(SKIP_UNALIGNED), Some(&1));
        assert_eq!(dims(&out.join("rot.jpg")), (96, 160));
        let rot = std::fs::read(out.join("rot.jpg")).unwrap();
        assert_eq!(crate::exif::read_orientation_bytes(&rot), Some(1));
        assert!(rot.windows(7).any(|w| w == b"TestCam"), "metadata kept");
        assert_eq!(dims(&out.join("p.png")), (4, 6));
        let png = std::fs::read(out.join("p.png")).unwrap();
        assert_eq!(crate::exif::read_orientation_bytes(&png), Some(1));
        assert_eq!(
            std::fs::read(out.join("up.jpg")).unwrap(),
            std::fs::read(src.join("up.jpg")).unwrap(),
            "upright = copied byte for byte"
        );
        assert!(!out.join("odd.jpg").exists());
        // --allow-lossy: the unaligned one is re-encoded, the rest land as ` (1)` names
        let (s, _) = run_all(&job(orient(Some(95)), vec![src.join("odd.jpg")], &out));
        assert_eq!(s.written, 1);
        assert!(s.line("orient").contains("re-encoded (not MCU-aligned): 1"));
        assert_eq!(dims(&out.join("odd.jpg")), (70, 100));
    }

    /// A flat (200, 100, 0) picture tagged Display P3, as `format`.
    fn p3_file(dir: &Path, name: &str, format: Format) -> PathBuf {
        let img = DecodedImage {
            width: 16,
            height: 16,
            rgba: [200u8, 100, 0, 255].repeat(256),
        };
        let meta = Meta {
            exif: Some(exif_tiff(1)),
            icc: Some(moxcms::ColorProfile::new_display_p3().encode().unwrap()),
            ..Meta::default()
        };
        let s = Settings {
            quality: 98,
            ..settings()
        };
        let p = dir.join(name);
        std::fs::write(
            &p,
            encode::encode(&img, format, s, Some(&meta)).unwrap().bytes,
        )
        .unwrap();
        p
    }

    #[test]
    fn srgb_converts_tagged_pictures_and_drops_the_profile() {
        let d = scratch("srgb");
        let (png, jpg) = (
            p3_file(&d, "p3.png", Format::Png),
            p3_file(&d, "p3.jpg", Format::Jpeg),
        );
        std::fs::copy(&png, d.join("plain-src.png")).unwrap();
        let plain = d.join("untagged.png");
        std::fs::write(
            &plain,
            encode::encode(&photo(16, 16), Format::Png, settings(), None)
                .unwrap()
                .bytes,
        )
        .unwrap();
        let out = d.join("out");
        for (src, to) in [
            (&png, Format::Png),
            (&jpg, Format::Jpeg),
            (&plain, Format::Png),
        ] {
            let mut j = job(Op::Convert, vec![src.clone()], &out);
            j.to = Some(to);
            j.srgb = true;
            let item = &plan(&j).unwrap()[0];
            let o = process(&j, item);
            let Outcome::Written { dest, notes, .. } = o else {
                panic!("{}: {o:?}", src.display())
            };
            let bytes = std::fs::read(&dest).unwrap();
            let meta = Meta::read(&bytes);
            assert!(meta.icc.is_none(), "{}: profile dropped", dest.display());
            let px = crate::decode::decode_bytes(None, &bytes).unwrap().frames[0]
                .image
                .rgba[..3]
                .to_vec();
            if src == &plain {
                assert!(notes.is_empty(), "untagged: nothing to convert");
                assert_eq!(px, photo(16, 16).rgba[..3], "untagged pixels untouched");
            } else {
                assert_eq!(notes, [NOTE_SRGB]);
                // lcms2: P3 (200, 100, 0) -> sRGB (215, 93, 0); JPEG adds its own error
                let tol = if to == Format::Jpeg { 4 } else { 1 };
                assert!(
                    px.iter()
                        .zip([215u8, 93, 0])
                        .all(|(g, w)| g.abs_diff(w) <= tol),
                    "{}: {px:?}",
                    dest.display()
                );
                assert!(meta.exif.is_some(), "EXIF still carried");
            }
        }
        // the same P3 PNG without --srgb keeps its numbers and its profile
        let mut j = job(Op::Convert, vec![d.join("plain-src.png")], &d.join("keep"));
        j.to = Some(Format::Png);
        let Outcome::Written { dest, .. } = process(&j, &plan(&j).unwrap()[0]) else {
            panic!()
        };
        assert!(Meta::read(&std::fs::read(dest).unwrap()).icc.is_some());
        crate::testutil::remove_tree(&d);
    }

    /// T-622: a quit asked for twice ends an export. What is begun is finished, and nothing else is begun.
    #[test]
    fn a_stopped_run_finishes_what_it_has_begun() {
        let d = scratch("stopped");
        let all = (0..40).map(|n| jpeg_file(&d, &format!("{n:02}.jpg"), 64, 48, 1));
        let mut j = job(Op::Convert, all.collect(), &d.join("out"));
        j.to = Some(Format::Png);
        j.jobs = 2;
        let items = plan(&j).unwrap();
        let stop = AtomicBool::new(false);
        let s = run_until(&stop, &j, &items, &|_, _| {
            stop.store(true, Ordering::Relaxed)
        });
        assert!((1..=3).contains(&s.written) && s.failed == 0, "{s:?}");
        let made: Vec<_> = std::fs::read_dir(d.join("out")).unwrap().collect();
        assert_eq!(made.len(), s.written);
        for f in made {
            image::open(f.unwrap().path()).unwrap();
        }
        assert_eq!(run_until(&stop, &j, &items, &|_, _| {}).written, 0);
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn srgb_fails_a_file_whose_profile_cannot_convert() {
        let d = scratch("srgb-bad");
        // jpeg_file embeds 300 bytes of 9s as its "ICC profile"
        let src = jpeg_file(&d, "bad.jpg", 32, 24, 1);
        let mut j = job(
            Op::Shrink {
                size: (16, 16),
                fill: None,
                max_bytes: None,
            },
            vec![src],
            &d.join("out"),
        );
        j.srgb = true;
        match process(&j, &plan(&j).unwrap()[0]) {
            Outcome::Failed(e) => assert!(e.starts_with("--srgb: unreadable ICC profile"), "{e}"),
            o => panic!("{o:?}"),
        }
        crate::testutil::remove_tree(&d);
    }
}
