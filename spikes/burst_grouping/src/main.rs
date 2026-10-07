//! Spike S11 (D-058, D-086): burst / similar grouping by capture-time gap + a perceptual hash.
//!
//! `generate DIR`  writes synthetic bursts: JPEGs with EXIF DateTimeOriginal + SubSecTimeOriginal,
//!                 and `truth.txt` (file name -> burst id). Some bursts are re-shoots of the previous
//!                 subject 0.15 - 1.5 s later - as close as two frames of one burst - so the time
//!                 gap alone cannot split them; only the hash can.
//! `run DIR [--fps N]`  groups the images and sweeps gap x hash threshold x compare mode.
//!                 Capture time: EXIF when every file has it, else the file's index / fps on one
//!                 continuous timeline (extracted video frames). Truth: truth.txt, else the name
//!                 up to the first `_` (the extraction prefix `v01s2`).
//!
//! OUTPUT GUARD: stdout carries only `label key=number ...` lines built from fixed literals and
//! numbers - never a file name, path or EXIF string. Errors on stderr are path-free too.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};

const W: u32 = 480;
const H: u32 = 320;
const GAPS: [f64; 4] = [0.5, 1.0, 2.0, 5.0];
const THRESHOLDS: [u32; 9] = [4, 6, 8, 10, 12, 14, 16, 20, 24];
/// PASS budget for the synthetic set: no false merge, at most this many extra groups per burst.
const MAX_SPLIT_PCT: f64 = 5.0;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("generate") if args.len() == 2 => generate(Path::new(&args[1])),
        Some("run") if args.len() == 2 => run(Path::new(&args[1]), 30.0),
        Some("run") if args.len() == 4 && args[2] == "--fps" => match args[3].parse::<f64>() {
            Ok(fps) if fps > 0.0 => run(Path::new(&args[1]), fps),
            _ => Err("--fps wants a positive number".into()),
        },
        _ => Err("usage: blik-burst-spike generate DIR | run DIR [--fps N]".into()),
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(2);
    }
}

// ---------------------------------------------------------------- synthetic bursts

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    fn sign(&mut self) -> f64 {
        if self.next() & 1 == 0 {
            -1.0
        } else {
            1.0
        }
    }
}

#[derive(Clone)]
struct Shape {
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    color: [f64; 3],
    rect: bool,
}

impl Shape {
    fn random(rng: &mut Rng, small: bool) -> Shape {
        let (lo, hi) = if small { (8.0, 22.0) } else { (25.0, 110.0) };
        Shape {
            cx: rng.range(0.0, W as f64),
            cy: rng.range(0.0, H as f64),
            rx: rng.range(lo, hi),
            ry: rng.range(lo, hi),
            color: [
                rng.range(0.0, 255.0),
                rng.range(0.0, 255.0),
                rng.range(0.0, 255.0),
            ],
            rect: rng.unit() < 0.4,
        }
    }
    fn covers(&self, u: f64, v: f64) -> bool {
        let (du, dv) = ((u - self.cx) / self.rx, (v - self.cy) / self.ry);
        if self.rect {
            du.abs() <= 1.0 && dv.abs() <= 1.0
        } else {
            du * du + dv * dv <= 1.0
        }
    }
}

#[derive(Clone)]
struct Scene {
    c0: [f64; 3],
    c1: [f64; 3],
    angle: f64,
    texture: [f64; 3],
    shapes: Vec<Shape>,
}

impl Scene {
    fn random(rng: &mut Rng) -> Scene {
        let n = 3 + (rng.next() % 6) as usize;
        Scene {
            c0: [
                rng.range(0.0, 255.0),
                rng.range(0.0, 255.0),
                rng.range(0.0, 255.0),
            ],
            c1: [
                rng.range(0.0, 255.0),
                rng.range(0.0, 255.0),
                rng.range(0.0, 255.0),
            ],
            angle: rng.range(0.0, std::f64::consts::TAU),
            texture: [
                rng.range(5.0, 25.0),
                rng.range(0.02, 0.09),
                rng.range(0.02, 0.09),
            ],
            shapes: (0..n).map(|_| Shape::random(rng, false)).collect(),
        }
    }
}

/// Where the camera points: zoom around the centre and an offset in scene pixels.
#[derive(Clone, Copy)]
struct View {
    zoom: f64,
    ox: f64,
    oy: f64,
}

fn render(
    scene: &Scene,
    view: View,
    mover: &Shape,
    brightness: f64,
    rng: &mut Rng,
) -> image::RgbImage {
    let (cos, sin) = (scene.angle.cos(), scene.angle.sin());
    image::RgbImage::from_fn(W, H, |x, y| {
        let u = (x as f64 - W as f64 / 2.0) / view.zoom + W as f64 / 2.0 + view.ox;
        let v = (y as f64 - H as f64 / 2.0) / view.zoom + H as f64 / 2.0 + view.oy;
        let t = ((u * cos + v * sin) / W as f64).rem_euclid(1.0);
        let tex = scene.texture[0] * (u * scene.texture[1]).sin() * (v * scene.texture[2]).sin();
        let mut c = [0.0; 3];
        for (i, ch) in c.iter_mut().enumerate() {
            *ch = scene.c0[i] + (scene.c1[i] - scene.c0[i]) * t + tex;
        }
        for s in scene.shapes.iter().chain(std::iter::once(mover)) {
            if s.covers(u, v) {
                c = s.color;
            }
        }
        let noise = rng.range(-5.0, 5.0);
        image::Rgb(c.map(|ch| (ch * brightness + noise).clamp(0.0, 255.0) as u8))
    })
}

fn generate(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("cannot create the output folder: {e}"))?;
    let mut rng = Rng(0x5eed_b11c_0011_2026);
    let mut truth = String::new();
    // `last` = the capture time of the newest frame written; a burst starts a gap after it.
    let mut last = 1_700_000_000.0_f64;
    let mut prev: Option<(Scene, View)> = None;
    let (mut frames_total, mut reshoots) = (0, 0);
    for burst in 0..60 {
        let reshoot = prev.is_some() && rng.unit() < 0.3;
        let (scene, view) = match (&prev, reshoot) {
            (Some((scene, view)), true) => {
                // Same subject, new framing: zoomed in or panned, and the biggest thing moved.
                reshoots += 1;
                let mut scene = scene.clone();
                let mut view = *view;
                if rng.unit() < 0.5 {
                    view.zoom *= rng.range(1.15, 1.35);
                } else {
                    view.ox += rng.sign() * rng.range(40.0, 70.0);
                    view.oy += rng.sign() * rng.range(0.0, 30.0);
                }
                if let Some(big) = scene
                    .shapes
                    .iter_mut()
                    .max_by(|a, b| (a.rx * a.ry).total_cmp(&(b.rx * b.ry)))
                {
                    big.cx += rng.sign() * rng.range(60.0, 120.0);
                }
                (scene, view)
            }
            _ => (
                Scene::random(&mut rng),
                View {
                    zoom: 1.0,
                    ox: 0.0,
                    oy: 0.0,
                },
            ),
        };
        let mut t = last
            + if reshoot {
                rng.range(0.15, 1.5)
            } else {
                rng.range(3.0, 60.0)
            };
        let frames = if rng.unit() < 0.15 {
            1
        } else {
            2 + rng.next() % 9
        };
        let mut mover = Shape::random(&mut rng, true);
        let (vx, vy) = (
            rng.sign() * rng.range(4.0, 12.0),
            rng.sign() * rng.range(0.0, 8.0),
        );
        for f in 0..frames {
            let jitter = View {
                zoom: view.zoom,
                ox: view.ox + rng.range(-6.0, 6.0),
                oy: view.oy + rng.range(-6.0, 6.0),
            };
            let brightness = rng.range(0.95, 1.05);
            let img = render(&scene, jitter, &mover, brightness, &mut rng);
            let mut jpeg = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
                .encode_image(&img)
                .map_err(|e| format!("jpeg encode: {e}"))?;
            let jpeg = with_exif_time(&jpeg, t);
            let name = format!("b{burst:03}_{f:02}.jpg");
            fs::write(dir.join(&name), jpeg).map_err(|e| format!("write: {e}"))?;
            truth.push_str(&format!("{name} {burst}\n"));
            mover.cx += vx;
            mover.cy += vy;
            last = t;
            t += rng.range(0.08, 0.35);
            frames_total += 1;
        }
        prev = Some((scene, view));
    }
    fs::write(dir.join("truth.txt"), truth).map_err(|e| format!("write truth: {e}"))?;
    println!("generated bursts=60 reshoots={reshoots} frames={frames_total}");
    Ok(())
}

/// The JPEG with an APP1 Exif segment after SOI: IFD0 -> Exif IFD with DateTimeOriginal (`t`'s
/// civil time, UTC) and SubSecTimeOriginal (milliseconds).
fn with_exif_time(jpeg: &[u8], t: f64) -> Vec<u8> {
    let secs = t.floor() as i64;
    let millis = (((t - t.floor()) * 1000.0).round() as u32).min(999);
    let (y, mo, d, h, mi, s) = civil(secs);
    let datetime = format!("{y:04}:{mo:02}:{d:02} {h:02}:{mi:02}:{s:02}\0");
    let subsec = format!("{millis:03}\0");
    let mut tiff: Vec<u8> = b"II*\0".to_vec();
    tiff.extend(8u32.to_le_bytes());
    // IFD0 at 8: one entry (ExifIFDPointer), then next-IFD 0 -> the Exif IFD starts at 26.
    tiff.extend(1u16.to_le_bytes());
    entry(&mut tiff, 0x8769, 4, 1, 26);
    tiff.extend(0u32.to_le_bytes());
    // Exif IFD at 26: two entries, next-IFD 0 -> the DateTimeOriginal text at 26 + 2 + 24 + 4 = 56.
    tiff.extend(2u16.to_le_bytes());
    entry(&mut tiff, 0x9003, 2, 20, 56);
    let mut inline = [0u8; 4];
    inline.copy_from_slice(subsec.as_bytes());
    tiff.extend(0x9291u16.to_le_bytes());
    tiff.extend(2u16.to_le_bytes());
    tiff.extend(4u32.to_le_bytes());
    tiff.extend(inline);
    tiff.extend(0u32.to_le_bytes());
    tiff.extend(datetime.as_bytes());
    let len = (2 + 6 + tiff.len()) as u16;
    let mut out = jpeg[..2].to_vec();
    out.extend([0xFF, 0xE1]);
    out.extend(len.to_be_bytes());
    out.extend(b"Exif\0\0");
    out.extend(tiff);
    out.extend(&jpeg[2..]);
    out
}

fn entry(tiff: &mut Vec<u8>, tag: u16, kind: u16, count: u32, value: u32) {
    tiff.extend(tag.to_le_bytes());
    tiff.extend(kind.to_le_bytes());
    tiff.extend(count.to_le_bytes());
    tiff.extend(value.to_le_bytes());
}

fn civil(secs: i64) -> (i64, i64, i64, i64, i64, i64) {
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, rem / 3600, rem % 3600 / 60, rem % 60)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

// ---------------------------------------------------------------- grouping

/// EXIF DateTimeOriginal + SubSecTimeOriginal as seconds (the time zone does not matter: only
/// differences are used).
fn exif_time(path: &Path) -> Option<f64> {
    let mut reader = BufReader::new(fs::File::open(path).ok()?);
    let exif = exif::Reader::new().read_from_container(&mut reader).ok()?;
    let ascii = |tag| match &exif.get_field(tag, exif::In::PRIMARY)?.value {
        exif::Value::Ascii(v) => v.first().cloned(),
        _ => None,
    };
    let dt = exif::DateTime::from_ascii(&ascii(exif::Tag::DateTimeOriginal)?).ok()?;
    let secs = days_from_civil(dt.year.into(), dt.month.into(), dt.day.into()) * 86_400
        + i64::from(dt.hour) * 3600
        + i64::from(dt.minute) * 60
        + i64::from(dt.second);
    let sub = ascii(exif::Tag::SubSecTimeOriginal)
        .and_then(|b| {
            let digits: String = b
                .iter()
                .take_while(|c| c.is_ascii_digit())
                .map(|&c| c as char)
                .collect();
            format!("0.{digits}").parse::<f64>().ok()
        })
        .unwrap_or(0.0);
    Some(secs as f64 + sub)
}

/// dHash: 9x8 grey thumbnail, one bit per horizontal neighbour pair (left darker than right).
fn dhash(path: &Path) -> Option<u64> {
    let small = image::open(path).ok()?.thumbnail_exact(9, 8).to_luma8();
    let mut hash = 0u64;
    for y in 0..8 {
        for x in 0..8 {
            hash <<= 1;
            if small.get_pixel(x, y)[0] < small.get_pixel(x + 1, y)[0] {
                hash |= 1;
            }
        }
    }
    Some(hash)
}

fn par_map<T: Send>(paths: &[PathBuf], f: impl Fn(&Path) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = paths.len().div_ceil(threads).max(1);
    std::thread::scope(|s| {
        let f = &f;
        let handles: Vec<_> = paths
            .chunks(chunk)
            .map(|c| s.spawn(move || c.iter().map(|p| f(p)).collect::<Vec<T>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("worker panicked"))
            .collect()
    })
}

struct Item {
    time: f64,
    truth: usize,
    hash: u64,
}

/// Group id per item (items sorted by time): a new group when the time gap exceeds `gap` or the
/// hash distance exceeds `thr` - to the previous frame (`anchor == false`, follows slow drift) or
/// to the group's first frame (`anchor == true`, splits drift).
fn group(items: &[Item], gap: f64, thr: u32, anchor: bool) -> Vec<usize> {
    let mut ids = Vec::with_capacity(items.len());
    let mut id = 0;
    let mut first = items.first().map_or(0, |i| i.hash);
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            let prev = &items[i - 1];
            let reference = if anchor { first } else { prev.hash };
            if item.time - prev.time > gap || (item.hash ^ reference).count_ones() > thr {
                id += 1;
                first = item.hash;
            }
        }
        ids.push(id);
    }
    ids
}

struct Score {
    groups: usize,
    merged: usize,
    extra: usize,
}

fn score(items: &[Item], ids: &[usize]) -> Score {
    let mut sets_of_group: HashMap<usize, HashSet<usize>> = HashMap::new();
    let mut groups_of_set: HashMap<usize, HashSet<usize>> = HashMap::new();
    for (item, &g) in items.iter().zip(ids) {
        sets_of_group.entry(g).or_default().insert(item.truth);
        groups_of_set.entry(item.truth).or_default().insert(g);
    }
    Score {
        groups: sets_of_group.len(),
        merged: sets_of_group.values().filter(|s| s.len() > 1).count(),
        extra: groups_of_set.values().map(|g| g.len() - 1).sum(),
    }
}

fn run(dir: &Path, fps: f64) -> Result<(), String> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("cannot read the folder: {e}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png"))
        })
        .collect();
    paths.sort();
    if paths.is_empty() {
        return Err("no .jpg / .jpeg / .png files in the folder".into());
    }
    let truth_file: Option<HashMap<String, String>> =
        fs::read_to_string(dir.join("truth.txt")).ok().map(|t| {
            t.lines()
                .filter_map(|l| {
                    l.split_once(' ')
                        .map(|(a, b)| (a.to_string(), b.to_string()))
                })
                .collect()
        });
    let synthetic = truth_file.is_some();
    let mut set_ids: HashMap<String, usize> = HashMap::new();
    let truths: Vec<usize> = paths
        .iter()
        .map(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            let key = match &truth_file {
                Some(map) => map.get(name).cloned().unwrap_or_default(),
                None => name
                    .split_once('_')
                    .map_or(name, |(prefix, _)| prefix)
                    .to_string(),
            };
            let next = set_ids.len();
            *set_ids.entry(key).or_insert(next)
        })
        .collect();

    let probed = par_map(&paths, |p| (exif_time(p), dhash(p)));
    let use_exif = probed.iter().all(|(t, _)| t.is_some());
    let undecodable = probed.iter().filter(|(_, h)| h.is_none()).count();
    let mut items: Vec<Item> = probed
        .iter()
        .zip(&truths)
        .enumerate()
        .filter_map(|(i, ((t, h), &truth))| {
            Some(Item {
                time: if use_exif { (*t)? } else { i as f64 / fps },
                truth,
                hash: (*h)?,
            })
        })
        .collect();
    items.sort_by(|a, b| a.time.total_cmp(&b.time));
    let span_min = items.last().map_or(0.0, |l| l.time - items[0].time) / 60.0;
    let sets = set_ids.len();
    println!(
        "input frames={} sets={sets} undecodable={undecodable} exif_times={} synthetic={} fps={fps} minutes={span_min:.2}",
        items.len(),
        u8::from(use_exif),
        u8::from(synthetic)
    );

    let mut passing = Vec::new();
    for gap in GAPS {
        for thr in THRESHOLDS {
            for anchor in [false, true] {
                let s = score(&items, &group(&items, gap, thr, anchor));
                let merge_pct = 100.0 * s.merged as f64 / s.groups.max(1) as f64;
                let split_pct = 100.0 * s.extra as f64 / sets.max(1) as f64;
                let splits_per_min = if span_min > 0.0 {
                    s.extra as f64 / span_min
                } else {
                    0.0
                };
                println!(
                    "sweep gap={gap} thr={thr} anchor={} groups={} merged={} merge_pct={merge_pct:.1} extra={} split_pct={split_pct:.1} splits_per_min={splits_per_min:.2}",
                    u8::from(anchor),
                    s.groups,
                    s.merged,
                    s.extra
                );
                let pass = s.merged == 0 && (!synthetic || split_pct <= MAX_SPLIT_PCT);
                if pass {
                    passing.push((gap, thr, anchor, split_pct, splits_per_min));
                }
            }
        }
    }
    // Per gap: the passing pair with the fewest extra groups (ties: the larger threshold, more
    // tolerant), so a gap that splits everything by time alone does not hide the hash's result.
    for gap in GAPS {
        let best = passing
            .iter()
            .filter(|p| p.0 == gap)
            .min_by(|a, b| a.3.total_cmp(&b.3).then(b.1.cmp(&a.1)));
        match best {
            Some(&(_, thr, anchor, split_pct, spm)) => println!(
                "best gap={gap} thr={thr} anchor={} split_pct={split_pct:.1} splits_per_min={spm:.2}",
                u8::from(anchor)
            ),
            None => println!("best gap={gap} none=1"),
        }
    }
    println!(
        "verdict pass={} passing={}",
        u8::from(!passing.is_empty()),
        passing.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_round_trips() {
        for secs in [0_i64, 951_782_400, 1_700_000_000, 4_102_444_799] {
            let (y, m, d, h, mi, s) = civil(secs);
            assert_eq!(
                days_from_civil(y, m, d) * 86_400 + h * 3600 + mi * 60 + s,
                secs
            );
        }
        assert_eq!(civil(951_782_400), (2000, 2, 29, 0, 0, 0));
    }

    #[test]
    fn exif_time_round_trips() {
        let img = image::RgbImage::from_pixel(16, 16, image::Rgb([90, 120, 30]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode_image(&img)
            .unwrap();
        let dir = std::env::temp_dir().join(format!("s11-exif-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("t.jpg");
        fs::write(&p, with_exif_time(&jpeg, 1_700_000_000.25)).unwrap();
        let t = exif_time(&p).unwrap();
        assert!((t - 1_700_000_000.25).abs() < 1e-6, "{t}");
        assert!(dhash(&p).is_some());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn grouping_splits_on_gap_and_hash() {
        let items = [(0.0, 0, 0u64), (0.1, 0, 1), (5.0, 1, 1), (5.1, 2, u64::MAX)]
            .map(|(time, truth, hash)| Item { time, truth, hash });
        let ids = group(&items, 1.0, 8, false);
        assert_eq!(ids, vec![0, 0, 1, 2]);
        let s = score(&items, &ids);
        assert_eq!((s.groups, s.merged, s.extra), (3, 0, 0));
        let s = score(&items, &group(&items, 10.0, 64, false));
        assert_eq!((s.groups, s.merged, s.extra), (1, 1, 0));
    }
}
