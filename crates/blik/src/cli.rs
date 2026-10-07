//! `blik shrink` / `blik convert` (v0.7, D-069): the headless front-end of `blik_core::batch`. Parses the
//! subcommand's flags over the `[batch]` config defaults, runs the job, prints per-file problems on
//! stderr and one summary line on stdout. Exit codes: 0 = all done, 1 = some file failed, 2 = usage.

use std::path::{Path, PathBuf};

use blik_core::batch::{self, Job, Op, Outcome};
use blik_core::encode::Format;

pub const USAGE: &str = "usage: blik shrink  -o DIR [OPTIONS] INPUT...
       blik convert -o DIR --to FMT [OPTIONS] INPUT...

  Write NEW files into DIR (created if missing). Sources are only read; a file already in DIR is
  never replaced - the new one is named 'name (1).jpg'. INPUT = image files and folders.

  -o, --out DIR        output folder (required)
  -r, --recursive      folders include their subfolders, mirrored under DIR
  --to FMT             jpeg | png | webp | avif   (shrink default: JPEG and PNG stay,
                       anything else becomes JPEG, or PNG when it has transparency)
  --quality Q          1-100 for jpeg / webp / avif ([batch] jpeg_quality 85, webp_quality 80,
                       avif_quality 70)
  --lossless           webp: lossless instead of lossy (screenshots, graphics - big for photos)
  --metadata all|none  carry EXIF / ICC / XMP as far as the format can ([batch] metadata, all)
  --first-frame        write the first frame of an animated image (default: skip it)
  -j, --jobs N         images at once (0 = up to 4; an AVIF encode itself uses every core)
  -v, --verbose        print each written file and the metadata it could not carry
  shrink only:
  --size N | WxH       fit inside N x N (or W x H) pixels, never enlarge ([batch] shrink_size 2048)
  --fill WxH           centre-crop to that aspect, then scale to exactly W x H (never enlarge)
  --max-size SIZE      at most SIZE bytes (500K, 2M; KiB / MiB for 1024s): lowers the jpeg / webp / avif
                       quality down to 30, else that file is not written and reported";

/// Run `blik <sub> <args>`; returns the process exit code.
pub fn run(sub: &str, args: &[String], config_path: Option<&Path>) -> i32 {
    let job = match parse(sub, args, config_path) {
        Ok(Some(job)) => job,
        Ok(None) => {
            println!("{USAGE}");
            return 0;
        }
        Err(e) => {
            eprintln!("blik {sub}: {e}\n{USAGE}");
            return 2;
        }
    };
    let items = match batch::plan(&job) {
        Ok(items) => items,
        Err(e) => {
            eprintln!("blik {sub}: {e}");
            return 2;
        }
    };
    let verbose = args.iter().any(|a| a == "-v" || a == "--verbose");
    let summary = batch::run(&job, &items, &|item, outcome| match outcome {
        Outcome::Failed(e) => eprintln!("blik {sub}: {}: {e}", item.src.display()),
        Outcome::Written { dest, lost, .. } => {
            // Losses are counted per kind in the summary; the per-file list is -v's.
            if verbose && !lost.is_empty() {
                eprintln!(
                    "blik {sub}: {}: {} not carried into {}",
                    item.src.display(),
                    lost.join(", "),
                    dest.display()
                );
            }
            if verbose {
                println!("{} -> {}", item.src.display(), dest.display());
            }
        }
        Outcome::Copied { dest, .. } if verbose => {
            println!("{} -> {} (copied)", item.src.display(), dest.display())
        }
        _ => {}
    });
    println!("{}", summary.line(sub));
    if summary.failed > 0 {
        1
    } else {
        0
    }
}

/// Parse the flags over the config defaults. `Ok(None)` = `--help`.
fn parse(sub: &str, args: &[String], config_path: Option<&Path>) -> Result<Option<Job>, String> {
    let loaded = blik_core::config::load(config_path);
    for w in &loaded.warnings {
        eprintln!("blik: {w}");
    }
    let cfg = loaded.batch;
    let mut out: Option<PathBuf> = None;
    let mut inputs = Vec::new();
    let mut recursive = false;
    let mut to: Option<Format> = None;
    let mut quality: Option<u8> = None;
    let mut metadata = cfg.metadata;
    let mut first_frame = false;
    let mut lossless = false;
    let mut jobs = cfg.jobs;
    let mut size: Option<(u32, u32)> = None;
    let mut fill: Option<(u32, u32)> = None;
    let mut max_bytes: Option<u64> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |flag: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match a.as_str() {
            "-h" | "--help" => return Ok(None),
            "-o" | "--out" => out = Some(PathBuf::from(value(a)?)),
            "-r" | "--recursive" => recursive = true,
            "-v" | "--verbose" => {}
            "--first-frame" => first_frame = true,
            "--lossless" => lossless = true,
            "--to" => to = Some(value(a)?.parse()?),
            "--quality" => quality = Some(number(&value(a)?, 1, 100, a)? as u8),
            "--metadata" => {
                metadata = match value(a)?.as_str() {
                    "all" => true,
                    "none" => false,
                    v => return Err(format!("--metadata {v}: all | none")),
                }
            }
            "-j" | "--jobs" => jobs = number(&value(a)?, 0, 64, a)? as usize,
            "--size" => size = Some(dims(&value(a)?, a)?),
            "--fill" => fill = Some(dims(&value(a)?, a)?),
            "--max-size" => max_bytes = Some(byte_size(&value(a)?)?),
            s if s.starts_with('-') && s != "-" => return Err(format!("unknown flag '{s}'")),
            s => inputs.push(PathBuf::from(s)),
        }
    }
    let out = out.ok_or("-o DIR is required (batch commands never write next to their sources)")?;
    if out.exists() && !out.is_dir() {
        return Err(format!("-o {}: not a folder", out.display()));
    }
    if inputs.is_empty() {
        return Err("no INPUT given".into());
    }
    let op = match sub {
        "shrink" => {
            let s = cfg.shrink_size;
            Op::Shrink {
                size: size.unwrap_or((s, s)),
                fill,
                max_bytes,
            }
        }
        "convert" => {
            if size.is_some() || fill.is_some() || max_bytes.is_some() {
                return Err("--size / --fill / --max-size are shrink options".into());
            }
            if to.is_none() {
                return Err("convert needs --to jpeg | png | webp | avif".into());
            }
            Op::Convert
        }
        other => return Err(format!("unknown command '{other}'")),
    };
    if let (Some(_), Some(f)) = (max_bytes, to) {
        if !f.has_quality(lossless) {
            return Err(format!(
                "--max-size needs a lossy format; {} here has no quality to lower",
                f.ext()
            ));
        }
    }
    if lossless && to != Some(Format::Webp) {
        return Err("--lossless applies to --to webp".into());
    }
    Ok(Some(Job {
        op,
        inputs,
        out,
        recursive,
        to,
        quality,
        jpeg_quality: cfg.jpeg_quality,
        avif_quality: cfg.avif_quality,
        webp_quality: cfg.webp_quality,
        webp_lossless: lossless,
        avif_speed: cfg.avif_speed,
        metadata,
        first_frame,
        jobs,
    }))
}

fn number(s: &str, min: u64, max: u64, flag: &str) -> Result<u64, String> {
    match s.parse::<u64>() {
        Ok(n) if (min..=max).contains(&n) => Ok(n),
        _ => Err(format!("{flag} {s}: a number {min}-{max}")),
    }
}

/// `N` (a square N x N) or `WxH`, each side 1-65535.
fn dims(s: &str, flag: &str) -> Result<(u32, u32), String> {
    let side = |v: &str| number(v, 1, 65535, flag).map(|n| n as u32);
    match s.split_once(['x', 'X']) {
        Some((w, h)) => Ok((side(w)?, side(h)?)),
        None => side(s).map(|n| (n, n)),
    }
}

/// `500K`, `2M`, `1.5MB`, `300KiB`, `800000`: K / M are 1000s (as upload forms count), KiB / MiB 1024s.
fn byte_size(s: &str) -> Result<u64, String> {
    let lower = s.to_ascii_lowercase();
    let (num, mult) = [
        ("kib", 1024.0),
        ("mib", 1024.0 * 1024.0),
        ("kb", 1e3),
        ("mb", 1e6),
        ("k", 1e3),
        ("m", 1e6),
        ("b", 1.0),
    ]
    .iter()
    .find_map(|(suffix, m)| lower.strip_suffix(suffix).map(|n| (n, *m)))
    .unwrap_or((lower.as_str(), 1.0));
    match num.trim().parse::<f64>() {
        Ok(n) if n > 0.0 && n.is_finite() => Ok((n * mult) as u64),
        _ => Err(format!("--max-size {s}: a size like 500K, 2M or 300KiB")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_dims_parse() {
        assert_eq!(byte_size("500K"), Ok(500_000));
        assert_eq!(byte_size("1.5MB"), Ok(1_500_000));
        assert_eq!(byte_size("300KiB"), Ok(307_200));
        assert_eq!(byte_size("800000"), Ok(800_000));
        assert!(byte_size("big").is_err());
        assert!(byte_size("0").is_err());
        assert_eq!(dims("2048", "--size"), Ok((2048, 2048)));
        assert_eq!(dims("1920x1080", "--size"), Ok((1920, 1080)));
        assert!(dims("0x5", "--size").is_err());
    }
}
