//! `blik shrink` / `convert` / `strip` / `orient` (v0.7, D-069, D-075): the headless front-end of
//! `blik_core::batch`. Parses the
//! subcommand's flags over the `[batch]` config defaults, runs the job, prints per-file problems on
//! stderr and one summary line on stdout. Exit codes: 0 = all done, 1 = some file failed, 2 = usage.

use std::path::{Path, PathBuf};

use crate::words::{self, Words};
use blik_core::batch::{self, Job, Op, Outcome};
use blik_core::encode::Format;
use blik_core::say;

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
  --first-frame        write the first frame of an animated image (default: skip it; convert
                       --to webp keeps the whole animation instead)
  --srgb               a picture with an embedded colour profile (Adobe RGB, Display P3, ...) is
                       converted to sRGB and written without the profile, so it looks right
                       where profiles are ignored; untagged pictures are sRGB already. A CMYK or
                       HDR (PQ / HLG) profile is refused for that file
  -j, --jobs N         images at once (0 = up to 4; an AVIF encode itself uses every core)
  -v, --verbose        print each written file and the metadata it could not carry
  shrink only:
  --size N | WxH       fit inside N x N (or W x H) pixels, never enlarge ([batch] shrink_size 2048)
  --fill WxH           centre-crop to that aspect, then scale to exactly W x H (never enlarge)
  --max-size SIZE      at most SIZE bytes (500K, 2M; KiB / MiB for 1024s): lowers the jpeg / webp / avif
                       quality down to 30, else that file is not written and reported";

pub const FIX_USAGE: &str = "usage: blik strip  -o DIR [--gps-only] [OPTIONS] INPUT...
       blik orient -o DIR [--allow-lossy] [OPTIONS] INPUT...
       blik optimize -o DIR [--progressive] [--level N] [OPTIONS] INPUT...
       blik recompress -o DIR [--restore] [OPTIONS] INPUT...

  Write NEW files into DIR under their own names (created if missing). Sources are only read; a
  file already in DIR is never replaced - the new one is named 'name (1).jpg'.

  strip    remove metadata WITHOUT re-encoding (JPEG, PNG, WebP; other formats are skipped):
           everything but the ICC colour profile - EXIF, XMP, IPTC, comments, camera previews. A
           rotated photo keeps an Orientation-only EXIF so it still shows upright.
  --gps-only   remove just the GPS position (and XMP / camera previews, which can hold a copy);
               dates, camera and the rest stay
  orient   turn photos upright by their EXIF Orientation and reset the tag: JPEG losslessly, PNG
           re-encoded (lossless); upright files are copied as they are; other formats skipped
  --allow-lossy  a JPEG whose size is not a multiple of its 8 / 16 px blocks cannot turn
                 losslessly - skipped unless this re-encodes it ([edit] jpeg_fallback_quality 95)
  optimize the same pixels in fewer bytes: JPEG re-coded with optimized Huffman tables by
           libjpeg-turbo, PNG recompressed by oxipng; all metadata kept; a file that would not
           get smaller is copied as it is; other formats skipped
  --progressive  optimize: write JPEGs progressive (often a few % smaller again)
  --level N      optimize: oxipng effort 0-6 (default 2; higher is slower, rarely much smaller)
  recompress  each JPEG into NAME.jxl, a JPEG XL that holds the JPEG's exact bytes (about 20 %
           smaller; libjxl's cjxl --lossless_jpeg=1); checked to give the JPEG back byte for byte
           before it is written; other formats skipped. Needs cjxl (libjxl)
  --restore      recompress: each such JPEG XL back into NAME.jpg, identical to the original
                 (no tool needed); a JPEG XL of pixels only has no original and is skipped

  -o, --out DIR        output folder (required)
  -r, --recursive      folders include their subfolders, mirrored under DIR
  -j, --jobs N         images at once (0 = up to 4)
  -v, --verbose        print each written file";

pub const PACK_USAGE: &str = "usage: blik pack --cbz | --pdf -o DIR [-r] [-v] INPUT...

  Pack each folder's images into ONE file in DIR (created if missing), pages in natural order
  (p2 before p10). Sources are only read; a file already in DIR is never replaced ('name (1).cbz').

  --cbz            a comic archive: a ZIP of the pages, stored (not recompressed), renamed
                   0001.jpg, 0002.png, ... so every reader keeps the order
  --pdf            one page per image: a JPEG goes in as it is (not re-encoded) and turns by its
                   EXIF orientation; other formats are decoded; page size from the image's DPI,
                   else 96 dpi
  INPUT            folders (one archive each, named after the folder) or files (one archive per
                   folder they are in)
  -o, --out DIR    output folder (required)
  -r, --recursive  every subfolder with images becomes its own archive, mirrored under DIR
  -v, --verbose    print each archive written";

/// Why a command line was refused, and where the command's help is.
fn refuse(command: &str, why: &str) {
    eprint_text!(
        "blik {command}: {}\n{}",
        say::line(why),
        crate::usage::hint(command)
    );
}

/// The config of a command, which sets the decode limits too; its warnings are said. `Err` = the exit status when blik
/// refuses it.
fn config_of(path: Option<&Path>) -> Result<blik_core::config::LoadedConfig, i32> {
    let loaded = blik_core::config::load(path);
    for w in &loaded.warnings {
        eprintln!("blik: {w}");
    }
    match crate::config_stop::refused(&loaded) {
        Some(code) => Err(code),
        None => Ok(loaded),
    }
}

/// `blik pack`; returns the process exit code.
pub fn run_pack(args: &mut Words, config_path: Option<&Path>) -> i32 {
    use blik_core::pack::{self, Kind};
    let (mut kind, mut out, mut recursive, mut verbose) = (None, None, false, false);
    let mut inputs = Vec::new();
    let usage = |e: &str| {
        refuse("pack", e);
        2
    };
    loop {
        let a = match args.flag_after(&mut inputs) {
            Ok(Some(a)) => a,
            Ok(None) => break,
            Err(e) => return usage(&e),
        };
        match a.as_str() {
            "-h" | "--help" => {
                print_text!("{PACK_USAGE}");
                return 0;
            }
            "--cbz" | "--pdf" => {
                let k = if a == "--cbz" { Kind::Cbz } else { Kind::Pdf };
                if kind.is_some_and(|old| old != k) {
                    return usage("--cbz or --pdf, not both");
                }
                kind = Some(k);
            }
            "-o" | "--out" => match args.value() {
                Some(v) => out = Some(PathBuf::from(v)),
                None => return usage("-o needs a DIR"),
            },
            "-r" | "--recursive" => recursive = true,
            "-v" | "--verbose" => verbose = true,
            s => return usage(&words::unknown(s, None)),
        }
    }
    let Some(kind) = kind else {
        return usage("--cbz or --pdf is required");
    };
    let Some(out) = out else {
        return usage("-o DIR is required (pack never writes next to its sources)");
    };
    if out.exists() && !out.is_dir() {
        return usage(&format!("-o {}: not a folder", out.display()));
    }
    if inputs.is_empty() {
        return usage("no INPUT given");
    }
    // its limits hold here too (T-575): `[perf] decode_max_mb`
    if let Err(code) = config_of(config_path) {
        return code;
    }
    let archives = match pack::plan(&inputs, recursive) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("blik pack: {e}");
            return 2;
        }
    };
    let (mut written, mut pages, mut bytes, mut decoded, mut failed) = (0, 0, 0u64, 0, 0);
    for a in &archives {
        match pack::write(kind, a, &out) {
            Ok(w) => {
                if verbose {
                    println!("{} ({} pages)", w.dest.display(), w.pages);
                }
                written += 1;
                pages += w.pages;
                bytes += w.bytes;
                decoded += w.decoded;
            }
            Err(e) => {
                eprintln!("blik pack: {}: {e}", a.name.display());
                failed += 1;
            }
        }
    }
    let mut line = format!(
        "pack: {written} {} written ({pages} pages, {:.1} MB), {failed} failed",
        kind.ext(),
        bytes as f64 / (1024.0 * 1024.0)
    );
    if kind == Kind::Pdf && decoded > 0 {
        line.push_str(&format!(
            "; {decoded} page{} decoded (not JPEG, or a mirrored orientation)",
            if decoded == 1 { "" } else { "s" }
        ));
    }
    println!("{line}");
    i32::from(failed > 0)
}

pub const SHEET_USAGE: &str =
    "usage: blik sheet -o DIR [--cols N] [--rows N] [--size PX] [--no-labels] [--theme NAME]
                  [--background R,G,B] [--ink R,G,B] [--every SECONDS] [-r] [-v] INPUT...

  Contact sheets: each folder's photos as a grid of upright thumbnails with the file name under
  each, one JPEG per page in DIR ('Holiday-sheet.jpg', or '-sheet-01.jpg', '-02' ... when the
  folder needs more pages). Sources are only read; nothing in DIR is ever replaced.

  INPUT            folders (one set of sheets each) or files (grouped by their folder)
  -o, --out DIR    output folder (required)
  --cols N         thumbnails per row (1-20, default 6)
  --rows N         rows per page (1-50, default 8)
  --size PX        thumbnail box edge in pixels (64-1024, default 256)
  --no-labels      no file names
  --theme NAME     dark (film proof, default) | light (230 grey) | print (white, framed photos)
  --background C   page colour over the theme's: R,G,B (0-255 each) or #rrggbb
  --ink C          name colour over the theme's
  -r, --recursive  every subfolder with photos gets its own sheets, mirrored under DIR
  -j, --jobs N     decodes at once (0 = up to 6)
  -v, --verbose    print each sheet written
  --every SECONDS  a VIDEO's sheet: one frame every SECONDS (default 16 frames evenly spaced)
  A video file given as INPUT gets its own sheet, 'clip-sheet.jpg': frames labelled with their
  time, 4 a row (--cols / --rows / --size are for photos).
  The JPEG quality is [batch] jpeg_quality (85); [sheet] theme / background / ink set the defaults.";

pub const THEME_USAGE: &str = "usage: blik theme NAME
  prints a shipped theme's file: dark | black | grey | high-contrast.
  Your own theme starts as a copy of one:
    mkdir -p ~/.config/blik/themes
    blik theme grey > ~/.config/blik/themes/mine.toml
  Edit its colours, then pick \"theme: mine\" in blik's command list (:), each time you change it.
  [ui] theme = \"mine\" in config.toml starts with it.";

/// `blik theme NAME` (T-494): a shipped theme's file on stdout; returns the process exit code.
pub fn run_theme(args: &[String]) -> i32 {
    let text = |name: &str| {
        let mut all = blik_core::config::THEMES.iter();
        all.find(|(n, _)| *n == name).map(|(_, text)| *text)
    };
    let names = || blik_core::config::THEMES.map(|(n, _)| n).join(" | ");
    match args {
        [a] if a == "-h" || a == "--help" => {
            print_text!("{THEME_USAGE}");
            0
        }
        [name] => match text(name) {
            Some(t) => {
                print_text!("{t}");
                0
            }
            None => {
                refuse("theme", &format!("no shipped theme '{name}': {}", names()));
                2
            }
        },
        _ => {
            refuse("theme", &format!("it takes one NAME: {}", names()));
            2
        }
    }
}

pub const LINK_USAGE: &str = "usage: blik link URL
       blik link on | off
  What the desktop starts for a link in a web page: blik://show?path=PATH opens the folder of the
  file PATH in the file manager, the file marked. PATH is whole, and every sign in it but letters,
  digits and - . _ ~ / is written as %XX.
  Nothing happens until [links] folders in config.toml names the folders a link may lead into.
  on, off: Windows only, where a zip installs nothing: blik.exe, from the folder it is in now,
  answers these links from then on, or no longer. Elsewhere the package's menu entry does it.";

/// `blik link` (T-620, D-520): exactly one word, for a desktop puts a page's text there; returns the process exit code.
pub fn run_link(args: &[String], config_path: Option<&Path>) -> i32 {
    use blik_core::link::{self, No};
    let word = match args {
        [a] if a == "-h" || a == "--help" => {
            print_text!("{LINK_USAGE}");
            return 0;
        }
        [word] => word,
        _ => {
            refuse("link", "it takes one URL");
            return 2;
        }
    };
    if word == "on" || word == "off" {
        return answer_links(word == "on");
    }
    if cfg!(target_os = "macos") {
        eprintln!("blik link: not on macOS yet");
        return 1;
    }
    let loaded = blik_core::config::load(config_path);
    for w in &loaded.warnings {
        eprintln!("blik: {w}");
    }
    let no = match crate::config_stop::refused(&loaded) {
        Some(_) => Err(No::Config),
        None => link::follow(word, &loaded.links),
    };
    let Err(no) = no else {
        return 0;
    };
    let Some(words) = no.words() else {
        refuse("link", "this is no link that blik knows");
        return 2;
    };
    match &no {
        No::Failed(why) => eprint_text!("blik link: {words} ({})", say::line(why)),
        _ => eprintln!("blik link: {words}"),
    }
    link::tell(words);
    1
}

/// `blik link on` and `off`.
#[cfg(windows)]
fn answer_links(on: bool) -> i32 {
    use blik_core::link::registry;
    let done = if on {
        registry::this_program().and_then(|blik| {
            registry::on(&blik)?;
            Ok(format!(
                "{} answers blik:// links now. Name the folders they may lead into: [links] folders in config.toml",
                blik.display()
            ))
        })
    } else {
        registry::off().map(|was| match was {
            true => "blik answers no blik:// links any more".to_string(),
            false => "nothing answers blik:// links here".to_string(),
        })
    };
    match done {
        Ok(said) => {
            println!("blik link: {said}");
            0
        }
        Err(e) => {
            eprint_text!("blik link: {}", say::line(&e));
            1
        }
    }
}

#[cfg(not(windows))]
fn answer_links(_on: bool) -> i32 {
    refuse(
        "link",
        "on and off are for Windows: here the package's menu entry blik-link.desktop answers the links",
    );
    2
}

/// `blik sheet`; returns the process exit code.
pub fn run_sheet(args: &mut Words, config_path: Option<&Path>) -> i32 {
    use blik_core::sheet::{self, Layout};
    let mut layout = Layout::default();
    let (mut out, mut recursive, mut verbose, mut jobs) = (None, false, false, 0usize);
    let mut inputs = Vec::new();
    let (mut theme, mut background, mut ink) = (None, None, None);
    let mut every: Option<f64> = None;
    let usage = |e: &str| {
        refuse("sheet", e);
        2
    };
    loop {
        let a = match args.flag_after(&mut inputs) {
            Ok(Some(a)) => a,
            Ok(None) => break,
            Err(e) => return usage(&e),
        };
        let mut value = |min: u64, max: u64| args.text(&a).and_then(|v| number(&v, min, max, &a));
        let r = match a.as_str() {
            "-h" | "--help" => {
                print_text!("{SHEET_USAGE}");
                return 0;
            }
            "-o" | "--out" => match args.value() {
                Some(v) => {
                    out = Some(PathBuf::from(v));
                    Ok(())
                }
                None => Err("-o needs a DIR".to_string()),
            },
            "--cols" => value(1, 20).map(|n| layout.cols = n as u32),
            "--rows" => value(1, 50).map(|n| layout.rows = n as u32),
            "--size" => value(64, 1024).map(|n| layout.size = n as u32),
            "-j" | "--jobs" => value(0, 64).map(|n| jobs = n as usize),
            "--theme" => args.text(&a).and_then(|v| {
                if sheet::Theme::preset(&v).is_none() {
                    let known = sheet::THEMES.join(" | ");
                    return Err(format!("--theme '{v}': one of {known}"));
                }
                theme = Some(v);
                Ok(())
            }),
            "--background" | "--ink" => args.text(&a).and_then(|v| {
                let rgb = sheet::parse_rgb(&v)
                    .ok_or_else(|| format!("{a} '{v}': R,G,B (0-255 each) or #rrggbb"))?;
                if a == "--ink" {
                    ink = Some(rgb);
                } else {
                    background = Some(rgb);
                }
                Ok(())
            }),
            "--no-labels" => {
                layout.labels = false;
                Ok(())
            }
            "--every" => args.text(&a).and_then(|v| {
                let secs = v.parse().ok().filter(|n| (0.1..=3600.0).contains(n));
                every = Some(secs.ok_or_else(|| format!("--every {v}: seconds, 0.1-3600"))?);
                Ok(())
            }),
            "-r" | "--recursive" => {
                recursive = true;
                Ok(())
            }
            "-v" | "--verbose" => {
                verbose = true;
                Ok(())
            }
            s => Err(words::unknown(s, None)),
        };
        if let Err(e) = r {
            return usage(&e);
        }
    }
    let Some(out) = out else {
        return usage("-o DIR is required (sheet never writes next to its sources)");
    };
    if inputs.is_empty() {
        return usage("no INPUT given");
    }
    let (videos, inputs): (Vec<PathBuf>, Vec<PathBuf>) = inputs
        .into_iter()
        .partition(|p| p.is_file() && blik_core::scan::is_video(p));
    if let Some(e) = videos.iter().find(|p| blik_core::edl::is_edl(p)) {
        // sheet reads one file with ffmpeg; an EDL is ranges of others (T-157, D-211)
        eprintln!(
            "blik sheet: {}: {}",
            e.display(),
            blik_core::edl::NOT_A_FILE
        );
        return 2;
    }
    if every.is_some() && videos.is_empty() {
        return usage("--every is for VIDEO inputs");
    }
    let plan = if inputs.is_empty() {
        Vec::new()
    } else {
        match blik_core::pack::plan(&inputs, recursive) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("blik sheet: {e}");
                return 2;
            }
        }
    };
    let loaded = match config_of(config_path) {
        Ok(l) => l,
        Err(code) => return code,
    };
    layout.theme = loaded.sheet.resolve(theme.as_deref(), background, ink);
    let video_failed = if videos.is_empty() {
        0
    } else {
        video_sheets(
            &videos,
            &out,
            every,
            layout.theme,
            loaded.batch.jpeg_quality,
            verbose,
        )
    };
    if inputs.is_empty() {
        return i32::from(video_failed > 0);
    }
    let s = sheet::write_all(&plan, &layout, loaded.batch.jpeg_quality, &out, jobs);
    if verbose {
        for p in &s.sheets {
            println!("{}", p.display());
        }
    }
    for f in &s.failed {
        eprintln!("blik sheet: {f}");
    }
    let mut line = format!(
        "sheet: {} sheet{} written ({} photos), {} failed",
        s.sheets.len(),
        if s.sheets.len() == 1 { "" } else { "s" },
        s.photos,
        s.failed.len()
    );
    if s.undecodable > 0 {
        line.push_str(&format!(
            "; {} photos did not decode (empty cell, name kept)",
            s.undecodable
        ));
    }
    println!("{line}");
    i32::from(!s.failed.is_empty() || video_failed > 0)
}

/// `blik sheet VIDEO...` (T-120, D-197): one sheet per video in `out`, `<stem>-sheet.jpg`, never
/// over a file. Prints a summary line; returns how many failed.
fn video_sheets(
    videos: &[PathBuf],
    out: &Path,
    every: Option<f64>,
    theme: blik_core::sheet::Theme,
    quality: u8,
    verbose: bool,
) -> usize {
    #[cfg(not(feature = "video"))]
    {
        let _ = (out, every, theme, quality, verbose);
        for v in videos {
            eprintln!(
                "blik sheet: {}: this blik is built without videos",
                v.display()
            );
        }
        videos.len()
    }
    #[cfg(feature = "video")]
    {
        if let Err(e) = std::fs::create_dir_all(out) {
            eprintln!("blik sheet: {}: {e}", out.display());
            return videos.len();
        }
        let (mut written, mut frames, mut empty, mut failed) = (0, 0, 0, 0);
        for v in videos {
            let stem = v.file_stem().unwrap_or_default().to_string_lossy();
            let dest = out.join(format!("{stem}-sheet.jpg"));
            let r = if dest.symlink_metadata().is_ok() {
                Err(format!("{} exists - not written over", dest.display()))
            } else {
                crate::video::write_sheet(v, &dest, every, theme, quality, verbose, &mut |_, _| {})
            };
            match r {
                Ok((n, e)) => {
                    written += 1;
                    frames += n;
                    empty += e;
                    if verbose {
                        println!("{}", dest.display());
                    }
                }
                Err(e) => {
                    failed += 1;
                    eprintln!("blik sheet: {}: {e}", v.display());
                }
            }
        }
        let mut line = format!(
            "sheet: {written} video sheet{} written ({frames} frames), {failed} failed",
            if written == 1 { "" } else { "s" }
        );
        if empty > 0 {
            line.push_str(&format!("; {empty} frames did not come (empty cells)"));
        }
        println!("{line}");
        failed
    }
}

/// The usage text of a produce command.
fn usage(sub: &str) -> &'static str {
    match sub {
        "strip" | "orient" | "optimize" | "recompress" => FIX_USAGE,
        _ => USAGE,
    }
}

/// Run `blik <sub> <args>`; returns the process exit code.
pub fn run(sub: &str, args: &mut Words, config_path: Option<&Path>) -> i32 {
    let (job, verbose) = match parse(sub, args, config_path) {
        Ok(Some(job)) => job,
        Ok(None) => {
            print_text!("{}", usage(sub));
            return 0;
        }
        Err(e) => {
            refuse(sub, &e);
            return 2;
        }
    };
    // the decoder (JPEG XL's module and its libjxl, T-347, DESIGN 37) and `cjxl` before any file is
    // touched; their absence is the system's, so exit 1 and no usage text
    if let Op::Recompress { restore } = job.op {
        if let Err(e) = blik_core::recompress::ready(restore) {
            eprintln!("blik {sub}: {e}");
            return 1;
        }
    }
    let items = match batch::plan(&job) {
        Ok(items) => items,
        Err(e) => {
            eprintln!("blik {sub}: {e}");
            return 2;
        }
    };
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

/// Parse the flags over the config defaults: the job, and whether `-v` was among them. `Ok(None)` = `--help`.
fn parse(
    sub: &str,
    args: &mut Words,
    config_path: Option<&Path>,
) -> Result<Option<(Job, bool)>, String> {
    let loaded = config_of(config_path).unwrap_or_else(|code| std::process::exit(code));
    let cfg = loaded.batch;
    let mut out: Option<PathBuf> = None;
    let mut inputs = Vec::new();
    let mut recursive = false;
    let mut to: Option<Format> = None;
    let mut quality: Option<u8> = None;
    let mut metadata = cfg.metadata;
    let mut first_frame = false;
    let mut srgb = false;
    let mut lossless = false;
    let mut jobs = cfg.jobs;
    let mut size: Option<(u32, u32)> = None;
    let mut fill: Option<(u32, u32)> = None;
    let mut max_bytes: Option<u64> = None;
    let mut gps_only = false;
    let mut allow_lossy = false;
    let mut progressive = false;
    let mut level = 2u8;
    let mut restore = false;
    // flags that only shrink / convert understand, for strip / orient's refusal
    let mut encoder_flag: Option<String> = None;
    let mut verbose = false;
    while let Some(a) = args.flag_after(&mut inputs)? {
        let a = a.as_str();
        let mut value = |flag: &str| args.text(flag);
        if matches!(
            a,
            "--first-frame"
                | "--srgb"
                | "--lossless"
                | "--to"
                | "--quality"
                | "--metadata"
                | "--size"
                | "--fill"
                | "--max-size"
        ) {
            encoder_flag.get_or_insert_with(|| a.to_string());
        }
        match a {
            "-h" | "--help" => return Ok(None),
            "-o" | "--out" => {
                let dir = args.value().ok_or("-o needs a value")?;
                out = Some(PathBuf::from(dir));
            }
            "--gps-only" if sub == "strip" => gps_only = true,
            "--allow-lossy" if sub == "orient" => allow_lossy = true,
            "--progressive" if sub == "optimize" => progressive = true,
            "--level" if sub == "optimize" => level = number(&value(a)?, 0, 6, a)? as u8,
            "--restore" if sub == "recompress" => restore = true,
            "-r" | "--recursive" => recursive = true,
            "-v" | "--verbose" => verbose = true,
            "--first-frame" => first_frame = true,
            "--srgb" => srgb = true,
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
            s => return Err(words::unknown(s, None)),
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
        "strip" | "orient" | "optimize" | "recompress" => {
            if let Some(flag) = encoder_flag {
                return Err(format!(
                    "{flag} is a shrink / convert option ({sub} never re-encodes by choice)"
                ));
            }
            match sub {
                "strip" => Op::Strip { gps_only },
                "orient" => Op::Orient {
                    lossy_quality: allow_lossy.then_some(loaded.edit_jpeg_fallback_quality),
                },
                // `ready` runs in `run`: a missing library or tool is no usage error (exit 1, T-347)
                "recompress" => Op::Recompress { restore },
                _ => Op::Optimize { progressive, level },
            }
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
    if to == Some(Format::Avif) && !blik_core::encode::AVIF_OUT {
        return Err(blik_core::encode::NOTE_NO_AVIF.into());
    }
    if lossless && to != Some(Format::Webp) {
        return Err("--lossless applies to --to webp".into());
    }
    let job = Job {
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
        srgb,
        jobs,
    };
    Ok(Some((job, verbose)))
}

pub const ORGANIZE_USAGE: &str =
    "usage: blik rename      [-r] [--apply] [--mtime-fallback] [-v] INPUT...
       blik datefolders [-r] [--apply] [--to ROOT] [--mtime-fallback] [-v] INPUT...
       blik fixext      [-r] [--apply] [-v] INPUT...
       blik rawsplit    [-r] [--apply] [-v] INPUT...
       blik undo [LOG]

  Organize images in place by their capture date (EXIF DateTimeOriginal). WITHOUT --apply
  nothing changes: the plan and its counts are printed. Nothing is ever replaced; companion
  files (xmp, json, the RAW of a pair) move with their image. Every --apply writes an undo
  log and prints its path; `blik undo` reverses the newest one (or the LOG given).

  rename           20261007_143205_P1260112.jpg ([organize] rename_pattern: the date, {name},
                   {make} {model} {lens} from EXIF, {n} a counter, {genre} the genre plugin)
  datefolders      INPUT/2026/2026-10-07/P1260112.jpg ([organize] folder_pattern)
  fixext           a PNG named photo.jpg becomes photo.png (the bytes decide; .JPG -> .PNG)
  rawsplit         the RAW of a RAW+JPEG pair moves into RAW/: shot.jpg stays, RAW/shot.CR2
  -r, --recursive  folders include their subfolders
  --to ROOT        datefolders: build the date tree under ROOT instead of each input folder
  --mtime-fallback files without a capture date use their modification time (else skipped)
  -v, --verbose    list every planned move (the dry run shows the first 20)";

/// `blik rename` / `blik datefolders`; returns the exit code.
pub fn run_organize(sub: &str, args: &mut Words, config_path: Option<&Path>) -> i32 {
    use blik_core::organize;
    let fail = |e: String| {
        refuse(sub, &e);
        2
    };
    let mut recursive = false;
    let mut apply = false;
    let mut mtime_fallback = false;
    let mut verbose = false;
    let mut root: Option<PathBuf> = None;
    let mut inputs = Vec::new();
    loop {
        let a = match args.flag_after(&mut inputs) {
            Ok(Some(a)) => a,
            Ok(None) => break,
            Err(e) => return fail(e),
        };
        match a.as_str() {
            "-h" | "--help" => {
                print_text!("{ORGANIZE_USAGE}");
                return 0;
            }
            "-r" | "--recursive" => recursive = true,
            "--apply" => apply = true,
            "--mtime-fallback" if matches!(sub, "rename" | "datefolders") => mtime_fallback = true,
            "-v" | "--verbose" => verbose = true,
            "--to" if sub == "datefolders" => match args.value() {
                Some(v) => root = Some(absolute(Path::new(&v))),
                None => return fail("--to needs a folder".into()),
            },
            s => return fail(words::unknown(s, None)),
        }
    }
    let inputs: Vec<PathBuf> = inputs.iter().map(|p| absolute(p)).collect();
    if inputs.is_empty() {
        return fail("no INPUT given".into());
    }
    let loaded = match config_of(config_path) {
        Ok(l) => l,
        Err(code) => return code,
    };
    let kind = match sub {
        "rename" => organize::Kind::Rename {
            pattern: loaded.organize_rename_pattern.clone(),
        },
        "fixext" => organize::Kind::FixExt,
        "rawsplit" => organize::Kind::RawSplit,
        _ => organize::Kind::DateFolders {
            pattern: loaded.organize_folder_pattern.clone(),
            root,
        },
    };
    let mut items = Vec::new();
    for input in &inputs {
        if input.is_dir() {
            let files = blik_core::scan_dir_with(input, recursive);
            if files.is_empty() {
                return fail(format!("no images in {}", input.display()));
            }
            items.extend(files.into_iter().map(|path| organize::Input {
                path,
                base: input.clone(),
            }));
        } else if input.is_file() {
            let base = input.parent().unwrap_or(Path::new("/")).to_path_buf();
            items.push(organize::Input {
                path: input.clone(),
                base,
            });
        } else {
            return fail(format!("not found: {}", input.display()));
        }
    }
    let genre_wanted =
        matches!(&kind, organize::Kind::Rename { pattern } if organize::wants_genre(pattern));
    if genre_wanted && !(loaded.plugins_wasm && loaded.plugins_genre) {
        return fail("{genre} in [organize] rename_pattern needs the genre plugin, which is off ([plugins] wasm, genre)".into());
    }
    #[cfg(not(feature = "wasm"))]
    if genre_wanted {
        return fail("{genre} in [organize] rename_pattern needs a build with plugins (cargo feature `wasm`)".into());
    }
    #[cfg(feature = "wasm")]
    let runtime = if genre_wanted {
        match blik_core::plugin::Runtime::new() {
            Ok(rt) => Some(rt),
            Err(e) => return fail(format!("the genre plugin: {e}")),
        }
    } else {
        None
    };
    #[cfg(feature = "wasm")]
    let genre = |fields: &str| -> Result<String, String> {
        match &runtime {
            Some(rt) => rt.genre(fields).map(|o| o.value).map_err(|e| e.to_string()),
            None => Ok(String::new()),
        }
    };
    #[cfg(feature = "wasm")]
    let genre_fn: Option<organize::GenreFn> = genre_wanted.then_some(&genre as organize::GenreFn);
    #[cfg(not(feature = "wasm"))]
    let genre_fn: Option<organize::GenreFn> = None;
    let plan = organize::plan_with(
        &items,
        &kind,
        mtime_fallback,
        &loaded.cull_companions,
        genre_fn,
    );
    if let Some(e) = &plan.genre_error {
        eprintln!(
            "blik {sub}: the genre plugin gave no word for {} images (they are skipped): {e}",
            plan.no_genre
        );
    }
    let companions = plan.moves.iter().filter(|m| m.companion).count();
    let reasons = match sub {
        "fixext" => format!(
            "extension already right {}, unknown format {}",
            plan.in_place, plan.unknown
        ),
        "rawsplit" => format!("no RAW partner {}", plan.in_place),
        _ => format!(
            "no capture date {}, already {} {}",
            plan.undated,
            if sub == "rename" { "named" } else { "in place" },
            plan.in_place
        ),
    };
    let skipped = format!(
        "{} skipped ({reasons}{}{}{}{})",
        plan.undated
            + plan.in_place
            + plan.not_utf8
            + plan.unknown
            + plan.no_genre
            + plan.linked
            + plan.outside,
        if plan.not_utf8 > 0 {
            format!(", non-UTF-8 name {}", plan.not_utf8)
        } else {
            String::new()
        },
        if plan.no_genre > 0 {
            format!(", no genre {}", plan.no_genre)
        } else {
            String::new()
        },
        if plan.linked > 0 {
            format!(", its folder is a link {}", plan.linked)
        } else {
            String::new()
        },
        if plan.outside > 0 {
            format!(", its name leads out of the folder {}", plan.outside)
        } else {
            String::new()
        }
    );
    if !apply {
        let shown = if verbose { plan.moves.len() } else { 20 };
        for m in plan.moves.iter().take(shown) {
            println!("  {}", describe(&m.from, &m.to));
        }
        if plan.moves.len() > shown {
            println!("  ... and {} more (-v lists all)", plan.moves.len() - shown);
        }
        println!(
            "{sub}: {} images to move (+{companions} companion files), {skipped} - dry run, nothing changed; add --apply",
            plan.images
        );
        return 0;
    }
    if plan.moves.is_empty() {
        println!("{sub}: nothing to do, {skipped}");
        return 0;
    }
    let Some(dir) = organize::log_dir() else {
        return fail("no state folder for the undo log (set XDG_STATE_HOME or HOME)".into());
    };
    let log = organize::new_log_path(&dir, sub);
    match organize::apply(&plan, &log, sub) {
        Ok(done) => {
            for (p, e) in &done.failed {
                eprintln!("blik {sub}: {}: {e}", p.display());
            }
            if verbose {
                for m in &plan.moves {
                    println!("  {}", describe(&m.from, &m.to));
                }
            }
            println!(
                "{sub}: {} files moved ({} images + companions), {} failed, {skipped}; undo log {} (`blik undo` reverses it)",
                done.moved,
                plan.images,
                done.failed.len(),
                log.display()
            );
            if done.failed.is_empty() {
                0
            } else {
                1
            }
        }
        Err(e) => {
            eprintln!("blik {sub}: {e}");
            1
        }
    }
}

/// `blik undo [LOG]`; returns the exit code.
pub fn run_undo(args: &[String]) -> i32 {
    use blik_core::organize;
    // the one command that changes files and needs no flag for it: `blik *` must not start it (T-563)
    if words::stands_here("undo".as_ref()) {
        eprintln!(
            "blik undo: a file here has that name, so `blik *` reads as this command: ./undo opens the file, \
             and to undo, start blik in another folder"
        );
        return 2;
    }
    let log = match args {
        [] => {
            let Some(dir) = organize::log_dir() else {
                eprintln!("blik undo: no state folder (set XDG_STATE_HOME or HOME)");
                return 2;
            };
            match organize::newest_log(&dir) {
                Some(l) => l,
                None => {
                    println!(
                        "blik undo: nothing to undo (no organize log in {})",
                        dir.display()
                    );
                    return 0;
                }
            }
        }
        [a] if a == "-h" || a == "--help" => {
            print_text!("{ORGANIZE_USAGE}");
            return 0;
        }
        [l] => PathBuf::from(l),
        _ => {
            refuse("undo", "one LOG at most");
            return 2;
        }
    };
    match organize::undo(&log) {
        Ok(u) => {
            for (p, e) in &u.refused {
                eprintln!("blik undo: {}: {e}", p.display());
            }
            println!(
                "undo: {} restored, {} already back, {} refused, {} folders removed; {}",
                u.restored,
                u.already,
                u.refused.len(),
                u.dirs_removed,
                if u.complete {
                    format!("{} is done", log.display())
                } else {
                    format!(
                        "{} kept - run `blik undo` again after fixing the refused files",
                        log.display()
                    )
                }
            );
            if u.refused.is_empty() {
                0
            } else {
                1
            }
        }
        Err(e) => {
            eprintln!("blik undo: {e}");
            1
        }
    }
}

/// `from -> to`, the target shown relative to the source's folder when it lies under it.
fn describe(from: &Path, to: &Path) -> String {
    let base = from.parent().unwrap_or(Path::new(""));
    let to_rel = to.strip_prefix(base).unwrap_or(to);
    format!("{} -> {}", from.display(), to_rel.display())
}

fn absolute(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

fn number(s: &str, min: u64, max: u64, flag: &str) -> Result<u64, String> {
    match s.parse::<u64>() {
        Ok(n) if (min..=max).contains(&n) => Ok(n),
        _ => Err(format!("{flag} {s}: a number {min}-{max}")),
    }
}

/// `N` (a square N x N) or `WxH`, each side 1-65535.
pub(crate) fn dims(s: &str, flag: &str) -> Result<(u32, u32), String> {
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

pub const INSPECT_USAGE: &str = "usage: blik check [-r] [-j N] INPUT...
       blik stats [-r] INPUT...
       blik dupes [-r] [-j N] [--threshold N] [--json] INPUT...
       (each also takes --files-from FILE|- [-0] instead of / besides INPUT)

  Read-only: nothing is written, moved or deleted. INPUT = image files and folders.

  check    decode every file and walk its structure; damaged files and warnings are printed
           with their paths, then one summary line. Exit 1 when anything is damaged or
           unreadable. JPEG (via libjpeg-turbo), PNG and GIF damage is found anywhere in the
           file; for WebP, AVIF / HEIC, TIFF and BMP only a cut-off file or a broken header -
           damage inside their picture data cannot be detected (no checksum)
  stats    what the files are, from headers and EXIF only (fast): formats, sizes, pixel and
           date ranges, photos per day, cameras, lenses, ISO / focal length / aperture.
           Counts only - no file names
  dupes    duplicate images: exact (the same bytes) and near (the same picture re-encoded,
           resized, converted or slightly cropped, by a 64-bit picture fingerprint). Prints
           each group's paths, then one summary line. Report only - nothing is deleted

  -r, --recursive      folders include their subfolders
  -j, --jobs N         check: files at once (0 = up to 4); dupes: decodes at once (0 = up to 6)
  --threshold N        dupes: how different a near duplicate may be, in bits of 64 (0-32,
                       default 4; 0 = identical fingerprints, 6 and up starts joining
                       burst shots)
  --json               dupes: one JSON object per group per line (absolute paths); the
                       summary goes to stderr
  --files-from FILE    read more INPUT paths from FILE (`-` = stdin), one per line
  -0, --null           with --files-from: the paths are NUL-separated (find -print0)";

/// `blik check` / `blik stats` / `blik dupes`; returns the process exit code.
pub fn run_inspect(sub: &str, args: &mut Words, config_path: Option<&Path>) -> i32 {
    let mut recursive = false;
    let mut jobs = 0usize;
    let mut threshold = blik_core::dupes::DEFAULT_THRESHOLD;
    let mut json = false;
    let mut files_from: Option<String> = None;
    let mut nul = false;
    let mut inputs = Vec::new();
    loop {
        let a = match args.flag_after(&mut inputs) {
            Ok(Some(a)) => a,
            Ok(None) => break,
            Err(e) => return inspect_usage(sub, &e),
        };
        let mut value = |min, max| args.text(&a).and_then(|v| number(&v, min, max, &a));
        match a.as_str() {
            "-h" | "--help" => {
                print_text!("{INSPECT_USAGE}");
                return 0;
            }
            "-r" | "--recursive" => recursive = true,
            "-j" | "--jobs" if sub != "stats" => match value(0, 64) {
                Ok(n) => jobs = n as usize,
                Err(e) => return inspect_usage(sub, &e),
            },
            "--threshold" if sub == "dupes" => match value(0, 32) {
                Ok(n) => threshold = n as u32,
                Err(e) => return inspect_usage(sub, &e),
            },
            "--json" if sub == "dupes" => json = true,
            "--files-from" => match args.text(&a) {
                Ok(v) => files_from = Some(v),
                Err(e) => return inspect_usage(sub, &e),
            },
            "-0" | "--null" => nul = true,
            s => return inspect_usage(sub, &words::unknown(s, None)),
        }
    }
    if nul && files_from.is_none() {
        return inspect_usage(sub, "-0 goes with --files-from");
    }
    if let Some(src) = &files_from {
        match read_path_list(src, nul) {
            Ok(list) => inputs.extend(list),
            Err(e) => {
                eprintln!("blik {sub}: --files-from {src}: {e}");
                return 2;
            }
        }
    }
    if inputs.is_empty() {
        return inspect_usage(sub, "no INPUT given");
    }
    if let Err(code) = config_of(config_path) {
        return code;
    }
    let files = match blik_core::check::expand(&inputs, recursive) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("blik {sub}: {e}");
            return 2;
        }
    };
    if sub == "stats" {
        print_text!("{}", blik_core::stats::gather(&files).render());
        return 0;
    }
    if sub == "dupes" {
        use blik_core::dupes::{self, Group};
        let report = dupes::find(&files, threshold, jobs);
        for g in &report.groups {
            if json {
                println!("{}", dupes::json_line(g));
                continue;
            }
            match g {
                Group::Exact(f) => {
                    println!("exact ({} files, {} bytes each):", f.len(), f[0].bytes)
                }
                Group::Near {
                    max_distance,
                    files,
                } => {
                    println!(
                        "near ({} files, distance up to {max_distance}):",
                        files.len()
                    )
                }
            }
            for f in g.files() {
                println!("  {}", f.path.display());
            }
        }
        if json {
            eprintln!("{}", report.line());
        } else {
            println!("{}", report.line());
        }
        return 0;
    }
    let summary = blik_core::check::run(&files, jobs, &|path, verdict| {
        use blik_core::check::Verdict;
        match verdict {
            Verdict::Damaged(why) => eprintln!("damaged: {}: {why}", path.display()),
            Verdict::Warn(why) => eprintln!("warning: {}: {why}", path.display()),
            Verdict::Unsupported(why) => eprintln!("not checked: {}: {why}", path.display()),
            Verdict::Ok => {}
        }
    });
    println!("{}", summary.line());
    if summary.damaged + summary.unreadable > 0 {
        1
    } else {
        0
    }
}

/// The paths of `--files-from` (`-` = stdin): one per line, or NUL-separated with `-0`; empty
/// entries are skipped, a CR before a newline is kept (it can be part of a Linux file name).
fn read_path_list(src: &str, nul: bool) -> Result<Vec<PathBuf>, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    if src == "-" {
        std::io::stdin()
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
    } else {
        bytes = std::fs::read(src).map_err(|e| e.to_string())?;
    }
    let sep = if nul { 0 } else { b'\n' };
    bytes
        .split(|b| *b == sep)
        .map(|p| match p {
            // a list written on Windows ends its lines with CR LF, and no name there holds a CR
            [name @ .., b'\r'] if cfg!(windows) => name,
            _ => p,
        })
        .filter(|p| !p.is_empty())
        .map(|p| {
            blik_core::os::name_of(p.to_vec())
                .map(PathBuf::from)
                .ok_or_else(|| format!("no path: {}", String::from_utf8_lossy(p)))
        })
        .collect()
}

fn inspect_usage(sub: &str, e: &str) -> i32 {
    refuse(sub, e);
    2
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
