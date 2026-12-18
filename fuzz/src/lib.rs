//! Shared by blik's fuzz targets (T-295): the planted crash, the decode ceiling, the book file.

use blik_core::check::Kind;
use std::borrow::Cow;
use std::sync::{Arc, Once, OnceLock};

/// The input as a file of one format (T-295's split: one target per format, so its corpus and
/// coverage are that format's): `sig` in front unless the input already starts with it, as a seed
/// file does. blik picks a decoder by the bytes (decode.rs `backend_for`, check.rs `sniff`), so a
/// fixed extension alone would not keep a target on its format.
pub fn with_magic<'a>(sig: &[u8], data: &'a [u8]) -> Cow<'a, [u8]> {
    if data.starts_with(sig) {
        Cow::Borrowed(data)
    } else {
        Cow::Owned([sig, data].concat())
    }
}

/// With the `plant` feature, a panic behind a 3-byte check: a run must find it (the Rust KB's
/// cargo-fuzz lesson). Without it, nothing.
pub fn plant(data: &[u8]) {
    if cfg!(feature = "plant")
        && data.len() >= 3
        && data[0] == b'P'
        && data[1] == b'L'
        && data[2] == b'T'
    {
        panic!("planted crash (T-295's budget check)");
    }
}

/// Once per process: the decode ceiling at 256 MB, so a header that claims a huge picture is
/// refused by blik's own check (D-202) instead of running into libFuzzer's memory limit.
pub fn init() {
    init_mb(256);
}

/// `init` with another ceiling: the GIF targets take 4 MB, since a GIF's canvas is filled pixel by
/// pixel and at 256 MB they ran ~150 inputs a second and missed the planted crash (T-295, journal
/// 0357). Set in the target, not by the runner, so any runner of fuzz/ (auditer's `own fuzz`) gets
/// it. The first call in a process wins.
pub fn init_mb(mb: usize) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| blik_core::decode::set_max_mb(mb));
}

/// Whether blik hands `data` (named `.ext`) to `kind`'s decoder. blik picks a decoder by the bytes
/// before the extension (decode.rs `backend_for`), so an SVG or HEIF target's input that starts with
/// another format's magic fuzzes that format instead (T-295: image_svg's corpus filled with GIFs, 29 %
/// of its time in the GIF decoder); such an input is skipped.
pub fn stays_on(kind: Kind, ext: &str, data: &[u8]) -> bool {
    blik_core::check::sniff(Some(ext), data).is_none_or(|k| k == kind)
}

/// No `--http-header-fields`.
pub fn no_headers() -> Arc<[(String, String)]> {
    Arc::from(Vec::new())
}

/// The input as a book file: libarchive opens a path, so the bytes go to one file per process
/// in the run's own folder, `BLIK_FUZZ_DIR` (scripts/fuzz-run.py sets it), named .cbz. Never a
/// predictable name in the system's temporary folder (T-379): `std::fs::write` follows a link
/// another local user planted there. A runner that sets no `BLIK_FUZZ_DIR` (auditer's `own fuzz`
/// stopped at its first input on T-379's panic, T-424) gets a folder of this process's own, made
/// fresh by [`own_dir`].
pub fn as_book(data: &[u8]) -> Option<std::path::PathBuf> {
    static DIR: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    let dir = DIR
        .get_or_init(|| match std::env::var_os("BLIK_FUZZ_DIR") {
            Some(d) => Some(std::path::PathBuf::from(d)),
            None => own_dir(&std::env::temp_dir()),
        })
        .as_ref()?;
    let path = dir.join(format!("blik-fuzz-{}.cbz", std::process::id()));
    std::fs::write(&path, data).ok()?;
    Some(path)
}

/// T-424: a folder made fresh under `base` (`create_dir` refuses a name that exists, a planted
/// link included), so only this process writes into it; the name holds the pid, the clock and a
/// try count, and a taken one is tried again. Left behind with its one file, as the run's folder is.
/// Made 0700 whatever the umask (auditer 4bda70af187f2eb2): under a umask of 000 or 002 another
/// local user could put a link at the file's predictable name between this and the first write.
pub fn own_dir(base: &std::path::Path) -> Option<std::path::PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    (0..100).find_map(|n| {
        let dir = base.join(format!("blik-fuzz-{}-{nanos}-{n}", std::process::id()));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .ok()
            .map(|()| dir)
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    /// The folder is the user's alone, whatever the umask: DirBuilder's mode is masked by the
    /// umask, which can only take bits away from 0700.
    #[test]
    fn own_dir_is_made_fresh_and_private() {
        let base = std::env::temp_dir().join(format!("blik-fuzz-test-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let a = super::own_dir(&base).unwrap();
        let b = super::own_dir(&base).unwrap();
        assert_ne!(a, b, "a second call takes a new name");
        let mode = std::fs::metadata(&a).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        std::fs::remove_dir_all(&base).unwrap();
    }
}
