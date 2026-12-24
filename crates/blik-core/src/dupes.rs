//! `blik dupes` (T-035, D-092): exact and near-duplicate images, report only.
//!
//! - **Exact**: files of equal size, then equal SipHash of the bytes, confirmed by a byte compare.
//! - **Near**: a 64-bit dHash of the upright picture (D-090, spike S11): shrink to 9x8 grey cells,
//!   one bit per horizontal neighbour pair. Files whose hashes differ in at most `threshold` bits
//!   are joined (union-find). One file per exact group takes part, so an exact copy is never
//!   repeated as a near duplicate.
//!
//! Nothing is moved or deleted. Groups keep the input order; files inside a group too.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::source::Source;
use crate::DecodedImage;

/// The default near-duplicate distance (bits of 64). Measured on generated copies (journal 0077):
/// re-encodes, resizes, format changes and a 3 % crop land at 0-2; a burst neighbour (the view
/// shifted 40 px of 1200) at 6, distinct pictures far higher.
pub const DEFAULT_THRESHOLD: u32 = 4;

/// One file of a group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: PathBuf,
    pub bytes: u64,
    /// The dHash, when the picture decoded.
    pub dhash: Option<u64>,
}

/// A group of duplicates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Group {
    /// Byte-identical files.
    Exact(Vec<File>),
    /// Look-alikes; `max_distance` = the largest distance of a file to the group's first one.
    Near { max_distance: u32, files: Vec<File> },
}

impl Group {
    pub fn files(&self) -> &[File] {
        match self {
            Group::Exact(f) => f,
            Group::Near { files, .. } => files,
        }
    }
}

/// What a run found.
#[derive(Debug, Default)]
pub struct Report {
    pub groups: Vec<Group>,
    pub files: usize,
    /// Files that could not be read at all.
    pub unreadable: usize,
    /// Readable files that did not decode (they still took part in the exact check).
    pub undecodable: usize,
}

impl Report {
    /// The summary line: files, groups, and the bytes the extra exact copies take.
    pub fn line(&self) -> String {
        let exact: Vec<&Group> = self
            .groups
            .iter()
            .filter(|g| matches!(g, Group::Exact(_)))
            .collect();
        let extra: usize = exact.iter().map(|g| g.files().len() - 1).sum();
        let reclaim: u64 = exact
            .iter()
            .map(|g| g.files()[0].bytes * (g.files().len() as u64 - 1))
            .sum();
        let near: Vec<&Group> = self
            .groups
            .iter()
            .filter(|g| matches!(g, Group::Near { .. }))
            .collect();
        let near_files: usize = near.iter().map(|g| g.files().len()).sum();
        let mut s = format!(
            "dupes: {} files, {} exact group{} ({extra} extra cop{}, {}), {} near group{} ({near_files} files)",
            self.files,
            exact.len(),
            if exact.len() == 1 { "" } else { "s" },
            if extra == 1 { "y" } else { "ies" },
            crate::units::bytes(reclaim),
            near.len(),
            if near.len() == 1 { "" } else { "s" },
        );
        if self.undecodable > 0 {
            s.push_str(&format!(
                ", {} not decodable (exact check only)",
                self.undecodable
            ));
        }
        if self.unreadable > 0 {
            s.push_str(&format!(", {} unreadable", self.unreadable));
        }
        s
    }
}

/// The name of the hash definition below (docs/dhash-v1.md, the contract the controller computes
/// too). Any change to a step is a new name, never a silent edit.
pub const DHASH_NAME: &str = "blik-dhash-v1";

/// blik-dhash-v1 of a decoded, upright (EXIF orientation applied) RGBA8 picture. Integer-exact:
/// 1. grey per pixel `y = 299 R + 587 G + 114 B` (Rec.601 x1000), alpha `a` over grey 128:
///    `v = y * a + 128000 * (255 - a)`;
/// 2. 9 columns x 8 rows of cells; column `c` spans x in `[c*W/9, max((c+1)*W/9, c*W/9 + 1))`
///    clipped to W (integer division), rows the same with H and 8; a cell's value is the mean of
///    `v` over its pixels (compared exactly as cross-multiplied sums);
/// 3. bit = cell (r, c) < cell (r, c + 1), for r = 0..8 top to bottom, c = 0..8 left to right;
///    the first bit is the most significant (bit 63). Written as 16 lower-case hex digits.
pub fn dhash(img: &DecodedImage) -> u64 {
    let (w, h) = (img.width as usize, img.height as usize);
    if w == 0 || h == 0 || img.rgba.len() < w * h * 4 {
        return 0;
    }
    let span = |i: usize, n: usize, parts: usize| {
        let a = i * n / parts;
        (a, ((i + 1) * n / parts).max(a + 1).min(n))
    };
    let mut cells = [[(0u64, 0u64); 9]; 8];
    for (r, row) in cells.iter_mut().enumerate() {
        let (y0, y1) = span(r, h, 8);
        for (c, cell) in row.iter_mut().enumerate() {
            let (x0, x1) = span(c, w, 9);
            let (mut sum, mut n) = (0u64, 0u64);
            for y in y0..y1 {
                let line = &img.rgba[(y * w + x0) * 4..(y * w + x1) * 4];
                for p in line.as_chunks::<4>().0 {
                    let grey =
                        299 * u64::from(p[0]) + 587 * u64::from(p[1]) + 114 * u64::from(p[2]);
                    let a = u64::from(p[3]);
                    sum += grey * a + 128_000 * (255 - a);
                    n += 1;
                }
            }
            *cell = (sum, n);
        }
    }
    let mut hash = 0u64;
    for row in &cells {
        for c in 0..8 {
            let ((sl, nl), (sr, nr)) = (row[c], row[c + 1]);
            hash <<= 1;
            if u128::from(sl) * u128::from(nr) < u128::from(sr) * u128::from(nl) {
                hash |= 1;
            }
        }
    }
    hash
}

/// The differing bits of two hashes.
pub fn distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// The near groups of `hashes`: indices joined when `threshold` bits or fewer apart, and through each
/// other (a union-find, so A-B and B-C join A and C), each group in index order, the groups by their
/// first index; a picture near no other is in none. `find` and the viewer's alt+d (T-101) share it.
pub fn near_groups(hashes: &[u64], threshold: u32) -> Vec<Vec<usize>> {
    fn root(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    let mut parent: Vec<usize> = (0..hashes.len()).collect();
    for a in 0..hashes.len() {
        for b in a + 1..hashes.len() {
            if distance(hashes[a], hashes[b]) <= threshold {
                let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                if ra != rb {
                    parent[ra.max(rb)] = ra.min(rb);
                }
            }
        }
    }
    let mut members: HashMap<usize, Vec<usize>> = HashMap::new();
    for k in 0..hashes.len() {
        let r = root(&mut parent, k);
        members.entry(r).or_default().push(k);
    }
    let mut near: Vec<Vec<usize>> = members.into_values().filter(|m| m.len() > 1).collect();
    near.sort_by_key(|m| m[0]);
    near
}

struct Probe {
    bytes: u64,
    sip: u64,
    dhash: Option<u64>,
}

fn probe(path: &Path) -> Option<Probe> {
    let data = crate::os::read_file(path).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut h);
    let dhash = crate::decode::decode(&Source::File(path.to_path_buf()))
        .ok()
        .and_then(|f| f.frames.into_iter().next())
        .map(|f| dhash(&f.image));
    Some(Probe {
        bytes: data.len() as u64,
        sip: h.finish(),
        dhash,
    })
}

fn same_bytes(a: &Path, b: &Path) -> bool {
    match (crate::os::read_file(a), crate::os::read_file(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Find the duplicates among `files` with `jobs` decode workers (0 = up to 6: each decode holds a
/// full picture in memory) and a near `threshold` in bits.
pub fn find(files: &[PathBuf], threshold: u32, jobs: usize) -> Report {
    let workers = match jobs {
        0 => std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(6),
        n => n,
    }
    .clamp(1, files.len().max(1));
    let next = AtomicUsize::new(0);
    let probes: Mutex<Vec<Option<Probe>>> = Mutex::new((0..files.len()).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                while let Some(i) =
                    Some(next.fetch_add(1, Ordering::Relaxed)).filter(|i| *i < files.len())
                {
                    let p = crate::decode::guarded(|| Ok(probe(&files[i])))
                        .ok()
                        .flatten();
                    probes.lock().unwrap_or_else(|e| e.into_inner())[i] = p;
                }
            });
        }
    });
    let probes = probes.into_inner().unwrap_or_else(|e| e.into_inner());
    let mut report = Report {
        files: files.len(),
        ..Report::default()
    };
    let file_of = |i: usize, p: &Probe| File {
        path: files[i].clone(),
        bytes: p.bytes,
        dhash: p.dhash,
    };

    // Exact: (size, SipHash) buckets, then split each bucket by a byte compare with its first file.
    let mut buckets: HashMap<(u64, u64), Vec<usize>> = HashMap::new();
    let mut order: Vec<(u64, u64)> = Vec::new();
    for (i, p) in probes.iter().enumerate() {
        match p {
            None => report.unreadable += 1,
            Some(p) => {
                if p.dhash.is_none() {
                    report.undecodable += 1;
                }
                let key = (p.bytes, p.sip);
                let b = buckets.entry(key).or_default();
                if b.is_empty() {
                    order.push(key);
                }
                b.push(i);
            }
        }
    }
    // The file that represents each byte-identical set in the near pass.
    let mut reps: Vec<usize> = Vec::new();
    for key in order {
        let mut rest = buckets.remove(&key).unwrap_or_default();
        while let Some(&first) = rest.first() {
            let (same, other): (Vec<usize>, Vec<usize>) = rest
                .into_iter()
                .partition(|&i| i == first || same_bytes(&files[first], &files[i]));
            if same.len() > 1 {
                report.groups.push(Group::Exact(
                    same.iter()
                        .map(|&i| file_of(i, probes[i].as_ref().expect("probed")))
                        .collect(),
                ));
            }
            reps.push(first);
            rest = other;
        }
    }
    reps.sort_unstable();

    // Near: union-find over the representatives that decoded.
    let hashed: Vec<(usize, u64)> = reps
        .iter()
        .filter_map(|&i| probes[i].as_ref().and_then(|p| p.dhash).map(|h| (i, h)))
        .collect();
    let hashes: Vec<u64> = hashed.iter().map(|&(_, h)| h).collect();
    for m in near_groups(&hashes, threshold) {
        let first = hashed[m[0]].1;
        let max_distance = m
            .iter()
            .map(|&k| distance(first, hashed[k].1))
            .max()
            .unwrap_or(0);
        let files: Vec<File> = m
            .iter()
            .map(|&k| {
                let i = hashed[k].0;
                file_of(i, probes[i].as_ref().expect("probed"))
            })
            .collect();
        report.groups.push(Group::Near {
            max_distance,
            files,
        });
    }
    report
}

/// A JSON string literal (quotes, backslash and control characters escaped).
fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if crate::say::acts(c) => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// One group as a JSON Lines record (absolute paths). A name that is no UTF-8 cannot stand in JSON:
/// it is written with `U+FFFD` for what is lost and marked `"not_utf8":true`, so a program does not take it for a path.
pub fn json_line(group: &Group) -> String {
    let file = |f: &File| {
        let path = std::path::absolute(&f.path).unwrap_or_else(|_| f.path.clone());
        let mut s = format!(
            "{{\"path\":{},\"bytes\":{}",
            json_str(&path.to_string_lossy()),
            f.bytes
        );
        if path.to_str().is_none() {
            s.push_str(",\"not_utf8\":true");
        }
        if let (Group::Near { .. }, Some(h)) = (group, f.dhash) {
            s.push_str(&format!(",\"dhash\":\"{h:016x}\""));
        }
        s.push('}');
        s
    };
    let files: Vec<String> = group.files().iter().map(file).collect();
    match group {
        Group::Exact(_) => format!("{{\"kind\":\"exact\",\"files\":[{}]}}", files.join(",")),
        Group::Near { max_distance, .. } => format!(
            "{{\"kind\":\"near\",\"max_distance\":{max_distance},\"files\":[{}]}}",
            files.join(",")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::{encode, Format, Settings};

    /// A photo-like test picture: a diagonal gradient, a few shapes, texture. `seed` picks the
    /// scene, `dx` shifts the view (a burst neighbour).
    fn scene(w: u32, h: u32, seed: u32, dx: i32) -> DecodedImage {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        let s = seed as f64;
        for y in 0..h {
            for x in 0..w {
                let (u, v) = ((x as i32 + dx) as f64 / w as f64, y as f64 / h as f64);
                let mut c = [
                    255.0 * u,
                    255.0 * v,
                    128.0 + 100.0 * ((u * (3.0 + s) + v * 2.0).sin()),
                ];
                for k in 0..4 {
                    let (cx, cy) = (
                        0.5 + 0.35 * ((s * 1.7 + k as f64 * 2.1).sin()),
                        0.5 + 0.35 * ((s * 2.3 + k as f64 * 1.3).cos()),
                    );
                    if (u - cx).powi(2) + (v - cy).powi(2) < 0.012 * (k + 1) as f64 {
                        c = [(40 * k) as f64, 200.0 - (30 * k) as f64, (s * 37.0) % 255.0];
                    }
                }
                let t = 12.0 * ((u * 90.0).sin() * (v * 70.0).sin());
                rgba.extend(c.map(|ch| (ch + t).clamp(0.0, 255.0) as u8));
                rgba.push(255);
            }
        }
        DecodedImage {
            width: w,
            height: h,
            rgba,
        }
    }

    fn jpeg(img: &DecodedImage, q: u8) -> Vec<u8> {
        let s = Settings {
            quality: q,
            avif_speed: 10,
            webp_lossless: false,
        };
        encode(img, Format::Jpeg, s, None).unwrap().bytes
    }

    fn png(img: &DecodedImage) -> Vec<u8> {
        let s = Settings {
            quality: 90,
            avif_speed: 10,
            webp_lossless: true,
        };
        encode(img, Format::Png, s, None).unwrap().bytes
    }

    fn crop(img: &DecodedImage, x0: u32, y0: u32, w: u32, h: u32) -> DecodedImage {
        let mut rgba = Vec::new();
        for y in y0..y0 + h {
            let i = ((y * img.width + x0) * 4) as usize;
            rgba.extend_from_slice(&img.rgba[i..i + (w * 4) as usize]);
        }
        DecodedImage {
            width: w,
            height: h,
            rgba,
        }
    }

    fn decoded(bytes: &[u8]) -> DecodedImage {
        crate::decode::decode_bytes(None, bytes)
            .unwrap()
            .frames
            .remove(0)
            .image
    }

    /// The distances that set DEFAULT_THRESHOLD (printed with `--nocapture`, journal 0077).
    #[test]
    fn copies_stay_under_the_default_and_other_pictures_far_above() {
        let base = scene(1200, 800, 1, 0);
        let h0 = dhash(&decoded(&jpeg(&base, 92)));
        let copies = [
            ("jpeg q50", dhash(&decoded(&jpeg(&base, 50)))),
            ("jpeg q20", dhash(&decoded(&jpeg(&base, 20)))),
            ("png", dhash(&decoded(&png(&base)))),
            ("half size", dhash(&crate::downscale_to_fit(&base, 600))),
            ("thumb 640", dhash(&crate::downscale_to_fit(&base, 640))),
            ("thumb 160", dhash(&crate::downscale_to_fit(&base, 160))),
            ("crop 3 %", dhash(&crop(&base, 18, 12, 1164, 776))),
        ];
        for (name, h) in copies {
            let d = distance(h0, h);
            eprintln!("copy {name}: {d}");
            assert!(d <= DEFAULT_THRESHOLD, "{name}: {d}");
        }
        let others = [
            ("burst shift 40 px", dhash(&scene(1200, 800, 1, 40))),
            ("scene 2", dhash(&scene(1200, 800, 2, 0))),
            ("scene 3", dhash(&scene(1200, 800, 3, 0))),
            ("scene 7", dhash(&scene(1200, 800, 7, 0))),
        ];
        for (name, h) in others {
            let d = distance(h0, h);
            eprintln!("other {name}: {d}");
            assert!(d > DEFAULT_THRESHOLD, "{name}: {d}");
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("blik-dupes-{}-{name}", std::process::id()));
        crate::testutil::remove_tree(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn finds_exact_and_near_groups_without_repeating_exact_copies() {
        let d = scratch("find");
        let base = scene(640, 480, 1, 0);
        let a = jpeg(&base, 90);
        std::fs::write(d.join("a.jpg"), &a).unwrap();
        std::fs::write(d.join("a copy.jpg"), &a).unwrap();
        std::fs::write(
            d.join("a small.png"),
            png(&crate::downscale_to_fit(&base, 320)),
        )
        .unwrap();
        std::fs::write(d.join("other.jpg"), jpeg(&scene(640, 480, 5, 0), 90)).unwrap();
        std::fs::write(d.join("broken.jpg"), &a[..200]).unwrap();
        std::fs::write(d.join("same size.jpg"), {
            let mut b = a.clone();
            let n = b.len();
            b[n / 2] ^= 0x55;
            b
        })
        .unwrap();
        let files: Vec<PathBuf> = [
            "a.jpg",
            "a copy.jpg",
            "a small.png",
            "other.jpg",
            "broken.jpg",
        ]
        .iter()
        .map(|n| d.join(n))
        .collect();
        let r = find(&files, DEFAULT_THRESHOLD, 2);
        assert_eq!(r.files, 5);
        assert_eq!(r.undecodable, 1, "the cut JPEG: exact check only");
        assert_eq!(r.groups.len(), 2, "{:?}", r.groups);
        let Group::Exact(exact) = &r.groups[0] else {
            panic!("exact first: {:?}", r.groups);
        };
        assert_eq!(
            exact.iter().map(|f| f.path.clone()).collect::<Vec<_>>(),
            [d.join("a.jpg"), d.join("a copy.jpg")]
        );
        let Group::Near { files, .. } = &r.groups[1] else {
            panic!("near second");
        };
        assert_eq!(
            files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(),
            [d.join("a.jpg"), d.join("a small.png")],
            "the exact copy is not repeated"
        );
        assert!(
            r.line()
                .starts_with("dupes: 5 files, 1 exact group (1 extra copy,"),
            "{}",
            r.line()
        );
        // Equal size, different bytes: the byte compare keeps them apart.
        let r = find(&[d.join("a.jpg"), d.join("same size.jpg")], 0, 1);
        assert!(
            r.groups.iter().all(|g| matches!(g, Group::Near { .. })),
            "{:?}",
            r.groups
        );
        crate::testutil::remove_tree(&d);
    }

    /// The blik-dhash-v1 test vectors (docs/dhash-v1.md): name, size, RGBA of pixel (x, y).
    #[allow(clippy::type_complexity)]
    fn vectors() -> Vec<(&'static str, u32, u32, Box<dyn Fn(u32, u32) -> [u8; 4]>)> {
        vec![
            (
                "v1-cells-9x8.png",
                9,
                8,
                Box::new(|x, y| {
                    let g = ((y * 7 + x * 13) % 10 * 25) as u8;
                    [g, g, g, 255]
                }),
            ),
            (
                "v1-gradient-64x48.png",
                64,
                48,
                Box::new(|x, y| [(x * 4) as u8, (y * 5) as u8, (x * y % 256) as u8, 255]),
            ),
            (
                "v1-alpha-40x30.png",
                40,
                30,
                Box::new(|x, y| {
                    [
                        (x * 6) as u8,
                        (200 - y * 6) as u8,
                        50,
                        ((x + y) * 4 % 256) as u8,
                    ]
                }),
            ),
            (
                "v1-odd-101x77.png",
                101,
                77,
                Box::new(|x, y| {
                    [
                        ((x * x + y) % 256) as u8,
                        ((x + 3 * y) % 256) as u8,
                        ((x ^ y) % 256) as u8,
                        255,
                    ]
                }),
            ),
            (
                "v1-tiny-5x4.png",
                5,
                4,
                Box::new(|x, y| {
                    let g = ((x * 50 + y * 20) % 256) as u8;
                    [g, g, g, 255]
                }),
            ),
        ]
    }

    fn vector_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/dhash")
    }

    /// Writes the vector PNGs (once; they are committed). `cargo test -p blik-core
    /// write_dhash_vectors -- --ignored`.
    #[test]
    #[ignore]
    fn write_dhash_vectors() {
        std::fs::create_dir_all(vector_dir()).unwrap();
        for (name, w, h, px) in vectors() {
            let img = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba(px(x, y)));
            let path = vector_dir().join(name);
            if name.contains("alpha") {
                img.save(&path).unwrap();
            } else {
                image::DynamicImage::ImageRgba8(img)
                    .to_rgb8()
                    .save(&path)
                    .unwrap();
            }
        }
    }

    /// The committed PNGs decode to the generated pixels and hash to the published values; the
    /// 9x8 one (one pixel per cell) is also checked against the bit rule written out by hand.
    #[test]
    fn dhash_v1_test_vectors_are_stable() {
        let expected = [
            ("v1-cells-9x8.png", "ed76bbdd6eb7db6d"),
            ("v1-gradient-64x48.png", "ffffffffffffffff"),
            ("v1-alpha-40x30.png", "ff7f7f7f3f3f1f1f"),
            ("v1-odd-101x77.png", "f7f7f7bfbfbeb083"),
            ("v1-tiny-5x4.png", "5555555555555454"),
        ];
        let mut got = Vec::new();
        for ((name, w, h, px), (ename, hex)) in vectors().into_iter().zip(expected) {
            assert_eq!(name, ename);
            let bytes = std::fs::read(vector_dir().join(name)).unwrap();
            let img = crate::decode::decode_bytes(Some("png"), &bytes)
                .unwrap()
                .frames
                .remove(0)
                .image;
            assert_eq!((img.width, img.height), (w, h), "{name}");
            for y in 0..h {
                for x in 0..w {
                    let i = ((y * w + x) * 4) as usize;
                    assert_eq!(img.rgba[i..i + 4], px(x, y), "{name} pixel {x},{y}");
                }
            }
            got.push((name, format!("{:016x}", dhash(&img)), hex));
        }
        for (name, hash, _) in &got {
            eprintln!("{name}: {hash}");
        }
        for (name, hash, hex) in got {
            assert_eq!(hash, hex, "{name}");
        }
        let cells = vectors().remove(0).3;
        let mut by_hand = 0u64;
        for y in 0..8 {
            for x in 0..8 {
                by_hand = by_hand << 1 | u64::from(cells(x, y)[0] < cells(x + 1, y)[0]);
            }
        }
        assert_eq!(format!("{by_hand:016x}"), expected[0].1);
    }

    #[test]
    fn json_lines_escape_and_carry_the_hash_on_near_groups() {
        let f = |p: &str, h| File {
            path: PathBuf::from(p),
            bytes: 10,
            dhash: h,
        };
        let exact = Group::Exact(vec![f("/x/a \"q\".jpg", Some(1)), f("/x/b\\c.jpg", None)]);
        assert_eq!(
            json_line(&exact),
            r#"{"kind":"exact","files":[{"path":"/x/a \"q\".jpg","bytes":10},{"path":"/x/b\\c.jpg","bytes":10}]}"#
        );
        let near = Group::Near {
            max_distance: 3,
            files: vec![f("/x/t\tab.png", Some(0xff))],
        };
        assert_eq!(
            json_line(&near),
            r#"{"kind":"near","max_distance":3,"files":[{"path":"/x/t\tab.png","bytes":10,"dhash":"00000000000000ff"}]}"#
        );
    }

    #[test]
    fn json_writes_out_what_a_terminal_obeys() {
        assert_eq!(
            json_str("a\u{1b}\u{9b}\u{202e}\u{7f}"),
            r#""a\u001b\u009b\u202e\u007f""#
        );
    }

    /// T-575: what is lost of a name is said, so no program takes the text for a path.
    #[cfg(unix)]
    #[test]
    fn json_marks_a_name_that_is_no_utf8() {
        use std::os::unix::ffi::OsStrExt;
        let file = |name: &[u8]| File {
            path: Path::new("/p").join(std::ffi::OsStr::from_bytes(name)),
            bytes: 1,
            dhash: None,
        };
        let line = json_line(&Group::Exact(vec![file(b"a.jpg"), file(b"\xe9.jpg")]));
        assert_eq!(line.matches("\"not_utf8\":true").count(), 1, "{line}");
        assert!(
            line.contains("\u{fffd}.jpg\",\"bytes\":1,\"not_utf8\":true"),
            "{line}"
        );
    }
}
