//! A picture's size as it is shown, from the first bytes of its file (T-512): the grid asks it of many files
//! at once, so nothing is decoded and little is read.

use std::io::Read;
use std::path::Path;

use crate::check::Kind;

/// Where a photo's size nearly always is, its EXIF with the small preview included.
const FIRST: u64 = 64 << 10;
/// A photo with a large colour profile or maker's block keeps it further in.
const FURTHER: u64 = 1 << 20;

/// Width and height of the picture at `path`, turned as its EXIF says. `None` when its first bytes do not
/// tell (a RAW, a video, a drawing) or it cannot be read.
pub fn shown_size(path: &Path) -> Option<(u32, u32)> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = Vec::new();
    file.by_ref().take(FIRST).read_to_end(&mut head).ok()?;
    let ext = path.extension().and_then(|e| e.to_str());
    match crate::check::sniff(ext.map(str::to_ascii_lowercase).as_deref(), &head)? {
        Kind::Svg => return None,
        // libheif reads the file itself and gives the size already turned
        Kind::Heif => return crate::stats::heif_dims(path),
        _ => {}
    }
    let size = match crate::decode::file_size(&head) {
        Some(size) => size,
        None if head.len() as u64 == FIRST => {
            file.take(FURTHER - FIRST).read_to_end(&mut head).ok()?;
            crate::decode::file_size(&head)?
        }
        None => return None,
    };
    let turned = matches!(crate::exif::read_orientation_bytes(&head), Some(5..=8));
    Some(if turned { (size.1, size.0) } else { size })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::{self, Format, Settings};

    #[test]
    fn the_size_comes_from_the_first_bytes_and_turned() {
        let dir = std::env::temp_dir().join(format!("blik-sizes-{}", std::process::id()));
        crate::testutil::remove_tree(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let img = crate::DecodedImage {
            width: 40,
            height: 30,
            rgba: vec![120; 40 * 30 * 4],
        };
        let settings = Settings {
            quality: 80,
            avif_speed: 10,
            webp_lossless: false,
        };
        for (name, format, turn, want) in [
            ("a.jpg", Format::Jpeg, None, (40, 30)),
            ("b.jpg", Format::Jpeg, Some(6), (30, 40)),
            ("c.jpg", Format::Jpeg, Some(3), (40, 30)),
            ("d.png", Format::Png, None, (40, 30)),
            ("e.webp", Format::Webp, None, (40, 30)),
        ] {
            let mut bytes = encode::encode(&img, format, settings, None).unwrap().bytes;
            // the encoder writes upright pictures: a camera's turn goes in after the start marker
            if let Some(turn) = turn {
                bytes.splice(2..2, crate::raw::orientation_app1(turn));
            }
            let path = dir.join(name);
            std::fs::write(&path, &bytes).unwrap();
            assert_eq!(shown_size(&path), Some(want), "{name}");
        }
        // the size behind a long block of the maker's: past the first read, inside the second
        let jpeg = std::fs::read(dir.join("a.jpg")).unwrap();
        let mut far = jpeg[..2].to_vec();
        for _ in 0..3 {
            far.extend_from_slice(&[0xFF, 0xEB, 0xFF, 0xFF]);
            far.extend(std::iter::repeat_n(0u8, 0xFFFF - 2));
        }
        far.extend_from_slice(&jpeg[2..]);
        std::fs::write(dir.join("far.jpg"), &far).unwrap();
        assert_eq!(shown_size(&dir.join("far.jpg")), Some((40, 30)));
        std::fs::write(dir.join("not.jpg"), b"no picture at all").unwrap();
        std::fs::write(dir.join("empty.png"), b"").unwrap();
        for bad in ["not.jpg", "empty.png", "gone.jpg"] {
            assert_eq!(shown_size(&dir.join(bad)), None, "{bad}");
        }
        crate::testutil::remove_tree(&dir);
    }
}
