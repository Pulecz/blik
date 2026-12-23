//! The languages of a video: its audio and subtitle tracks and the subtitle files beside it (T-528, D-443), for the
//! filter's `audio:` and `subs:`.
//!
//! The codes and names are the media library organizer's (`languages.txt` is written from the library it reads them
//! with: code, its other forms, English name; the most asked for first), so one line finds the same in both.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};

use crate::videotools::FFPROBE;

/// What was found of one video. A track that names no language is "".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tracks {
    /// Its tracks could be read. The files beside it are known either way.
    pub read: bool,
    /// There is no `ffprobe` to read them with.
    pub no_tool: bool,
    pub audio: Vec<String>,
    pub subs: Vec<String>,
    pub files: Vec<String>,
}

/// What a filter asks of a video's languages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    Any,
    None,
    /// A track that names no language.
    Unnamed,
    /// Its tracks could not be read.
    Unread,
    Language(String),
}

/// The values that are no language, and what each tells.
pub const WORDS: [(&str, Wanted, &str); 4] = [
    ("any", Wanted::Any, "it has one or more"),
    ("none", Wanted::None, "it has none"),
    ("und", Wanted::Unnamed, "one that names no language"),
    ("unread", Wanted::Unread, "a video that could not be read"),
];

impl Wanted {
    /// `en`, `eng`, `English`, `pt-br` or one of `WORDS`.
    pub fn named(value: &str) -> Option<Wanted> {
        let value = value.trim();
        WORDS
            .iter()
            .find(|(w, ..)| w.eq_ignore_ascii_case(value))
            .map(|(_, wanted, _)| wanted.clone())
            .or_else(|| named(value).map(Wanted::Language))
    }
}

impl Tracks {
    pub fn has_audio(&self, wanted: &Wanted) -> bool {
        self.has(&[&self.audio], wanted)
    }

    /// In the file or beside it.
    pub fn has_subs(&self, wanted: &Wanted) -> bool {
        self.has(&[&self.subs, &self.files], wanted)
    }

    fn has(&self, lists: &[&Vec<String>], wanted: &Wanted) -> bool {
        let mut all = lists.iter().flat_map(|l| l.iter());
        match wanted {
            Wanted::Any => all.next().is_some(),
            Wanted::None => self.read && all.next().is_none(),
            Wanted::Unnamed => all.any(String::is_empty),
            Wanted::Unread => !self.read,
            // pt is pt and pt-br
            Wanted::Language(l) => all.any(|have| {
                have.strip_prefix(l.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
            }),
        }
    }
}

/// A language of `languages.txt`.
#[derive(Debug)]
pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
    others: &'static str,
}

pub fn languages() -> &'static [Language] {
    static ALL: OnceLock<Vec<Language>> = OnceLock::new();
    ALL.get_or_init(|| {
        let row = |line: &'static str| {
            let (code, rest) = line.split_once('|')?;
            let (others, name) = rest.split_once('|')?;
            Some(Language { code, name, others })
        };
        include_str!("languages.txt")
            .lines()
            .filter_map(row)
            .collect()
    })
}

/// A track's stated language in its one form: the shortest code, small letters (`ger` and `deu` are `de`, `pt_BR` is
/// `pt-br`), "" for a text that names none.
pub fn code_of(stated: &str) -> String {
    let low = stated.trim().replace('_', "-").to_ascii_lowercase();
    let (base, rest) = match low.split_once('-') {
        Some((base, rest)) => (base, Some(rest)),
        None => (low.as_str(), None),
    };
    let part = |p: &str| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric());
    let letters = base.bytes().all(|b| b.is_ascii_lowercase());
    if !letters || base.is_empty() || base == "und" || !rest.is_none_or(|r| r.split('-').all(part))
    {
        return String::new();
    }
    let known = languages()
        .iter()
        .find(|l| l.code == base || l.others.split(' ').any(|o| o == base));
    let short = match (known, base.len()) {
        (Some(l), _) => l.code,
        // a language with no two-letter code keeps the one it has
        (None, 3) => base,
        _ => return String::new(),
    };
    match rest {
        Some(rest) => format!("{short}-{rest}"),
        None => short.to_string(),
    }
}

/// The language a person or a file name means: a code with a two-letter form, or the English name. `sdh`, `sub` and
/// `cut` are codes of languages too, and in a file name they say something else.
pub fn named(s: &str) -> Option<String> {
    let s = s.trim();
    let plain: String = s
        .chars()
        .map(|c| match c {
            '\u{e5}' | '\u{101}' => 'a',
            '\u{fc}' => 'u',
            c => c,
        })
        .collect();
    if let Some(l) = languages()
        .iter()
        .find(|l| l.name.eq_ignore_ascii_case(&plain))
    {
        return Some(l.code.to_string());
    }
    let code = code_of(s);
    let base = code.split('-').next().unwrap_or("");
    (base.len() == 2 || matches!(code.as_str(), "fil" | "yue")).then_some(code)
}

const SUBTITLES: [&str; 9] = [
    "srt", "vtt", "ass", "ssa", "sub", "idx", "sup", "smi", "ttml",
];

/// Which of a folder's videos have a subtitle file beside them, and in which languages. `a.srt` and `a.en.srt` are
/// `a.mkv`'s; where `a.mkv` and `a.b.mkv` both stand there, `a.b.en.srt` is the second one's alone.
fn subtitles_beside<'a>(
    names: impl Iterator<Item = &'a str> + Clone,
) -> HashMap<String, Vec<String>> {
    let parts = |name: &'a str| name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty());
    let mut stems: HashMap<String, Vec<&str>> = HashMap::new();
    for name in names.clone() {
        if let Some((stem, _)) = parts(name).filter(|_| crate::scan::is_video(Path::new(name))) {
            stems.entry(stem.to_lowercase()).or_default().push(name);
        }
    }
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for name in names {
        let is_one = |ext: &str| SUBTITLES.iter().any(|s| s.eq_ignore_ascii_case(ext));
        let Some((stem, _)) = parts(name).filter(|(_, ext)| is_one(ext)) else {
            continue;
        };
        // the longest beginning of the name, up to a dot, that is a video's
        let ends = std::iter::once(stem.len()).chain(stem.rmatch_indices('.').map(|(at, _)| at));
        let found = ends
            .filter_map(|at| stem.split_at_checked(at))
            .find_map(|(of, rest)| Some((stems.get(&of.to_lowercase())?, rest)));
        if let Some((videos, rest)) = found {
            let language = rest.split('.').find_map(named).unwrap_or_default();
            for v in videos {
                out.entry((*v).to_string())
                    .or_default()
                    .push(language.clone());
            }
        }
    }
    out
}

type Folder = Arc<OnceLock<HashMap<String, Vec<String>>>>;

/// The subtitle files of the folders one reading comes through, each folder listed once.
#[derive(Clone, Debug, Default)]
pub struct Beside(Arc<Mutex<HashMap<PathBuf, Folder>>>);

impl Beside {
    fn of(&self, video: &Path) -> Vec<String> {
        let (Some(dir), Some(name)) = (video.parent(), video.file_name()) else {
            return Vec::new();
        };
        // the lock is not held while a folder is listed
        let folder = match self.0.lock() {
            Ok(mut all) => all.entry(dir.to_path_buf()).or_default().clone(),
            Err(_) => Folder::default(),
        };
        let listed = folder.get_or_init(|| {
            let names: Vec<String> = std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().into_owned()))
                .collect();
            subtitles_beside(names.iter().map(String::as_str))
        });
        listed
            .get(name.to_string_lossy().as_ref())
            .cloned()
            .unwrap_or_default()
    }
}

/// The languages of one video: ffprobe reads the head of the file, 0.03 s here, 0.06 s from a network disk. Off the
/// window's thread. Nothing but the file itself is opened, whatever it says inside.
pub fn read(video: &Path, beside: &Beside) -> Tracks {
    let mut tracks = Tracks {
        files: beside.of(video),
        ..Tracks::default()
    };
    let mut url = OsString::from("file:");
    url.push(video);
    let out = Command::new(FFPROBE)
        .args(["-v", "error", "-protocol_whitelist", "file"])
        .args(["-show_entries", "stream=codec_type:stream_tags=language"])
        .args(["-of", "compact=print_section=0", "-i"])
        .arg(url)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match out {
        Ok(out) if out.status.success() => {
            tracks.read = true;
            (tracks.audio, tracks.subs) = stated(&String::from_utf8_lossy(&out.stdout));
        }
        Ok(_) => {}
        Err(e) => tracks.no_tool = e.kind() == std::io::ErrorKind::NotFound,
    }
    tracks
}

/// ffprobe's lines, one a track (`codec_type=audio|tag:language=jpn`): the audio and the subtitle languages.
fn stated(lines: &str) -> (Vec<String>, Vec<String>) {
    let (mut audio, mut subs) = (Vec::new(), Vec::new());
    for line in lines.lines() {
        let mut fields = line.split('|').filter_map(|f| f.split_once('='));
        let list = match fields.clone().find(|(k, _)| *k == "codec_type") {
            Some((_, "audio")) => &mut audio,
            Some((_, "subtitle")) => &mut subs,
            _ => continue,
        };
        // LANGUAGE in some files
        let named = fields.find(|(k, _)| k.eq_ignore_ascii_case("tag:language"));
        list.push(named.map_or(String::new(), |(_, l)| code_of(l)));
    }
    (audio, subs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_s_language_has_one_form() {
        for (stated, code) in [
            ("eng", "en"),
            ("EN", "en"),
            ("ger", "de"),
            ("deu", "de"),
            ("fre", "fr"),
            ("chi", "zh"),
            ("pt-BR", "pt-br"),
            ("pt_br", "pt-br"),
            (" spa ", "es"),
            ("fil", "fil"),
            ("zxx", "zxx"),
            ("und", ""),
            ("", ""),
            ("???", ""),
            ("english", ""),
            ("en-", ""),
        ] {
            assert_eq!(code_of(stated), code, "{stated:?}");
        }
    }

    #[test]
    fn a_person_names_a_language_by_code_or_english_name() {
        for (said, code) in [
            ("en", Some("en")),
            ("eng", Some("en")),
            ("English", Some("en")),
            ("japanese", Some("ja")),
            ("German", Some("de")),
            ("norwegian", Some("no")),
            ("norwegian bokm\u{e5}l", Some("nb")),
            ("pt-br", Some("pt-br")),
            ("fil", Some("fil")),
            ("sdh", None),
            ("sub", None),
            ("cut", None),
            ("forced", None),
            ("cc", None),
            ("1080p", None),
            ("", None),
            ("und", None),
            ("klingonish", None),
        ] {
            assert_eq!(named(said).as_deref(), code, "{said:?}");
        }
        assert!(languages().len() > 180 && languages().iter().all(|l| !l.name.is_empty()));
    }

    #[test]
    fn each_track_is_read_with_its_language_or_without() {
        let lines = "codec_type=video|tag:language=fre\ncodec_type=audio|tag:language=jpn\n\
                     codec_type=audio|tag:LANGUAGE=eng\ncodec_type=audio\n\
                     codec_type=subtitle|tag:Language=pt-BR\ncodec_type=subtitle\n";
        let (audio, subs) = stated(lines);
        assert_eq!(audio, ["ja", "en", ""]);
        assert_eq!(subs, ["pt-br", ""]);
    }

    #[test]
    fn a_subtitle_file_is_the_video_s_with_the_longest_name_it_begins_with() {
        for (files, want) in [
            ("a.mkv a.srt", "a.mkv="),
            ("a.mkv a.en.srt a.ger.ass", "a.mkv=en,de"),
            ("a.mkv A.EN.SRT", "a.mkv=en"),
            ("a.mkv a.en.forced.srt a.sdh.pt-BR.vtt", "a.mkv=en,pt-br"),
            ("a.mkv a.English.srt a.commentary.srt", "a.mkv=en,"),
            ("a.mkv a.b.mkv a.b.fr.srt a.fr.srt", "a.b.mkv=fr a.mkv=fr"),
            ("a.mkv a.mp4 a.ja.srt", "a.mkv=ja a.mp4=ja"),
            ("a.mkv ab.en.srt b.srt .en.srt en.srt", ""),
            ("a.mkv a.en.txt a.jpg", ""),
            (
                "scene.2020.1080p.mkv scene.2020.1080p.srt scene.srt",
                "scene.2020.1080p.mkv=",
            ),
            ("a.en.srt", ""),
        ] {
            let got = subtitles_beside(files.split(' '));
            let mut said: Vec<String> = got
                .iter()
                .map(|(v, l)| format!("{v}={}", l.join(",")))
                .collect();
            said.sort();
            assert_eq!(said.join(" "), want, "{files}");
        }
    }

    #[test]
    fn a_video_has_a_language_or_none_or_could_not_be_read() {
        let list = |l: &[&str]| l.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        let t = Tracks {
            read: true,
            audio: list(&["pt-br", ""]),
            files: list(&["de"]),
            ..Tracks::default()
        };
        let audio = |v: &str| t.has_audio(&Wanted::named(v).unwrap());
        let subs = |v: &str| t.has_subs(&Wanted::named(v).unwrap());
        assert!(
            audio("pt") && audio("Portuguese") && audio("pt-br") && audio("und") && audio("ANY")
        );
        assert!(!audio("en") && !audio("none") && !audio("unread"));
        assert!(subs("ger") && subs("any") && !subs("none") && !subs("und"));
        let broken = Tracks {
            files: list(&["de"]),
            ..Tracks::default()
        };
        assert!(broken.has_subs(&Wanted::Unread) && broken.has_subs(&Wanted::Any));
        assert!(!broken.has_audio(&Wanted::None), "nobody knows");
        let plain = Tracks {
            read: true,
            ..Tracks::default()
        };
        assert!(plain.has_audio(&Wanted::None) && plain.has_subs(&Wanted::None));
    }

    /// A real file, when ffmpeg is here to make it.
    #[test]
    fn ffprobe_s_answer_is_read_from_a_real_video() {
        let dir = std::env::temp_dir().join(format!("blik-tracks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (clip, srt) = (dir.join("a |b.mkv"), dir.join("a |b.fr.srt"));
        std::fs::write(&srt, "1\n00:00:00,000 --> 00:00:01,000\nwords\n").unwrap();
        let made = Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-f", "lavfi", "-i"])
            .args([
                "testsrc=d=1:s=64x48:r=5",
                "-f",
                "lavfi",
                "-i",
                "sine=d=1",
                "-i",
            ])
            .arg(&srt)
            .args(["-map", "0:v", "-map", "1:a", "-map", "1:a", "-map", "2:s"])
            .args(["-metadata:s:a:0", "language=jpn"])
            .args(["-metadata:s:s:0", "language=eng"])
            .arg(&clip)
            .status();
        if !made.is_ok_and(|s| s.success()) {
            std::fs::remove_dir_all(&dir).unwrap();
            eprintln!("SKIP ffprobe_s_answer_is_read_from_a_real_video: no ffmpeg");
            return;
        }
        let got = read(&clip, &Beside::default());
        let list = |l: &[&str]| l.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        let want = Tracks {
            read: true,
            no_tool: false,
            audio: list(&["ja", ""]),
            subs: list(&["en"]),
            files: list(&["fr"]),
        };
        assert_eq!(got, want);
        std::fs::write(&clip, "no video").unwrap();
        let got = read(&clip, &Beside::default());
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(!got.read && got.files == ["fr"], "{got:?}");
    }
}
