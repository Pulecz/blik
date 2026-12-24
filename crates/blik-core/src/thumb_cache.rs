//! The on-disk thumbnail cache (T-015, D-112): the freedesktop Thumbnail Managing Standard's shared
//! cache, so blik reads the thumbnails file managers and other viewers already made, and they read blik's.
//!
//! - **Where:** `$XDG_CACHE_HOME/thumbnails/large/<md5 of the file URI>.png` (`~/.cache` without the
//!   variable). blik's 256 px thumbnails are the spec's "large" bucket, its 512 px ones (a grid of
//!   large cells, T-307) the "x-large" one.
//! - **Valid when** the PNG's `Thumb::URI` names the file and its `Thumb::MTime` (and `Thumb::Size`,
//!   when the writer stored one) match the file now. Anything else is a miss, and blik decodes the file.
//! - **Written** to a temp file in the same folder, then renamed, so a reader never sees half a PNG.
//!   The spec keeps thumbnails private: the file is created 0600 and the folders 0700. Modes are set at
//!   create time only; blik never changes the mode of an existing file.
//! - **Off by default** (`[perf] thumb_cache`, D-112): it pays where the file read dominates - the
//!   owner's sshfs folder spent 84 % of each thumbnail reading the file (H-32, journal 0094).
//! - **Forgotten** whenever blik trashes, deletes, moves, renames or rewrites a file, whether the
//!   cache is on or not: a deleted photo must not live on as a thumbnail (the spec asks this of the
//!   app that deletes).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use md5::{Digest, Md5};

use crate::DecodedImage;

/// The spec's size buckets, smallest first. blik writes "large" (256 px) and "x-large" (512 px) and
/// forgets every bucket.
const BUCKETS: [&str; 4] = ["normal", "large", "x-large", "xx-large"];

/// The spec's bucket for a thumbnail of `px` on its long side: one of blik's tiers (256, 512), else
/// none (blik reads and writes no other size).
fn bucket(px: u32) -> Option<&'static str> {
    match px {
        256 => Some("large"),
        512 => Some("x-large"),
        _ => None,
    }
}

/// The cache's root folder, `<XDG_CACHE_HOME or ~/.cache>/thumbnails`; on Windows, which has no shared one,
/// `%LOCALAPPDATA%/blik/thumbnails`. Unit tests use a scratch folder
/// for the whole test binary, so no test reads or deletes in the real cache.
pub fn root() -> Option<PathBuf> {
    if cfg!(test) {
        return Some(std::env::temp_dir().join(format!("blik-thumb-cache-{}", std::process::id())));
    }
    let base = match std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None if cfg!(windows) => {
            PathBuf::from(std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty())?).join("blik")
        }
        None => crate::os::home()?.join(".cache"),
    };
    Some(base.join("thumbnails"))
}

/// The file's URI as GLib's `g_filename_to_uri` writes it (the md5 key must match what other apps
/// compute): `file://` and the absolute path, every byte percent-encoded (upper-case hex) except
/// ASCII letters, digits and `!$&'()*+,-./:=@_~`.
pub fn uri(path: &Path) -> String {
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut out = String::from(if cfg!(windows) { "file:///" } else { "file://" });
    for &b in crate::os::bytes(abs.as_os_str()) {
        let b = if cfg!(windows) && b == b'\\' { b'/' } else { b };
        if b.is_ascii_alphanumeric() || b"!$&'()*+,-./:=@_~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn file_name(uri: &str) -> String {
    let digest = Md5::digest(uri.as_bytes());
    let mut hex = String::with_capacity(36);
    for b in digest {
        hex.push_str(&format!("{b:02x}"));
    }
    hex + ".png"
}

/// What the cache checks the file against: its mtime in whole seconds and its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub mtime: u64,
    pub size: u64,
}

impl Stamp {
    pub fn of(path: &Path) -> Option<Stamp> {
        let m = std::fs::metadata(path).ok()?;
        let mtime = m
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs();
        Some(Stamp {
            mtime,
            size: m.len(),
        })
    }
}

/// The cached `px` thumbnail of `path`, when one is there and still matches the file (`stamp`).
pub fn load(path: &Path, stamp: Stamp, px: u32) -> Option<DecodedImage> {
    load_from(&root()?, path, stamp, px)
}

fn load_from(root: &Path, path: &Path, stamp: Stamp, px: u32) -> Option<DecodedImage> {
    let uri = uri(path);
    let bytes = crate::os::read_file(&root.join(bucket(px)?).join(file_name(&uri))).ok()?;
    let reader = png::Decoder::new(std::io::Cursor::new(&bytes[..]))
        .read_info()
        .ok()?;
    let info = reader.info();
    let texts = info
        .uncompressed_latin1_text
        .iter()
        .map(|t| (t.keyword.as_str(), t.text.clone()))
        .chain(
            info.utf8_text
                .iter()
                .filter_map(|t| Some((t.keyword.as_str(), t.get_text().ok()?))),
        );
    let (mut uri_ok, mut mtime_ok, mut size_ok) = (false, false, true);
    for (key, value) in texts {
        match key {
            "Thumb::URI" => uri_ok = value == uri,
            "Thumb::MTime" => mtime_ok = value.trim().parse::<u64>().ok() == Some(stamp.mtime),
            "Thumb::Size" => size_ok = value.trim().parse::<u64>().ok() == Some(stamp.size),
            _ => {}
        }
    }
    if !(uri_ok && mtime_ok && size_ok) {
        return None;
    }
    let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    let (width, height) = img.dimensions();
    Some(DecodedImage {
        width,
        height,
        rgba: img.into_raw(),
    })
}

/// Store `img` as the `px` thumbnail of `path` as it is now (`stamp`).
pub fn store(path: &Path, stamp: Stamp, img: &DecodedImage, px: u32) -> Result<(), String> {
    let root = root().ok_or("no cache folder (HOME unset)")?;
    store_if_there(&root, path, stamp, img, px)
}

/// The picture may have been deleted or changed while it was decoded: its thumbnail was cleared away then, and is not put
/// back after that (T-570).
fn store_if_there(
    root: &Path,
    path: &Path,
    stamp: Stamp,
    img: &DecodedImage,
    px: u32,
) -> Result<(), String> {
    store_in(root, path, stamp, img, px)?;
    if Stamp::of(path) != Some(stamp) {
        forget_in(root, path);
    }
    Ok(())
}

fn store_in(
    root: &Path,
    path: &Path,
    stamp: Stamp,
    img: &DecodedImage,
    px: u32,
) -> Result<(), String> {
    static TMP: AtomicUsize = AtomicUsize::new(0);
    let dir = root.join(bucket(px).ok_or_else(|| format!("no cache bucket for {px} px"))?);
    crate::os::private_dir(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let uri = uri(path);
    let name = file_name(&uri);
    let tmp = dir.join(format!(
        "{name}.blik-{}-{}.tmp",
        std::process::id(),
        TMP.fetch_add(1, Ordering::Relaxed)
    ));
    let written = write_png(&tmp, &uri, stamp, img)
        .and_then(|()| std::fs::rename(&tmp, dir.join(&name)).map_err(|e| e.to_string()));
    if written.is_err() {
        crate::besteffort::remove_file(&tmp);
    }
    written.map_err(|e| format!("thumbnail cache {}: {e}", dir.display()))
}

fn write_png(tmp: &Path, uri: &str, stamp: Stamp, img: &DecodedImage) -> Result<(), String> {
    let mut options = std::fs::OpenOptions::new();
    let file = crate::os::private(options.write(true).create_new(true))
        .open(tmp)
        .map_err(|e| e.to_string())?;
    let mut w = std::io::BufWriter::new(file);
    let mut enc = png::Encoder::new(&mut w, img.width, img.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    for (key, value) in [
        ("Thumb::URI", uri.to_string()),
        ("Thumb::MTime", stamp.mtime.to_string()),
        ("Thumb::Size", stamp.size.to_string()),
        ("Software", "blik".to_string()),
    ] {
        enc.add_text_chunk(key.to_string(), value)
            .map_err(|e| e.to_string())?;
    }
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    writer
        .write_image_data(&img.rgba)
        .map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())
}

/// Remove every cached thumbnail of `path` (all buckets, whoever wrote them). Called after blik
/// trashes, deletes, moves, renames or rewrites the file; a missing entry is fine, and nothing
/// fails the file operation itself.
pub fn forget(path: &Path) {
    if let Some(root) = root() {
        forget_in(&root, path);
    }
}

fn forget_in(root: &Path, path: &Path) {
    let name = file_name(&uri(path));
    for bucket in BUCKETS {
        crate::besteffort::remove_file(&root.join(bucket).join(&name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> crate::testutil::Scratch {
        crate::testutil::Scratch::new("thumb-cache-t", name)
    }

    fn picture() -> DecodedImage {
        DecodedImage {
            width: 4,
            height: 2,
            rgba: (0..32).map(|i| i as u8 * 7).collect(),
        }
    }

    #[test]
    fn the_key_matches_the_spec_example() {
        let uri = uri(Path::new("/home/jens/photos/me.png"));
        assert_eq!(uri, "file:///home/jens/photos/me.png");
        assert_eq!(file_name(&uri), "c6ee772d9e49320e97ec29a7eb5b1697.png");
    }

    #[test]
    fn the_uri_escapes_like_glib() {
        assert_eq!(
            uri(Path::new("/a b/c#d%e;f?g[h]/x!$&'()*+,-.:=@_~.jpg")),
            "file:///a%20b/c%23d%25e%3Bf%3Fg%5Bh%5D/x!$&'()*+,-.:=@_~.jpg"
        );
        assert_eq!(
            uri(Path::new("/foto/\u{10d}aj.jpg")),
            "file:///foto/%C4%8Daj.jpg"
        );
        // checked against GLib.filename_to_uri (python-gobject, 2026-10-08)
        assert_eq!(
            uri(Path::new("/q/\"<>\\^`{|}.jpg")),
            "file:///q/%22%3C%3E%5C%5E%60%7B%7C%7D.jpg"
        );
    }

    #[test]
    fn a_stored_thumbnail_loads_back_while_the_file_is_unchanged() {
        let d = scratch("round");
        let root = d.join("cache");
        let photo = d.join("p.jpg");
        let stamp = Stamp {
            mtime: 1_700_000_000,
            size: 1234,
        };
        store_in(&root, &photo, stamp, &picture(), 256).unwrap();
        let back = load_from(&root, &photo, stamp, 256).expect("a hit");
        assert_eq!((back.width, back.height, back.rgba), (4, 2, picture().rgba));
        let newer = Stamp {
            mtime: stamp.mtime + 1,
            ..stamp
        };
        assert!(
            load_from(&root, &photo, newer, 256).is_none(),
            "changed mtime"
        );
        let longer = Stamp {
            size: stamp.size + 1,
            ..stamp
        };
        assert!(
            load_from(&root, &photo, longer, 256).is_none(),
            "changed size"
        );
        assert!(
            load_from(&root, &d.join("other.jpg"), stamp, 256).is_none(),
            "another file"
        );
        assert!(
            load_from(&root, &photo, stamp, 512).is_none(),
            "another tier's bucket"
        );
        // private, as the spec asks; no temp file left behind
        use std::os::unix::fs::PermissionsExt;
        let entry = root.join("large").join(file_name(&uri(&photo)));
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&entry), 0o600);
        assert_eq!(mode(&root.join("large")), 0o700);
        assert_eq!(std::fs::read_dir(root.join("large")).unwrap().count(), 1);
        crate::testutil::remove_tree(&d);
    }

    /// auditer c926840f: deleted while a worker decoded it, a picture came back as a thumbnail.
    #[test]
    fn a_picture_that_went_meanwhile_leaves_no_thumbnail() {
        let d = scratch("went");
        let root = d.join("cache");
        let photo = d.join("p.jpg");
        std::fs::write(&photo, b"one").unwrap();
        let stamp = Stamp::of(&photo).unwrap();
        store_if_there(&root, &photo, stamp, &picture(), 256).unwrap();
        assert!(load_from(&root, &photo, stamp, 256).is_some());
        forget_in(&root, &photo);
        std::fs::remove_file(&photo).unwrap();
        store_if_there(&root, &photo, stamp, &picture(), 256).unwrap();
        assert!(load_from(&root, &photo, stamp, 256).is_none());
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn forget_removes_every_bucket() {
        let d = scratch("forget");
        let root = d.join("cache");
        let photo = d.join("p.jpg");
        let stamp = Stamp { mtime: 5, size: 6 };
        store_in(&root, &photo, stamp, &picture(), 256).unwrap();
        store_in(&root, &photo, stamp, &picture(), 512).unwrap();
        let name = file_name(&uri(&photo));
        std::fs::create_dir_all(root.join("normal")).unwrap();
        std::fs::write(root.join("normal").join(&name), b"another app's").unwrap();
        forget_in(&root, &photo);
        assert!(load_from(&root, &photo, stamp, 256).is_none());
        assert!(load_from(&root, &photo, stamp, 512).is_none());
        assert!(!root.join("normal").join(&name).exists());
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn each_tier_has_its_own_bucket_and_no_other_size_is_written() {
        assert_eq!((bucket(256), bucket(512)), (Some("large"), Some("x-large")));
        let d = scratch("tiers");
        let root = d.join("cache");
        let photo = d.join("p.jpg");
        let stamp = Stamp { mtime: 7, size: 8 };
        store_in(&root, &photo, stamp, &picture(), 512).unwrap();
        assert!(root.join("x-large").join(file_name(&uri(&photo))).exists());
        assert!(load_from(&root, &photo, stamp, 512).is_some());
        assert!(store_in(&root, &photo, stamp, &picture(), 300).is_err());
        crate::testutil::remove_tree(&d);
    }
}
