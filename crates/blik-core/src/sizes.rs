//! A picture's size as it is shown, from the first bytes of its file (T-512): the grid asks it of many files
//! at once, so nothing is decoded and little is read.

use std::io::Read;
use std::path::Path;

use crate::check::Kind;

/// How far into a file its size is looked for, one read after the other: half the JPEGs have it in the first
/// 4 KB, nearly all in 64 KB (a camera's EXIF with its small preview), the rest behind a large colour profile or
/// maker's block. On a network mount 4 KB take a third of the time of 64.
const STEPS: [usize; 3] = [4 << 10, 64 << 10, 1 << 20];

/// Width and height of the picture at `path`, turned as its EXIF says. `None` when its first bytes do not
/// tell (a RAW, a video, a drawing) or it cannot be read.
pub fn shown_size(path: &Path) -> Option<(u32, u32)> {
    let mut file = crate::os::open_file(path).ok()?;
    let mut head = Vec::with_capacity(STEPS[0]);
    let mut read_to = |head: &mut Vec<u8>, upto: usize| {
        let more = upto.saturating_sub(head.len());
        file.by_ref().take(more as u64).read_to_end(head).ok()
    };
    read_to(&mut head, STEPS[0])?;
    let ext = path.extension().and_then(|e| e.to_str());
    match crate::check::sniff(ext.map(str::to_ascii_lowercase).as_deref(), &head)? {
        Kind::Svg => return None,
        // libheif reads the file itself and gives the size already turned
        Kind::Heif => return crate::stats::heif_dims(path),
        // its EXIF stands before its size: what tells the size tells the turn
        Kind::Jpeg => {}
        _ => {
            read_to(&mut head, STEPS[1])?;
        }
    }
    let size = loop {
        if let Some(size) = crate::decode::file_size(&head) {
            break size;
        }
        let next = STEPS.into_iter().find(|s| *s > head.len())?;
        if read_to(&mut head, next)? == 0 {
            return None;
        }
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
