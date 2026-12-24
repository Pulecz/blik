//! XMP sidecars (T-096, D-160 G, DESIGN 14.1): the rating and the label another tool (Luminary,
//! darktable, digiKam, Lightroom, ...) wrote into `<image>.xmp` next to a picture, shown in the
//! `i` overlay. Read only: blik writes no sidecar (Luminary's answer is asked by handoff).
//!
//! The reading is copied from Luminary (../luminer), crates/luminary-core/src/xmp.rs at commit
//! 0606b16 (`read_sidecar`, `sidecar_path`, `parse_xmp_xml`, `extract_attribute`,
//! `extract_element`), under GPL-3.0-or-later by the copyright holder's grant (blik D-161;
//! Luminary itself is AGPL-3.0-only). Changed: the sidecar is opened non-blocking and read only
//! when it is a regular file of at most `MAX_BYTES` (a FIFO under the name hung the reader, a
//! huge file was read whole); a label's XML entities are decoded (`R&amp;D` showed as such); an
//! attribute may be quoted with `'` as XML allows; the text search uses `split_once`, not byte
//! slicing (clippy's `string_slice`, the Rust KB's byte-slicing lesson).

use std::fs::OpenOptions;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The largest sidecar read; a real one is a few KiB.
pub const MAX_BYTES: u64 = 1 << 20;

/// What a sidecar says.
#[derive(Debug, Default, PartialEq)]
pub struct Sidecar {
    /// xmp:Rating: 1 to 5 stars, 0 none, -1 rejected (Adobe's use); darktable's rating_stars when
    /// xmp:Rating is missing.
    pub rating: Option<i32>,
    /// xmp:Label: a colour or a word.
    pub label: Option<String>,
}

impl Sidecar {
    /// The `i` overlay's line, e.g. "XMP: rated 4 of 5, label Blue"; none when the sidecar holds
    /// neither a rating nor a label.
    pub fn line(&self) -> Option<String> {
        match (self.rating_line(), self.label_line()) {
            (None, None) => None,
            (Some(r), None) => Some(format!("XMP: {r}")),
            (None, Some(l)) => Some(format!("XMP: {l}")),
            (Some(r), Some(l)) => Some(format!("XMP: {r}, {l}")),
        }
    }
}

impl Sidecar {
    /// The `i` panel's `rating` field (T-106): "rated 4 of 5", "rejected", "rating 7" (an out of range
    /// value as it is); none for 0 or no rating.
    pub fn rating_line(&self) -> Option<String> {
        match self.rating {
            Some(-1) => Some("rejected".to_string()),
            Some(r) if (1..=5).contains(&r) => Some(format!("rated {r} of 5")),
            Some(r) if r != 0 => Some(format!("rating {r}")),
            _ => None,
        }
    }

    /// The `i` panel's `label` field (T-106): "label Blue", at most 60 characters of it (never a byte
    /// cut: a label is any UTF-8).
    pub fn label_line(&self) -> Option<String> {
        self.label
            .as_ref()
            .filter(|l| !l.trim().is_empty())
            .map(|l| format!("label {}", l.chars().take(60).collect::<String>()))
    }
}

/// The sidecar next to `image`, if there is a readable one: `<image>.xmp` (e.g. `DSC_0001.NEF.xmp`
/// for `DSC_0001.NEF`).
pub fn read_sidecar(image: &Path) -> Option<Sidecar> {
    let text = read_small(&sidecar_path(image))?;
    Some(parse(&text))
}

/// The sidecar's path for an image file.
pub fn sidecar_path(image: &Path) -> PathBuf {
    let mut xmp = image.as_os_str().to_owned();
    xmp.push(".xmp");
    PathBuf::from(xmp)
}

/// The file's text when it is a regular file of at most `MAX_BYTES`. Opened non-blocking, so a
/// FIFO under the name returns at once instead of waiting for a writer.
fn read_small(path: &Path) -> Option<String> {
    let file = crate::os::never_waits(OpenOptions::new().read(true))
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The rating and label in XMP text, as attributes (`xmp:Rating="4"`) or elements
/// (`<xmp:Rating>4</xmp:Rating>`).
pub fn parse(content: &str) -> Sidecar {
    let mut sidecar = Sidecar::default();
    if let Some(rating) =
        extract_attribute(content, "xmp:Rating").or_else(|| extract_element(content, "xmp:Rating"))
    {
        sidecar.rating = rating.trim().parse().ok();
    }
    if let Some(label) =
        extract_attribute(content, "xmp:Label").or_else(|| extract_element(content, "xmp:Label"))
    {
        let label = crate::units::value(&unescape(label.trim()));
        if !label.is_empty() {
            sidecar.label = Some(label);
        }
    }
    // darktable's rating_stars when there is no xmp:Rating
    if sidecar.rating.is_none() {
        if let Some(stars) = extract_attribute(content, "darktable:rating_stars")
            .or_else(|| extract_element(content, "darktable:rating_stars"))
        {
            sidecar.rating = stars.trim().parse().ok();
        }
    }
    sidecar
}

/// An XML attribute's value: `name="value"` or `name='value'`.
fn extract_attribute(xml: &str, name: &str) -> Option<String> {
    for quote in ['"', '\''] {
        if let Some((_, after)) = xml.split_once(&format!("{name}={quote}")) {
            return after.split_once(quote).map(|(value, _)| value.to_string());
        }
    }
    None
}

/// An XML element's text: `<name>value</name>`.
fn extract_element(xml: &str, name: &str) -> Option<String> {
    let (_, after) = xml.split_once(&format!("<{name}>"))?;
    let (value, _) = after.split_once(&format!("</{name}>"))?;
    Some(value.trim().to_string())
}

/// The longest name an entity has here, `#x10FFFF` with room for leading zeros, and its `;`.
const ENTITY_MOST: usize = 16;

/// XML's five named entities and numeric references decoded; anything else kept as written.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        // looked for close by: from every `&` to the end of the file, 1 MB of them took 16 s (T-566)
        let end = after.bytes().take(ENTITY_MOST).position(|b| b == b';');
        let decoded = end
            .and_then(|i| after.split_at_checked(i))
            .and_then(|(name, tail)| Some((entity(name)?, tail.get(1..)?)));
        match decoded {
            Some((c, tail)) => {
                out.push(c);
                rest = tail;
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The character an entity's name (between `&` and `;`) stands for.
fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => name
            .strip_prefix("#x")
            .or_else(|| name.strip_prefix("#X"))
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
            .and_then(char::from_u32),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("blik-xmp-{}-{name}", std::process::id()));
        if d.exists() {
            std::fs::remove_dir_all(&d).unwrap();
        }
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    // Luminary's own tests (xmp.rs at 0606b16): attribute and element style
    #[test]
    fn parse_xmp_rating_attribute() {
        let s = parse(r#"<rdf:Description xmp:Rating="4" xmp:Label="Blue"></rdf:Description>"#);
        assert_eq!(s.rating, Some(4));
        assert_eq!(s.label.as_deref(), Some("Blue"));
    }

    #[test]
    fn parse_xmp_element_style() {
        let s = parse("<rdf:Description><xmp:Rating>3</xmp:Rating></rdf:Description>");
        assert_eq!(s.rating, Some(3));
    }

    #[test]
    fn sidecar_path_generation() {
        assert_eq!(
            sidecar_path(Path::new("/photos/DSC_0001.NEF")),
            PathBuf::from("/photos/DSC_0001.NEF.xmp")
        );
    }

    #[test]
    fn read_missing_sidecar_returns_none() {
        assert!(read_sidecar(Path::new("/nonexistent/photo.jpg")).is_none());
    }

    /// Sidecars the way the tools write them.
    #[test]
    fn sidecars_from_the_tools_read_their_rating_and_label() {
        let dir = scratch("tools");
        let cases = [
            // Lightroom / exiftool: attributes on rdf:Description
            (
                "lr.jpg",
                r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Adobe XMP Core 7.0">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:xmp="http://ns.adobe.com/xap/1.0/"
   xmp:Rating="5"
   xmp:Label="Red"
   xmp:ModifyDate="2026-10-07T14:32:05+02:00"/>
 </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#,
                Some("XMP: rated 5 of 5, label Red"),
            ),
            // digiKam: elements
            (
                "dk.jpg",
                "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF><rdf:Description rdf:about=\"\">\n\
                 <xmp:Rating>2</xmp:Rating>\n<xmp:Label>Second pick</xmp:Label>\n\
                 </rdf:Description></rdf:RDF></x:xmpmeta>",
                Some("XMP: rated 2 of 5, label Second pick"),
            ),
            // darktable without xmp:Rating: its rating_stars
            (
                "dt.jpg",
                r#"<rdf:Description rdf:about="" darktable:rating_stars="3" darktable:xmp_version="5"/>"#,
                Some("XMP: rated 3 of 5"),
            ),
            // rejected, an entity in the label, single quotes
            (
                "rj.jpg",
                "<rdf:Description xmp:Rating='-1' xmp:Label='R&amp;D &#x263A;'/>",
                Some("XMP: rejected, label R&D \u{263A}"),
            ),
            // no rating, no label: no line
            ("none.jpg", r#"<rdf:Description xmp:Rating="0"/>"#, None),
        ];
        for (name, xml, want) in cases {
            let img = dir.join(name);
            std::fs::write(sidecar_path(&img), xml).unwrap();
            let s = read_sidecar(&img).unwrap();
            assert_eq!(s.line().as_deref(), want, "{name}: {s:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_fifo_a_folder_or_a_huge_file_under_the_name_is_no_sidecar() {
        let dir = scratch("odd");
        // a FIFO: opened non-blocking, it returns at once (a blocking open waits for a writer)
        let fifo = dir.join("f.jpg");
        let c = std::ffi::CString::new(sidecar_path(&fifo).into_os_string().into_encoded_bytes())
            .unwrap();
        // SAFETY: a valid NUL-terminated path; mkfifo touches nothing else.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        assert!(read_sidecar(&fifo).is_none());
        let folder = dir.join("d.jpg");
        std::fs::create_dir(sidecar_path(&folder)).unwrap();
        assert!(read_sidecar(&folder).is_none());
        let huge = dir.join("h.jpg");
        let mut xml = r#"<rdf:Description xmp:Rating="4"/>"#.to_string();
        xml.push_str(&" ".repeat(MAX_BYTES as usize));
        std::fs::write(sidecar_path(&huge), xml).unwrap();
        assert!(read_sidecar(&huge).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unescape_decodes_entities_and_keeps_the_rest() {
        assert_eq!(
            unescape("a &lt;b&gt; &quot;c&quot; &apos;d&apos;"),
            "a <b> \"c\" 'd'"
        );
        assert_eq!(unescape("&#65;&#x42;"), "AB");
        assert_eq!(
            unescape("fish & chips; &bogus; &"),
            "fish & chips; &bogus; &"
        );
        // a label line holds at most 60 characters, cut on a character
        let s = Sidecar {
            rating: None,
            label: Some("\u{e9}".repeat(80)),
        };
        assert_eq!(
            s.line().unwrap(),
            format!("XMP: label {}", "\u{e9}".repeat(60))
        );
    }

    #[test]
    fn rating_and_label_lines_for_the_info_fields() {
        let s = |rating, label: Option<&str>| Sidecar {
            rating,
            label: label.map(str::to_string),
        };
        assert_eq!(
            s(Some(4), None).rating_line().as_deref(),
            Some("rated 4 of 5")
        );
        assert_eq!(s(Some(-1), None).rating_line().as_deref(), Some("rejected"));
        assert_eq!(s(Some(0), None).rating_line(), None);
        assert_eq!(
            s(None, Some("Blue")).label_line().as_deref(),
            Some("label Blue")
        );
        assert_eq!(s(None, Some(" ")).label_line(), None);
        assert_eq!(s(None, None).label_line(), None);
    }

    /// auditer 015af175: 1 MB of `&` was searched to its end from each of them, 16 s in the window (T-566).
    #[test]
    fn a_label_of_ampersands_is_read_once() {
        let xml = format!(
            "<xmp:Label>{}</xmp:Label>",
            "&".repeat(MAX_BYTES as usize / 2)
        );
        let start = std::time::Instant::now();
        let label = parse(&xml).label.unwrap();
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
        assert_eq!(label.len(), crate::units::VALUE_MOST);
    }
}
