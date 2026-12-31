//! The one way into libmpv, ffmpeg and ffprobe (T-564, T-565; D-463). Both programs read some names as addresses
//! (`x:/y`, `concat:a`, `-`) and open what a list names. So blik decides what a name is, by `source::is_url` alone: an
//! address goes out as it is, a file with its whole path, a list as the copy blik wrote (`edl.rs`).

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

/// What libmpv gets for one file or address: the words after `loadfile`.
#[derive(Debug, PartialEq)]
pub struct Playable {
    pub sent: OsString,
    /// Options of this file alone.
    pub options: Option<String>,
    /// The same as text when it is an address. Asked once, here: a name that is no UTF-8 is a file, whatever a text made
    /// from it reads like (T-639).
    pub address: Option<String>,
}

/// Lets libmpv open the files a file names (D-448).
const FOLLOW: &str = "access-references=yes";

/// ffmpeg's readers for videos, sounds and subtitles. The ones for lists (hls, dash, concat, sdp, imf) and devices are
/// not among them.
pub const FORMATS: &str = "matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,avi,asf,asf_o,flv,live_flv,mpeg,mpegts,mpegvideo,m4v,\
h264,hevc,vvc,av1,obu,ivf,ogg,rm,dv,mxf,nut,wtv,gif,yuv4mpegpipe,wav,w64,aiff,flac,mp3,aac,ac3,eac3,truehd,dts,dtshd,\
ape,tta,wv,caf,amr,ass,srt,webvtt,sup,vobsub,microdvd,mpl2,mpsub,sami,subviewer,subviewer1,realtext,jacosub,lrc,stl,\
pjs,vplayer,scc,tedcaptions,aqtitle";

/// `given` as libmpv may have it, or why it may not.
pub fn playable(given: &OsStr) -> Result<Playable, String> {
    if let Some(url) = given.to_str().filter(|g| crate::source::is_url(g)) {
        return Ok(Playable {
            sent: given.to_owned(),
            options: Some(FOLLOW.to_string()),
            address: Some(url.to_string()),
        });
    }
    let path = Path::new(given);
    if crate::edl::is_edl(path) {
        let copy = crate::edl::own_copy(path)?.into_os_string();
        note(&copy, given);
        // blik looked at every file of the list. Should one change before libmpv opens it, still no list is read in
        // its place and nothing is fetched: mpv's own http and ffmpeg's are off (an older mpv has the second only)
        let formats = format!("format_whitelist={FORMATS}");
        let options = format!(
            "{FOLLOW},curl-enabled=no,stream-lavf-o-append=protocol_whitelist=file,demuxer-lavf-o-append=%{}%{formats}",
            formats.len()
        );
        return Ok(Playable {
            sent: copy,
            options: Some(options),
            address: None,
        });
    }
    let sent = whole(path);
    note(&sent, given);
    Ok(Playable {
        sent,
        options: None,
        address: None,
    })
}

/// `path` with the folders before it, as it is when it has them.
fn whole(path: &Path) -> OsString {
    if path.is_absolute() {
        return path.as_os_str().to_owned();
    }
    std::path::absolute(path).map_or_else(|_| path.as_os_str().to_owned(), Into::into)
}

/// ffmpeg's and ffprobe's words for reading `src`: this file, as a file, and no list.
pub fn ffmpeg_input(src: &Path) -> Vec<OsString> {
    let words = [
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        FORMATS,
        "-i",
    ];
    let mut args: Vec<OsString> = words.iter().map(OsString::from).collect();
    args.push(ffmpeg_file(src));
    args
}

/// ffmpeg's name for the file `path`.
pub fn ffmpeg_file(path: &Path) -> OsString {
    let mut url = OsString::from("file:");
    url.push(whole(path));
    url
}

/// The names that went out differently: libmpv says the sent one when asked for its `path`.
static GIVEN: Mutex<Option<HashMap<OsString, OsString>>> = Mutex::new(None);

fn note(sent: &OsStr, given: &OsStr) {
    if sent == given {
        return;
    }
    let mut held = GIVEN.lock().unwrap_or_else(PoisonError::into_inner);
    held.get_or_insert_default()
        .insert(sent.to_owned(), given.to_owned());
}

/// libmpv's answer with every name as blik was given it.
pub fn as_given(answer: OsString) -> OsString {
    let held = GIVEN.lock().unwrap_or_else(PoisonError::into_inner);
    match held.as_ref().and_then(|h| h.get(&answer)) {
        Some(given) => given.clone(),
        None => answer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_never_an_address() {
        let here = std::env::current_dir().unwrap();
        for name in [
            "x:/y.mp4",
            "http:a.mp4",
            "edl://a.mp4",
            "-",
            "-v.mp4",
            "concat:a.mp4",
            "ftp://h/a.mp4",
        ] {
            let p = playable(name.as_ref()).unwrap();
            assert!(Path::new(&p.sent).starts_with(&here), "{name}");
            assert_eq!(p.options, None, "{name}");
            assert!(as_given(p.sent).to_str().unwrap().ends_with('4') || name == "-");
        }
        let p = playable("/v/x:/y.mp4".as_ref()).unwrap();
        assert_eq!((p.sent.to_str(), p.options), (Some("/v/x:/y.mp4"), None));
        let p = playable("https://h/a.mp4".as_ref()).unwrap();
        assert_eq!(p.sent, "https://h/a.mp4");
        assert_eq!(p.options.as_deref(), Some(FOLLOW));
        assert_eq!(ffmpeg_file("/v/a:b.mp4".as_ref()), "file:/v/a:b.mp4");
    }

    /// Audit entry 25: two names that read alike once their odd bytes are replaced are two files.
    #[cfg(unix)]
    #[test]
    fn a_name_keeps_its_bytes() {
        let name = |b: &[u8]| crate::os::name_of(b.to_vec()).unwrap();
        for given in [name(b"caf\xe9.mp4"), name(b"caf\xe8.mp4")] {
            let p = playable(&given).unwrap();
            assert!(crate::os::bytes(&p.sent).ends_with(crate::os::bytes(&given)));
            assert_eq!(as_given(p.sent), given);
        }
        // T-639: whether it is an address is asked of the bytes, once
        let p = playable(&name(b"http://h/\xe9.mp4")).unwrap();
        assert_eq!(p.address, None, "a file, whatever it reads like");
        let p = playable("http://h/e.mp4".as_ref()).unwrap();
        assert_eq!(p.address.as_deref(), Some("http://h/e.mp4"));
    }

    #[test]
    fn libmpv_gets_blik_s_own_list_and_says_the_given_name() {
        let d = crate::testutil::temp_root().join("playable");
        std::fs::create_dir_all(&d).unwrap();
        let list = d.join("My list.edl");
        std::fs::write(&list, "# mpv EDL v0\nnone.mkv,1,2\n").unwrap();
        let p = playable(list.as_os_str()).unwrap();
        assert_ne!(p.sent, list);
        let sent = Path::new(&p.sent);
        assert_eq!(sent.file_name(), list.file_name());
        assert_eq!(as_given(p.sent.clone()), list.as_os_str());
        assert!(p.options.unwrap().starts_with(FOLLOW));
        let held = std::fs::read_to_string(sent).unwrap();
        let file = d.join("none.mkv").display().to_string();
        assert_eq!(
            held,
            format!("# mpv EDL v0\n%{}%{file},start=1,length=2\n", file.len())
        );
        // the same list goes to the same place
        assert_eq!(playable(list.as_os_str()).unwrap().sent, p.sent);
        std::fs::write(&list, "# mpv EDL v0\nhttp://h/a\n").unwrap();
        assert!(playable(list.as_os_str()).is_err());
        std::fs::remove_dir_all(&d).unwrap();
        std::fs::remove_dir_all(sent.parent().unwrap()).unwrap();
    }
}
