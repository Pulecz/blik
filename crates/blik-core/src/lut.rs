//! 3D colour LUTs in the `.cube` format (T-093, D-221, DESIGN 14.1): read from `luts/` in blik's
//! config folder and handed to the WASM `lut` plugin, which applies one to the shown picture as a
//! preview (never saved).
//!
//! The format (Adobe's Cube LUT Specification 1.0, as Resolve, Photoshop and most LUT packs write
//! it): `#` comments, `TITLE "..."`, `LUT_3D_SIZE n`, optional `DOMAIN_MIN r g b` / `DOMAIN_MAX r g b`
//! (Resolve's `LUT_3D_INPUT_RANGE lo hi` reads the same), then n^3 lines of `r g b`, red changing
//! fastest. A 1D LUT (`LUT_1D_SIZE`) or any other keyword is refused with its line number: a LUT
//! that half loads would show wrong colours with no word why.

use std::fs::OpenOptions;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// The largest `.cube` file read: a 65-point LUT is about 7 MB of text.
pub const MAX_BYTES: u64 = 32 << 20;
/// The grid sizes taken: 2 (the smallest that interpolates) to 128 points a side.
pub const SIZES: std::ops::RangeInclusive<usize> = 2..=128;

/// A parsed 3D LUT.
#[derive(Clone, Debug, PartialEq)]
pub struct Lut {
    /// Points per side.
    pub size: usize,
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
    /// `size^3` entries of r, g, b, red fastest.
    pub table: Vec<f32>,
}

impl Lut {
    /// The block the plugin gets through `data_get("lut")`: little-endian f32s, the size, the
    /// domain's min and max (r, g, b each), then the table.
    pub fn block(&self) -> Vec<u8> {
        let head = [self.size as f32]
            .into_iter()
            .chain(self.domain_min)
            .chain(self.domain_max);
        head.chain(self.table.iter().copied())
            .flat_map(f32::to_le_bytes)
            .collect()
    }
}

/// `text` as a 3D LUT, or the first problem with its line number.
pub fn parse(text: &str) -> Result<Lut, String> {
    let mut size = None;
    let (mut domain_min, mut domain_max) = ([0f32; 3], [1f32; 3]);
    let mut table: Vec<f32> = Vec::new();
    for (k, raw) in text.lines().enumerate() {
        let n = k + 1;
        let line = raw.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let mut words = line.split_whitespace();
        let first = words.next().unwrap_or_default();
        let floats =
            |words: std::str::SplitWhitespace<'_>, want: usize| -> Result<Vec<f32>, String> {
                let v: Vec<f32> = words
                    .map(|w| w.parse::<f32>().ok().filter(|x| x.is_finite()))
                    .collect::<Option<_>>()
                    .ok_or(format!("line {n}: not a number in {line:?}"))?;
                if v.len() != want {
                    return Err(format!("line {n}: {want} numbers wanted in {line:?}"));
                }
                Ok(v)
            };
        match first {
            "TITLE" => {}
            "LUT_3D_SIZE" => {
                let s: usize = words
                    .next()
                    .and_then(|w| w.parse().ok())
                    .filter(|s| SIZES.contains(s))
                    .ok_or(format!(
                        "line {n}: LUT_3D_SIZE must be {} to {}",
                        SIZES.start(),
                        SIZES.end()
                    ))?;
                if size.replace(s).is_some() {
                    return Err(format!("line {n}: a second LUT_3D_SIZE"));
                }
            }
            "DOMAIN_MIN" => domain_min = floats(words, 3)?.try_into().unwrap_or(domain_min),
            "DOMAIN_MAX" => domain_max = floats(words, 3)?.try_into().unwrap_or(domain_max),
            "LUT_3D_INPUT_RANGE" => {
                let v = floats(words, 2)?;
                domain_min = [v[0]; 3];
                domain_max = [v[1]; 3];
            }
            "LUT_1D_SIZE" => return Err(format!("line {n}: a 1D LUT; blik reads 3D LUTs only")),
            w if w.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')) => {
                let Some(s) = size else {
                    return Err(format!("line {n}: a table line before LUT_3D_SIZE"));
                };
                if table.len() >= s * s * s * 3 {
                    return Err(format!("line {n}: more than {s}^3 table lines"));
                }
                table.extend(floats(line.split_whitespace(), 3)?);
            }
            other => return Err(format!("line {n}: unknown keyword {other:?}")),
        }
    }
    let size = size.ok_or("no LUT_3D_SIZE line")?;
    if table.len() != size * size * size * 3 {
        return Err(format!(
            "{} table lines, LUT_3D_SIZE {size} wants {}",
            table.len() / 3,
            size * size * size
        ));
    }
    if (0..3).any(|c| domain_max[c] <= domain_min[c]) {
        return Err("DOMAIN_MAX must be above DOMAIN_MIN".into());
    }
    Ok(Lut {
        size,
        domain_min,
        domain_max,
        table,
    })
}

/// blik's LUT folder: `luts/` in the config folder (`config::config_dir`).
pub fn dir() -> Option<PathBuf> {
    crate::config::config_dir().map(|d| d.join("luts"))
}

/// Every `*.cube` in `dir`, by name, each parsed or with why not. No folder: none.
pub fn load_dir(dir: &Path) -> Vec<(String, Result<Lut, String>)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("cube"))
        })
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let lut = read_small(&p).and_then(|t| parse(&t));
            (name, lut)
        })
        .collect()
}

/// A regular file of at most `MAX_BYTES`, opened non-blocking (a FIFO under the name returns at once).
fn read_small(path: &Path) -> Result<String, String> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| e.to_string())?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("not a regular file".into());
    }
    if meta.len() > MAX_BYTES {
        return Err(format!("over {} MiB", MAX_BYTES >> 20));
    }
    let mut text = String::new();
    file.take(MAX_BYTES)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    Ok(text)
}

/// A LUT of `size` points a side built from `f` (r, g, b in 0..1 to r, g, b), the way `.cube`
/// orders it; for tests.
#[cfg(test)]
pub(crate) fn build(size: usize, f: impl Fn([f32; 3]) -> [f32; 3]) -> Lut {
    let step = |i: usize| i as f32 / (size - 1) as f32;
    let mut table = Vec::with_capacity(size * size * size * 3);
    for b in 0..size {
        for g in 0..size {
            for r in 0..size {
                table.extend(f([step(r), step(g), step(b)]));
            }
        }
    }
    Lut {
        size,
        domain_min: [0.0; 3],
        domain_max: [1.0; 3],
        table,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_cube_file_as_resolve_writes_it() {
        let text = "# made by hand\nTITLE \"invert\"\nLUT_3D_SIZE 2\nDOMAIN_MIN 0 0 0\nDOMAIN_MAX 1 1 1\n\n\
                    1 1 1\n0 1 1\n1 0 1\n0 0 1\n1 1 0\n0 1 0\n1 0 0\n0 0 0 # the last\n";
        let lut = parse(text).unwrap();
        assert_eq!(lut, build(2, |[r, g, b]| [1.0 - r, 1.0 - g, 1.0 - b]));
        assert_eq!(lut.block().len(), (7 + 8 * 3) * 4);
        assert_eq!(&lut.block()[..4], &2f32.to_le_bytes());
        let ranged = parse("LUT_3D_INPUT_RANGE 0 2\nLUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n")
            .unwrap();
        assert_eq!((ranged.domain_min, ranged.domain_max), ([0.0; 3], [2.0; 3]));
    }

    #[test]
    fn a_broken_cube_says_which_line() {
        let body = "0 0 0\n".repeat(8);
        let cases = [
            ("LUT_1D_SIZE 16\n", "line 1: a 1D LUT"),
            ("LUT_3D_SIZE 1\n", "line 1: LUT_3D_SIZE must be 2 to 128"),
            (
                "LUT_3D_SIZE 2\nLUT_3D_SIZE 2\n",
                "line 2: a second LUT_3D_SIZE",
            ),
            (
                "0 0 0\nLUT_3D_SIZE 2\n",
                "line 1: a table line before LUT_3D_SIZE",
            ),
            ("LUT_3D_SIZE 2\n0 0\n", "line 2: 3 numbers wanted"),
            ("LUT_3D_SIZE 2\n0 x 0\n", "line 2: not a number"),
            (
                "LUT_3D_SIZE 2\nGAMMA 2.2\n",
                "line 2: unknown keyword \"GAMMA\"",
            ),
            (
                "LUT_3D_SIZE 2\n0 0 0\n",
                "1 table lines, LUT_3D_SIZE 2 wants 8",
            ),
            ("TITLE \"x\"\n", "no LUT_3D_SIZE line"),
        ];
        for (text, want) in cases {
            let e = parse(text).unwrap_err();
            assert!(e.starts_with(want), "{text:?}: {e}");
        }
        let nine = format!("LUT_3D_SIZE 2\n{body}0 0 0\n");
        assert!(parse(&nine)
            .unwrap_err()
            .starts_with("line 10: more than 2^3"));
        let flat = format!("LUT_3D_SIZE 2\nDOMAIN_MIN 1 0 0\nDOMAIN_MAX 1 1 1\n{body}");
        assert_eq!(
            parse(&flat).unwrap_err(),
            "DOMAIN_MAX must be above DOMAIN_MIN"
        );
    }

    #[test]
    fn load_dir_reads_the_cube_files_by_name() {
        let d = std::env::temp_dir().join(format!("blik-lut-{}", std::process::id()));
        if d.exists() {
            std::fs::remove_dir_all(&d).unwrap();
        }
        std::fs::create_dir_all(&d).unwrap();
        let identity = build(2, |c| c);
        let text = |l: &Lut| {
            let mut s = format!("LUT_3D_SIZE {}\n", l.size);
            for e in l.table.as_chunks::<3>().0 {
                s.push_str(&format!("{} {} {}\n", e[0], e[1], e[2]));
            }
            s
        };
        std::fs::write(d.join("b-identity.CUBE"), text(&identity)).unwrap();
        std::fs::write(d.join("a-broken.cube"), "LUT_3D_SIZE 2\n").unwrap();
        std::fs::write(d.join("notes.txt"), "not a LUT").unwrap();
        let got = load_dir(&d);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].0, "a-broken.cube");
        assert!(got[0].1.is_err());
        assert_eq!(got[1], ("b-identity.CUBE".to_string(), Ok(identity)));
        assert!(load_dir(&d.join("none")).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
