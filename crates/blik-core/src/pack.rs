//! `blik pack` (T-036, D-095): a folder's images as ONE file - a CBZ (comic archive) or a PDF.
//! CLI only (owner 2026-10-07). Pages run in natural order (`p2` before `p10`).
//!
//! - **CBZ** = a ZIP with STORED entries (images do not deflate further), pages renamed `0001.jpg`,
//!   `0002.png`, ... so every reader keeps the order. Written by this module (a stored ZIP is ~80
//!   lines; no zip crate). Up to 4 GiB / 65535 pages (no ZIP64).
//! - **PDF** = one page per image, written by this module (no PDF crate). A JPEG goes in AS IS
//!   (DCTDecode - no re-encode); its EXIF orientation becomes the page's `/Rotate` (a mirrored
//!   orientation is decoded instead). Other formats are decoded upright to RGB (alpha over white)
//!   and deflated. The page size is the image at its JFIF density, else its EXIF resolution,
//!   else 96 dpi.
//!
//! Sources are only read; an archive never replaces a file (`name (1).cbz`, D-019).

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::fileops::unique_dest;

/// Which archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Cbz,
    Pdf,
}

impl Kind {
    pub fn ext(self) -> &'static str {
        match self {
            Kind::Cbz => "cbz",
            Kind::Pdf => "pdf",
        }
    }
}

/// One archive to write: `name` is its path under the output folder, without the extension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archive {
    pub name: PathBuf,
    pub pages: Vec<PathBuf>,
}

fn folder_name(dir: &Path) -> PathBuf {
    std::path::absolute(dir)
        .ok()
        .and_then(|d| d.file_name().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("pages"))
}

/// The archives for `inputs`: a folder = its images (with `recursive`, every folder below with
/// images too, mirrored under its name); files given directly = one archive per parent folder.
pub fn plan(inputs: &[PathBuf], recursive: bool) -> Result<Vec<Archive>, String> {
    let mut out = Vec::new();
    let mut loose: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    for input in inputs {
        if input.is_dir() {
            let base = folder_name(input);
            let dirs: Vec<PathBuf> = if recursive {
                let mut d: Vec<PathBuf> = walkdir::WalkDir::new(input)
                    .same_file_system(true)
                    .into_iter()
                    // a dot-folder (`.Trash-1000`) is out of sight in the window, so it is not packed either
                    .filter_entry(|e| {
                        e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.')
                    })
                    .filter_map(|e| e.ok())
                    .filter(|e| e.file_type().is_dir())
                    .map(|e| e.into_path())
                    .collect();
                d.sort_by(|a, b| crate::scan::natural_path_cmp(a, b));
                d
            } else {
                vec![input.clone()]
            };
            let before = out.len();
            for d in dirs {
                let pages = crate::scan::scan_dir_with(&d, false);
                if pages.is_empty() {
                    continue;
                }
                let rel = d.strip_prefix(input).unwrap_or(Path::new(""));
                out.push(Archive {
                    name: base.join(rel),
                    pages,
                });
            }
            if out.len() == before {
                return Err(format!("no images in {}", input.display()));
            }
        } else if input.is_file() {
            let parent = input
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_path_buf();
            match loose.iter_mut().find(|(p, _)| *p == parent) {
                Some((_, files)) => files.push(input.clone()),
                None => loose.push((parent, vec![input.clone()])),
            }
        } else {
            return Err(format!("not found: {}", input.display()));
        }
    }
    for (parent, mut pages) in loose {
        pages.sort_by(|a, b| crate::scan::natural_path_cmp(a, b));
        out.push(Archive {
            name: folder_name(&parent),
            pages,
        });
    }
    Ok(out)
}

/// What one written archive holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub dest: PathBuf,
    pub pages: usize,
    pub bytes: u64,
    /// PDF pages that had to be decoded (not a JPEG, or a mirrored orientation).
    pub decoded: usize,
}

/// Write `archive` as `kind` under `out`. A failure removes the partial file.
pub fn write(kind: Kind, archive: &Archive, out: &Path) -> Result<Written, String> {
    let file_name = archive
        .name
        .file_name()
        .map(|n| format!("{}.{}", n.to_string_lossy(), kind.ext()))
        .unwrap_or_else(|| format!("pages.{}", kind.ext()));
    let dir = out.join(archive.name.parent().unwrap_or(Path::new("")));
    crate::os::make_below(out, &dir)?;
    let dest = unique_dest(&dir, std::ffi::OsStr::new(&file_name));
    let file = crate::os::create_like(&dest, &archive.pages)
        .map_err(|e| format!("create {}: {e}", dest.display()))?;
    let mut w = std::io::BufWriter::new(file);
    let result = match kind {
        Kind::Cbz => write_cbz(&mut w, &archive.pages).map(|()| 0),
        Kind::Pdf => write_pdf(&mut w, &archive.pages),
    }
    .and_then(|decoded| {
        w.flush().map_err(|e| e.to_string())?;
        Ok(decoded)
    });
    drop(w);
    match result {
        Ok(decoded) => Ok(Written {
            bytes: std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0),
            dest,
            pages: archive.pages.len(),
            decoded,
        }),
        Err(e) => {
            crate::besteffort::remove_file(&dest);
            Err(e)
        }
    }
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    crate::os::read_file(path).map_err(|e| format!("read {}: {e}", path.display()))
}

/// The page names inside a CBZ: `0001.jpg`, ... (at least 4 digits, lower-case extension).
pub fn page_names(pages: &[PathBuf]) -> Vec<String> {
    let width = pages.len().to_string().len().max(4);
    pages
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let ext = p
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_else(|| "img".into());
            format!("{:0width$}.{ext}", i + 1)
        })
        .collect()
}

// ---------------------------------------------------------------- CBZ (stored ZIP)

/// DOS date 1980-01-01 00:00 (no timestamps leak; readers ignore it for comics).
const DOS_TIME: u16 = 0;
const DOS_DATE: u16 = (1 << 5) | 1;

fn write_cbz(w: &mut impl Write, pages: &[PathBuf]) -> Result<(), String> {
    if pages.len() > 0xFFFF {
        return Err(format!(
            "{} pages: more than a ZIP holds without ZIP64",
            pages.len()
        ));
    }
    let io = |e: std::io::Error| e.to_string();
    let too_big = || "the archive would pass 4 GiB (ZIP64 is not written)".to_string();
    let mut central = Vec::new();
    let mut offset: u64 = 0;
    for (path, name) in pages.iter().zip(page_names(pages)) {
        let data = read(path)?;
        let crc = crate::strip::crc32(&data);
        let size = u32::try_from(data.len()).map_err(|_| too_big())?;
        let off = u32::try_from(offset).map_err(|_| too_big())?;
        let mut local = Vec::with_capacity(30 + name.len());
        local.extend(0x0403_4b50u32.to_le_bytes());
        local.extend(20u16.to_le_bytes()); // version needed: 2.0
        local.extend(0u16.to_le_bytes()); // flags
        local.extend(0u16.to_le_bytes()); // method: stored
        local.extend(DOS_TIME.to_le_bytes());
        local.extend(DOS_DATE.to_le_bytes());
        local.extend(crc.to_le_bytes());
        local.extend(size.to_le_bytes());
        local.extend(size.to_le_bytes());
        local.extend((name.len() as u16).to_le_bytes());
        local.extend(0u16.to_le_bytes()); // extra
        local.extend(name.as_bytes());
        w.write_all(&local).map_err(io)?;
        w.write_all(&data).map_err(io)?;
        offset += (local.len() + data.len()) as u64;

        central.extend(0x0201_4b50u32.to_le_bytes());
        central.extend(20u16.to_le_bytes()); // made by
        central.extend(20u16.to_le_bytes()); // needed
        central.extend(0u16.to_le_bytes());
        central.extend(0u16.to_le_bytes());
        central.extend(DOS_TIME.to_le_bytes());
        central.extend(DOS_DATE.to_le_bytes());
        central.extend(crc.to_le_bytes());
        central.extend(size.to_le_bytes());
        central.extend(size.to_le_bytes());
        central.extend((name.len() as u16).to_le_bytes());
        central.extend([0u8; 8]); // extra, comment, disk, internal attributes
        central.extend(0u32.to_le_bytes()); // external attributes
        central.extend(off.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let cd_offset = u32::try_from(offset).map_err(|_| too_big())?;
    w.write_all(&central).map_err(io)?;
    let n = pages.len() as u16;
    let mut end = Vec::with_capacity(22);
    end.extend(0x0605_4b50u32.to_le_bytes());
    end.extend([0u8; 4]); // disk numbers
    end.extend(n.to_le_bytes());
    end.extend(n.to_le_bytes());
    end.extend((central.len() as u32).to_le_bytes());
    end.extend(cd_offset.to_le_bytes());
    end.extend(0u16.to_le_bytes()); // comment
    w.write_all(&end).map_err(io)
}

// ---------------------------------------------------------------- PDF

/// What the PDF needs from a JPEG header: size, components, Adobe-inverted CMYK, density.
#[derive(Debug, Clone, Copy, PartialEq)]
struct JpegInfo {
    width: u32,
    height: u32,
    components: u8,
    adobe: bool,
    dpi: Option<f64>,
}

/// Walk the markers to the frame header. `None` for anything DCTDecode may not take as is
/// (not 8-bit baseline / extended / progressive Huffman, or 2 components).
fn jpeg_info(b: &[u8]) -> Option<JpegInfo> {
    if b.len() < 4 || b[0] != 0xFF || b[1] != 0xD8 {
        return None;
    }
    let (mut adobe, mut dpi) = (false, None);
    let mut pos = 2;
    while pos + 4 <= b.len() {
        if b[pos] != 0xFF {
            return None;
        }
        let marker = b[pos + 1];
        if marker == 0xFF {
            pos += 1;
            continue;
        }
        let len = usize::from(u16::from_be_bytes([b[pos + 2], b[pos + 3]]));
        let seg = b.get(pos + 4..pos + 2 + len)?;
        match marker {
            0xE0 if seg.starts_with(b"JFIF\0") && seg.len() >= 12 => {
                let (units, x) = (seg[7], u16::from_be_bytes([seg[8], seg[9]]));
                dpi = match (units, x) {
                    (_, 0) => None,
                    (1, x) => Some(f64::from(x)),
                    (2, x) => Some(f64::from(x) * 2.54),
                    _ => None,
                };
            }
            0xEE if seg.starts_with(b"Adobe") => adobe = true,
            0xC0..=0xC2 => {
                if seg.len() < 6 || seg[0] != 8 {
                    return None;
                }
                let components = seg[5];
                if !matches!(components, 1 | 3 | 4) {
                    return None;
                }
                return Some(JpegInfo {
                    height: u32::from(u16::from_be_bytes([seg[1], seg[2]])),
                    width: u32::from(u16::from_be_bytes([seg[3], seg[4]])),
                    components,
                    adobe,
                    dpi,
                });
            }
            // Lossless, hierarchical or arithmetic-coded frames: decode instead.
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return None,
            0xDA | 0xD9 => return None,
            _ => {}
        }
        pos += 2 + len;
    }
    None
}

/// One page's image XObject: its dictionary entries, the stream bytes, the pixel size, the
/// page rotation and the density.
struct PageImage {
    dict: String,
    data: Vec<u8>,
    width: u32,
    height: u32,
    rotate: u32,
    dpi: f64,
    decoded: bool,
}

fn page_image(path: &Path) -> Result<PageImage, String> {
    let bytes = read(path)?;
    if let Some(info) = jpeg_info(&bytes) {
        let rotate = match crate::exif::read_orientation_bytes(&bytes).unwrap_or(1) {
            1 => Some(0),
            3 => Some(180),
            6 => Some(90),
            8 => Some(270),
            _ => None, // mirrored: no page rotation shows it right
        };
        if let Some(rotate) = rotate {
            let space = match info.components {
                1 => "/DeviceGray",
                3 => "/DeviceRGB",
                _ => "/DeviceCMYK",
            };
            let decode = if info.components == 4 && info.adobe {
                " /Decode [1 0 1 0 1 0 1 0]"
            } else {
                ""
            };
            let dpi = info
                .dpi
                .or_else(|| crate::exif::read_dpi_bytes(&bytes))
                .unwrap_or(96.0);
            return Ok(PageImage {
                dict: format!("/ColorSpace {space} /BitsPerComponent 8 /Filter /DCTDecode{decode}"),
                data: bytes,
                width: info.width,
                height: info.height,
                rotate,
                dpi,
                decoded: false,
            });
        }
    }
    let img = crate::decode::decode_first(
        path.extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        &bytes,
    )
    .map_err(|e| format!("decode {}: {e}", path.display()))?;
    let mut rgb = Vec::with_capacity((img.width * img.height * 3) as usize);
    for p in img.rgba.as_chunks::<4>().0 {
        let a = u32::from(p[3]);
        for c in &p[..3] {
            rgb.push(((u32::from(*c) * a + 255 * (255 - a) + 127) / 255) as u8);
        }
    }
    Ok(PageImage {
        dict: "/ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode".into(),
        data: miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6),
        width: img.width,
        height: img.height,
        rotate: 0,
        dpi: crate::exif::read_dpi_bytes(&bytes).unwrap_or(96.0),
        decoded: true,
    })
}

struct Pdf<W: Write> {
    w: W,
    pos: u64,
    offsets: Vec<u64>,
}

impl<W: Write> Pdf<W> {
    fn put(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.w.write_all(bytes).map_err(|e| e.to_string())?;
        self.pos += bytes.len() as u64;
        Ok(())
    }

    /// Object `id` (1-based, written in increasing order) with `body`, and an optional stream.
    fn object(&mut self, id: usize, body: &str, stream: Option<&[u8]>) -> Result<(), String> {
        debug_assert_eq!(self.offsets.len() + 1, id);
        self.offsets.push(self.pos);
        self.put(format!("{id} 0 obj\n{body}\n").as_bytes())?;
        if let Some(data) = stream {
            self.put(b"stream\n")?;
            self.put(data)?;
            self.put(b"\nendstream\n")?;
        }
        self.put(b"endobj\n")
    }
}

fn pt(px: u32, dpi: f64) -> String {
    format!("{:.2}", f64::from(px) * 72.0 / dpi)
}

/// Returns how many pages were decoded instead of embedded as is.
fn write_pdf(w: &mut impl Write, pages: &[PathBuf]) -> Result<usize, String> {
    let mut pdf = Pdf {
        w,
        pos: 0,
        offsets: Vec::new(),
    };
    // Header; the second line's bytes above 127 mark the file as binary for transfer tools.
    pdf.put(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n")?;
    let n = pages.len();
    // Ids: 1 catalog, 2 page tree, then per page k: 3+3k page, 4+3k content, 5+3k image.
    pdf.object(1, "<< /Type /Catalog /Pages 2 0 R >>", None)?;
    let kids: Vec<String> = (0..n).map(|k| format!("{} 0 R", 3 + 3 * k)).collect();
    pdf.object(
        2,
        &format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")),
        None,
    )?;
    let mut decoded = 0;
    for (k, path) in pages.iter().enumerate() {
        let img = page_image(path)?;
        decoded += usize::from(img.decoded);
        let (pw, ph) = (pt(img.width, img.dpi), pt(img.height, img.dpi));
        let (page, content, image) = (3 + 3 * k, 4 + 3 * k, 5 + 3 * k);
        let rotate = if img.rotate == 0 {
            String::new()
        } else {
            format!(" /Rotate {}", img.rotate)
        };
        pdf.object(
            page,
            &format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw} {ph}]{rotate} /Resources << \
                 /XObject << /Im0 {image} 0 R >> >> /Contents {content} 0 R >>"
            ),
            None,
        )?;
        let draw = format!("q {pw} 0 0 {ph} 0 0 cm /Im0 Do Q");
        pdf.object(
            content,
            &format!("<< /Length {} >>", draw.len()),
            Some(draw.as_bytes()),
        )?;
        pdf.object(
            image,
            &format!(
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} {} /Length {} >>",
                img.width,
                img.height,
                img.dict,
                img.data.len()
            ),
            Some(&img.data),
        )?;
    }
    let xref = pdf.pos;
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", pdf.offsets.len() + 1);
    for off in &pdf.offsets {
        table.push_str(&format!("{off:010} 00000 n \n"));
    }
    table.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        pdf.offsets.len() + 1
    ));
    pdf.put(table.as_bytes())?;
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::{encode, Format, Settings};
    use crate::DecodedImage;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("blik-pack-{}-{name}", std::process::id()));
        crate::testutil::remove_tree(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn picture(w: u32, h: u32, alpha: u8) -> DecodedImage {
        DecodedImage {
            width: w,
            height: h,
            rgba: (0..w * h)
                .flat_map(|i| [(i % w * 7) as u8, (i / w * 5) as u8, 90, alpha])
                .collect(),
        }
    }

    fn file(path: &Path, format: Format, alpha: u8) -> Vec<u8> {
        let s = Settings {
            quality: 85,
            avif_speed: 10,
            webp_lossless: true,
        };
        let bytes = encode(&picture(64, 48, alpha), format, s, None)
            .unwrap()
            .bytes;
        std::fs::write(path, &bytes).unwrap();
        bytes
    }

    fn find(hay: &[u8], needle: &[u8]) -> bool {
        hay.windows(needle.len()).any(|w| w == needle)
    }

    fn tool(name: &str) -> bool {
        std::process::Command::new(name)
            .arg("--version")
            .output()
            .is_ok()
    }

    #[test]
    fn plan_orders_naturally_groups_loose_files_and_mirrors_subfolders() {
        let d = scratch("plan");
        let book = d.join("Book");
        std::fs::create_dir_all(book.join("ch 2")).unwrap();
        for n in ["p10.png", "p2.png", "p1.png"] {
            file(&book.join(n), Format::Png, 255);
        }
        file(&book.join("ch 2/a.png"), Format::Png, 255);
        let flat = plan(std::slice::from_ref(&book), false).unwrap();
        assert_eq!(flat.len(), 1);
        assert_eq!(flat[0].name, PathBuf::from("Book"));
        let names: Vec<_> = flat[0]
            .pages
            .iter()
            .map(|p| p.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["p1.png", "p2.png", "p10.png"]);
        let deep = plan(std::slice::from_ref(&book), true).unwrap();
        assert_eq!(
            deep.iter().map(|a| a.name.clone()).collect::<Vec<_>>(),
            [PathBuf::from("Book"), PathBuf::from("Book/ch 2")]
        );
        let loose = plan(&[book.join("p10.png"), book.join("p2.png")], false).unwrap();
        assert_eq!(loose.len(), 1);
        assert_eq!(loose[0].pages, [book.join("p2.png"), book.join("p10.png")]);
        let empty = d.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(plan(&[empty], false)
            .unwrap_err()
            .starts_with("no images in"));
        crate::testutil::remove_tree(&d);
    }

    /// auditer 7f2bd120: deleted pictures were packed along.
    #[test]
    fn a_dot_folder_is_not_packed_unless_named() {
        let d = scratch("dots");
        for name in [
            "Book/p1.png",
            "Book/ch 2/p2.png",
            "Book/.Trash-1000/files/old.png",
        ] {
            std::fs::create_dir_all(d.join(name).parent().unwrap()).unwrap();
            std::fs::write(d.join(name), b"x").unwrap();
        }
        let pages = |of: &str| -> Vec<PathBuf> {
            let made = plan(&[d.join(of)], true).unwrap();
            made.into_iter().flat_map(|a| a.pages).collect()
        };
        assert_eq!(
            pages("Book"),
            [d.join("Book/p1.png"), d.join("Book/ch 2/p2.png")]
        );
        assert_eq!(pages("Book/.Trash-1000").len(), 1, "named by the user");
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn cbz_is_a_stored_zip_in_page_order_and_never_replaces() {
        let d = scratch("cbz");
        let pages = vec![d.join("p1.png"), d.join("p2.jpg"), d.join("p10.png")];
        let bytes: Vec<Vec<u8>> = [Format::Png, Format::Jpeg, Format::Png]
            .iter()
            .zip(&pages)
            .map(|(f, p)| file(p, *f, 255))
            .collect();
        let out = d.join("out");
        let a = Archive {
            name: PathBuf::from("Book"),
            pages: pages.clone(),
        };
        let w = write(Kind::Cbz, &a, &out).unwrap();
        assert_eq!(w.dest, out.join("Book.cbz"));
        let zip = std::fs::read(&w.dest).unwrap();
        for b in &bytes {
            assert!(find(&zip, b), "every page stored byte for byte");
        }
        assert_eq!(page_names(&pages), ["0001.png", "0002.jpg", "0003.png"]);
        assert_eq!(
            &zip[zip.len() - 22..zip.len() - 18],
            &0x0605_4b50u32.to_le_bytes()
        );
        if tool("zipinfo") {
            let o = std::process::Command::new("zipinfo")
                .arg("-1")
                .arg(&w.dest)
                .output()
                .unwrap();
            assert_eq!(
                String::from_utf8_lossy(&o.stdout),
                "0001.png\n0002.jpg\n0003.png\n"
            );
            let t = std::process::Command::new("unzip")
                .arg("-tq")
                .arg(&w.dest)
                .output()
                .unwrap();
            assert!(t.status.success(), "{}", String::from_utf8_lossy(&t.stdout));
        }
        let again = write(Kind::Cbz, &a, &out).unwrap();
        assert_eq!(again.dest, out.join("Book (1).cbz"));
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn pdf_embeds_jpeg_as_is_rotates_by_exif_and_decodes_the_rest() {
        let d = scratch("pdf");
        let jpg = d.join("a.jpg");
        let mut jpeg = file(&jpg, Format::Jpeg, 255);
        // An EXIF Orientation 6 (turn 90 CW) on the JPEG: the page gets /Rotate 90.
        let tiff: Vec<u8> = [
            &b"II\x2a\x00\x08\x00\x00\x00\x01\x00"[..],
            &0x0112u16.to_le_bytes(),
            &3u16.to_le_bytes(),
            &1u32.to_le_bytes(),
            &6u16.to_le_bytes(),
            &[0, 0, 0, 0, 0, 0],
        ]
        .concat();
        let mut app1 = vec![0xFF, 0xE1];
        app1.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
        app1.extend(b"Exif\0\0");
        app1.extend(&tiff);
        jpeg.splice(2..2, app1);
        std::fs::write(&jpg, &jpeg).unwrap();
        file(&d.join("b.png"), Format::Png, 128);
        let a = Archive {
            name: PathBuf::from("Scans"),
            pages: vec![jpg.clone(), d.join("b.png")],
        };
        let out = d.join("out");
        let w = write(Kind::Pdf, &a, &out).unwrap();
        assert_eq!((w.pages, w.decoded), (2, 1));
        let pdf = std::fs::read(&w.dest).unwrap();
        assert!(find(&pdf, &jpeg), "the JPEG is embedded byte for byte");
        assert!(find(&pdf, b"/Rotate 90"), "EXIF 6 -> /Rotate 90");
        assert!(
            find(&pdf, b"/MediaBox [0 0 48.00 36.00]"),
            "64x48 px at 96 dpi"
        );
        assert!(pdf.ends_with(b"%%EOF\n"));
        if tool("qpdf") {
            let o = std::process::Command::new("qpdf")
                .arg("--check")
                .arg(&w.dest)
                .output()
                .unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stdout));
        }
        if tool("pdfinfo") {
            let o = std::process::Command::new("pdfinfo")
                .arg(&w.dest)
                .output()
                .unwrap();
            assert!(String::from_utf8_lossy(&o.stdout).contains("Pages:           2"));
        }
        crate::testutil::remove_tree(&d);
    }

    /// T-621: a decoded page was turned by its EXIF twice, a PNG with Orientation 6 came out on its head.
    #[test]
    fn a_decoded_page_is_turned_by_its_exif_once() {
        let d = scratch("pdf-once");
        let page = d.join("a.png");
        // 4x2: the left half red, the right half blue; upright (turned 90 to the right) red is above blue
        let mut rgb = Vec::new();
        for _ in 0..2 {
            rgb.extend([255, 0, 0].repeat(2));
            rgb.extend([0, 0, 255].repeat(2));
        }
        let mut png = Vec::new();
        let mut info = png::Info::with_size(4, 2);
        info.color_type = png::ColorType::Rgb;
        info.bit_depth = png::BitDepth::Eight;
        let tiff = [
            &b"II\x2a\x00\x08\x00\x00\x00\x01\x00\x12\x01\x03\x00\x01\x00\x00\x00\x06\x00"[..],
            &[0; 6],
        ]
        .concat();
        info.exif_metadata = Some(tiff.into());
        let e = png::Encoder::with_info(&mut png, info).unwrap();
        e.write_header().unwrap().write_image_data(&rgb).unwrap();
        std::fs::write(&page, &png).unwrap();
        let p = page_image(&page).unwrap();
        assert_eq!((p.width, p.height, p.rotate), (2, 4, 0));
        let px = miniz_oxide::inflate::decompress_to_vec_zlib(&p.data).unwrap();
        assert_eq!(px[..3], [255, 0, 0], "red is above");
        assert_eq!(px[px.len() - 3..], [0, 0, 255]);
        crate::testutil::remove_tree(&d);
    }

    /// A JPEG without JFIF density but with EXIF XResolution 180/1 inch (a Panasonic camera's
    /// habit): the page is 64 px * 72 / 180 = 25.60 pt wide, not the 96 dpi 48.
    #[test]
    fn pdf_page_size_falls_back_to_the_exif_resolution() {
        let d = scratch("dpi");
        let jpg = d.join("cam.jpg");
        let jpeg = file(&jpg, Format::Jpeg, 255);
        // IFD0: XResolution (RATIONAL at offset 38) + ResolutionUnit 2.
        let mut tiff: Vec<u8> = b"II\x2a\x00\x08\x00\x00\x00".to_vec();
        tiff.extend(2u16.to_le_bytes());
        tiff.extend([0x1A, 0x01, 5, 0, 1, 0, 0, 0, 38, 0, 0, 0]);
        tiff.extend([0x28, 0x01, 3, 0, 1, 0, 0, 0, 2, 0, 0, 0]);
        tiff.extend(0u32.to_le_bytes());
        tiff.extend(180u32.to_le_bytes());
        tiff.extend(1u32.to_le_bytes());
        let mut app1 = vec![0xFF, 0xE1];
        app1.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
        app1.extend(b"Exif\0\0");
        app1.extend(&tiff);
        // Drop a JFIF APP0 if the encoder wrote one, so only EXIF speaks for the density.
        let body = if jpeg[2..4] == [0xFF, 0xE0] {
            let len = usize::from(u16::from_be_bytes([jpeg[4], jpeg[5]]));
            jpeg[4 + len..].to_vec()
        } else {
            jpeg[2..].to_vec()
        };
        let mut out = vec![0xFF, 0xD8];
        out.extend(app1);
        out.extend(body);
        std::fs::write(&jpg, &out).unwrap();
        assert_eq!(crate::exif::read_dpi_bytes(&out), Some(180.0));
        let a = Archive {
            name: PathBuf::from("Cam"),
            pages: vec![jpg],
        };
        let w = write(Kind::Pdf, &a, &d.join("out")).unwrap();
        let pdf = std::fs::read(&w.dest).unwrap();
        assert!(
            find(&pdf, b"/MediaBox [0 0 25.60 19.20]"),
            "64x48 px at 180 dpi"
        );
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn jpeg_info_reads_size_components_density_and_refuses_odd_frames() {
        let d = scratch("info");
        let jpeg = file(&d.join("x.jpg"), Format::Jpeg, 255);
        let info = jpeg_info(&jpeg).unwrap();
        assert_eq!((info.width, info.height, info.components), (64, 48, 3));
        assert_eq!(jpeg_info(b"\x89PNG"), None);
        crate::testutil::remove_tree(&d);
    }
}
