//! The decode INPUT abstraction (DESIGN.md section 4). blik must NOT assume a filesystem path: a media library organizer's
//! packed images are `/blob/<blake3>` HTTP URLs needing an `Authorization: Bearer` header, and stdin /
//! raw-bytes pipelines exist too. `File` and `Url` (T-074, D-135: `http://`; T-064, D-134: `https://`;
//! fetched into memory, never written to disk) and `Archive` (a page of a comic archive, T-086, DESIGN 26:
//! read into memory from the book, never written to disk) are wired; bytes and stdin are the declared seam.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

/// The default cap on a URL picture, `[http] max_mb = 200` (D-134).
pub const HTTP_MAX_MB_DEFAULT: u64 = 200;

/// What a URL picture says when blik was built without the `http` feature.
pub const NOTE_NO_HTTP: &str = "http pictures not compiled in (cargo feature `http`)";

/// What a URL picture says with `[plugins] http = false` (D-128).
pub const NOTE_HTTP_OFF: &str = "http pictures are off ([plugins] http = false)";

/// `[plugins] http` and `[http] max_mb`, set once from the config before the first URL is read.
static HTTP_ON: AtomicBool = AtomicBool::new(true);
static HTTP_MAX_BYTES: AtomicU64 = AtomicU64::new(HTTP_MAX_MB_DEFAULT * 1024 * 1024);

/// Apply the config's `[plugins] http` and `[http] max_mb` (process-wide: the prefetch workers read
/// URLs, not the window).
pub fn configure_http(on: bool, max_mb: u64) {
    HTTP_ON.store(on, Ordering::Relaxed);
    HTTP_MAX_BYTES.store(max_mb.saturating_mul(1024 * 1024), Ordering::Relaxed);
}

/// Where the encoded bytes of an image come from.
#[derive(Debug, Clone)]
pub enum Source {
    /// A local filesystem path.
    File(PathBuf),
    /// An `http://` or `https://` picture (T-074, T-064): read into memory on each read, never written to
    /// disk; the viewer's read-ahead keeps the bytes with the picture's cache entry, so its refit and
    /// full-size decodes fetch no second time (T-297, prefetch.rs `Ready::source`). `headers` are
    /// the `--http-header-fields` (an `Authorization` for a media library organizer's `/blob` URLs), shared by every URL.
    Url {
        url: String,
        headers: Arc<[(String, String)]>,
    },
    /// A page of a comic archive (T-086, DESIGN 26): entry number `entry` of `book`, named `name`
    /// inside it; read into memory on each read (D-236), never written to disk. View-only: no path.
    Archive {
        book: Arc<PathBuf>,
        entry: u32,
        name: Arc<str>,
    },
    // Planned, not yet wired (pipelines):
    //   Bytes(std::sync::Arc<[u8]>),
    //   Stdin,
}

impl Source {
    /// A command-line or playlist entry: a URL when it starts with `http://` or `https://`, else a path.
    pub fn from_arg(s: &str, headers: &Arc<[(String, String)]>) -> Source {
        if is_url(s) {
            Source::Url {
                url: s.to_string(),
                headers: Arc::clone(headers),
            }
        } else {
            Source::File(PathBuf::from(s))
        }
    }

    /// Read the raw encoded bytes for this source: the file contents, or the URL's body.
    ///
    /// Reading fully into memory (rather than streaming from the path) keeps the URL / bytes variants on
    /// the same code path; the streaming/scaled-decode fast path is O-8, deferred.
    pub fn read_bytes(&self) -> std::io::Result<Vec<u8>> {
        match self {
            // A comic book in a folder's list (T-182): its cover, the first page.
            Source::File(p) if crate::archive::is_book_name(p) => crate::archive::cover(p),
            Source::File(p) => std::fs::read(p),
            Source::Url { url, headers } => {
                if !HTTP_ON.load(Ordering::Relaxed) {
                    return Err(std::io::Error::other(NOTE_HTTP_OFF));
                }
                http_get(url, headers, HTTP_MAX_BYTES.load(Ordering::Relaxed))
            }
            Source::Archive { book, entry, name } => crate::archive::read_page(book, *entry, name),
        }
    }

    /// A short human label (the file name, a URL's last path segment) for window titles and status.
    pub fn label(&self) -> String {
        match self {
            Source::File(p) => p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("?")
                .to_string(),
            Source::Url { url, .. } => url_last_segment(url).to_string(),
            Source::Archive { name, .. } => name.rsplit('/').next().unwrap_or(name).to_string(),
        }
    }

    /// A full human location for logs/verbose output: the file path, or the URL.
    pub fn location(&self) -> String {
        match self {
            Source::File(p) => p.display().to_string(),
            Source::Url { url, .. } => url.clone(),
            Source::Archive { book, name, .. } => format!("{}:{name}", book.display()),
        }
    }

    /// The filesystem path, if this is a `File` source - needed by cull file operations (move/trash).
    /// `None` for a URL (view-only, D-134: nothing to move, trash or write back) and a page of a comic
    /// archive (DESIGN 26).
    pub fn path(&self) -> Option<&std::path::Path> {
        match self {
            Source::File(p) => Some(p.as_path()),
            Source::Url { .. } | Source::Archive { .. } => None,
        }
    }

    /// Whether this is a page inside a comic archive (T-086): the cull keys and Delete refuse it with
    /// [`crate::archive::VIEW_ONLY`].
    pub fn is_page(&self) -> bool {
        matches!(self, Source::Archive { .. })
    }

    /// Whether this is a comic book file in a folder's list (T-182, D-237): shown by its cover,
    /// opened by Enter, culled as a file, refused by the picture tools.
    pub fn is_book(&self) -> bool {
        matches!(self, Source::File(p) if crate::archive::is_book_name(p))
    }

    /// The lowercase file extension, if any - a hint for decode-backend dispatch (decode sniffs the
    /// bytes too, so an a media library organizer `/blob/<hash>` URL with none decodes all the same).
    pub fn ext(&self) -> Option<String> {
        match self {
            Source::File(p) => p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase()),
            Source::Url { url, .. } => {
                let seg = url_last_segment(url);
                seg.rsplit_once('.')
                    .map(|(_, e)| e.to_ascii_lowercase())
                    .filter(|e| !e.is_empty() && e.len() <= 5)
            }
            Source::Archive { name, .. } => std::path::Path::new(&**name)
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase()),
        }
    }
}

impl Source {
    /// A URL's host (and port), without any `user:password@` part; `None` for a file or a book page.
    /// The `user:password@` goes first (T-375): a password may hold `?` or `#`, so cutting at those
    /// before the `@` painted the user and part of the password in the waiting line.
    pub fn host(&self) -> Option<&str> {
        let Source::Url { url, .. } = self else {
            return None;
        };
        let rest = url.split_once("://").map_or(url.as_str(), |(_, r)| r);
        let authority = rest.split('/').next().unwrap_or(rest);
        let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
        Some(host.split(['?', '#']).next().unwrap_or(host))
    }

    /// The viewer's line while this picture is not on screen yet (T-313): a URL whose bytes are not
    /// in (`bytes_in` false) is still being fetched, from its host; anything else is decoding.
    /// `position` is the "N of M" of the list.
    pub fn waiting_line(&self, bytes_in: bool, position: &str) -> String {
        match self.host() {
            Some(host) if !bytes_in => format!("fetching {position} from {host} ..."),
            _ => format!("decoding {position} ..."),
        }
    }
}

/// Whether a command-line or playlist entry is a URL (http or https).
pub fn is_url(s: &str) -> bool {
    let lower = s.get(..8).unwrap_or(s).to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// mpv's `--http-header-fields`: `Name: value` fields separated by commas. A field without a colon or
/// with an empty name is an error (fail loudly: a typo would otherwise send no login at all).
pub fn parse_header_fields(s: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for field in s.split(',').map(str::trim).filter(|f| !f.is_empty()) {
        let (name, value) = field
            .split_once(':')
            .ok_or_else(|| format!("--http-header-fields: '{field}' is not 'Name: value'"))?;
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err(format!(
                "--http-header-fields: '{field}' has no valid header name"
            ));
        }
        out.push((name.to_string(), value.trim().to_string()));
    }
    Ok(out)
}

/// mpv's `--image-display-duration`: seconds (> 0, finite) per picture, or `inf` (hold) = `None`.
pub fn parse_display_duration(s: &str) -> Result<Option<f32>, String> {
    if s == "inf" {
        return Ok(None);
    }
    match s.parse::<f32>() {
        Ok(secs) if secs > 0.0 && secs.is_finite() => Ok(Some(secs)),
        _ => Err("--image-display-duration needs seconds (> 0) or inf".to_string()),
    }
}

/// The last non-empty path segment of a URL (query and fragment dropped), else its host.
fn url_last_segment(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let mut parts = rest.split('/');
    let host = parts.next().unwrap_or(rest);
    parts.rfind(|p| !p.is_empty()).unwrap_or(host)
}

/// The cap check on a declared `Content-Length`, before any byte of the body is read.
#[cfg_attr(not(feature = "http"), allow(dead_code))]
fn check_length(declared: Option<u64>, max: u64) -> std::io::Result<()> {
    match declared {
        Some(n) if n > max => Err(std::io::Error::other(format!(
            "the picture is {} MB, more than the {} MB cap",
            n.div_ceil(1024 * 1024),
            max / (1024 * 1024)
        ))),
        _ => Ok(()),
    }
}

#[cfg(feature = "http")]
fn http_get(url: &str, headers: &[(String, String)], max: u64) -> std::io::Result<Vec<u8>> {
    use std::sync::OnceLock;
    use std::time::Duration;
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    // One agent for the process, made on the first URL (a local-file start never sets up TLS): its
    // connection pool keeps loopback connections to a media library organizer open. https verifies against the system's
    // certificates (rustls-platform-verifier; `SSL_CERT_FILE` / `SSL_CERT_DIR` override them).
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    let agent = AGENT.get_or_init(|| {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(60)))
            .max_redirects(5)
            .user_agent(concat!("blik/", env!("CARGO_PKG_VERSION")))
            .build()
            .into()
    });
    let mut req = agent.get(url);
    for (name, value) in headers {
        req = req.header(name, value);
    }
    let err = |e: ureq::Error| std::io::Error::other(e.to_string());
    let mut resp = req.call().map_err(err)?;
    let declared = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok());
    check_length(declared, max)?;
    resp.body_mut()
        .with_config()
        .limit(max)
        .read_to_vec()
        .map_err(|e| match e {
            ureq::Error::BodyExceedsLimit(_) => check_length(Some(max + 1), max).unwrap_err(),
            other => err(other),
        })
}

#[cfg(not(feature = "http"))]
fn http_get(_url: &str, _headers: &[(String, String)], _max: u64) -> std::io::Result<Vec<u8>> {
    Err(std::io::Error::other(NOTE_NO_HTTP))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_headers() -> Arc<[(String, String)]> {
        Arc::from(Vec::new())
    }

    /// T-313: a URL picture says "fetching" from its host until its bytes are in, then "decoding"; a
    /// file only ever says "decoding"; a password in the URL never reaches the screen.
    #[test]
    fn the_waiting_line_says_fetching_until_a_urls_bytes_are_in() {
        let url = Source::from_arg(
            "https://upload.wikimedia.org/wikipedia/commons/a/a1/x.jpg?w=1",
            &no_headers(),
        );
        assert_eq!(url.host(), Some("upload.wikimedia.org"));
        assert_eq!(
            url.waiting_line(false, "1 of 3"),
            "fetching 1 of 3 from upload.wikimedia.org ..."
        );
        assert_eq!(url.waiting_line(true, "1 of 3"), "decoding 1 of 3 ...");
        let file = Source::from_arg("/pics/a.jpg", &no_headers());
        assert_eq!(file.host(), None);
        assert_eq!(file.waiting_line(false, "2 of 3"), "decoding 2 of 3 ...");
        let secret = Source::from_arg("http://me:pw@127.0.0.1:9997/blob/ab", &no_headers());
        assert_eq!(secret.host(), Some("127.0.0.1:9997"));
        assert!(!secret.waiting_line(false, "1 of 1").contains("pw"));
    }

    /// T-375: a password holding `?` or `#` never reaches the waiting line, and an `@` in the path is
    /// not taken for the end of a login.
    #[test]
    fn a_password_with_query_or_fragment_marks_stays_off_the_screen() {
        for url in [
            "https://me:p?ss@example.org/a.jpg",
            "https://me:p#ss@example.org/a.jpg",
            "https://me:p?s#s@example.org:8443/a.jpg?w=1#top",
        ] {
            let s = Source::from_arg(url, &no_headers());
            let host = s.host().unwrap();
            assert!(host.starts_with("example.org"), "{url}: {host}");
            let line = s.waiting_line(false, "1 of 1");
            assert!(
                !line.contains("me") && !line.contains("ss"),
                "{url}: {line}"
            );
        }
        let s = Source::from_arg("https://example.org/u/@name/a.jpg?x=@y", &no_headers());
        assert_eq!(s.host(), Some("example.org"));
        let s = Source::from_arg("https://example.org?q=1", &no_headers());
        assert_eq!(s.host(), Some("example.org"));
    }

    #[test]
    fn urls_are_told_from_paths() {
        assert!(is_url("http://127.0.0.1:9997/blob/ab"));
        assert!(is_url("HTTPS://example.org/a.jpg"));
        assert!(!is_url("/home/user/http://x.jpg"));
        assert!(!is_url("httpd.jpg"));
        assert!(!is_url("ftp://h/a.jpg"));
        assert!(!is_url(""));
        assert!(matches!(
            Source::from_arg("http://h/a.jpg", &no_headers()),
            Source::Url { .. }
        ));
        assert!(matches!(
            Source::from_arg("a.jpg", &no_headers()),
            Source::File(_)
        ));
    }

    #[test]
    fn url_sources_label_and_hint_but_have_no_path() {
        let s = Source::from_arg("http://h:1/blob/abc123?fit=1920", &no_headers());
        assert_eq!(s.label(), "abc123");
        assert_eq!(s.ext(), None);
        assert!(s.path().is_none());
        assert_eq!(s.location(), "http://h:1/blob/abc123?fit=1920");
        let s = Source::from_arg("http://h/p/Photo.JPG#x", &no_headers());
        assert_eq!(s.label(), "Photo.JPG");
        assert_eq!(s.ext().as_deref(), Some("jpg"));
        assert_eq!(
            Source::from_arg("http://host.example/", &no_headers()).label(),
            "host.example"
        );
    }

    #[test]
    fn header_fields_parse_mpv_style_and_refuse_typos() {
        assert_eq!(
            parse_header_fields("Authorization: Bearer abc"),
            Ok(vec![("Authorization".into(), "Bearer abc".into())])
        );
        assert_eq!(
            parse_header_fields("A: 1, B:2 ,"),
            Ok(vec![("A".into(), "1".into()), ("B".into(), "2".into())])
        );
        assert_eq!(parse_header_fields(""), Ok(vec![]));
        assert!(parse_header_fields("Authorization Bearer abc").is_err());
        assert!(parse_header_fields(": x").is_err());
        assert!(parse_header_fields("Bad Name: x").is_err());
    }

    #[test]
    fn display_duration_takes_seconds_or_inf() {
        assert_eq!(parse_display_duration("5"), Ok(Some(5.0)));
        assert_eq!(parse_display_duration("0.5"), Ok(Some(0.5)));
        assert_eq!(parse_display_duration("inf"), Ok(None));
        for bad in ["0", "-1", "nan", "infinity", "", "5s"] {
            assert!(parse_display_duration(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_cap_refuses_a_declared_length_over_it() {
        let max = HTTP_MAX_MB_DEFAULT * 1024 * 1024;
        assert!(check_length(None, max).is_ok());
        assert!(check_length(Some(max), max).is_ok());
        let e = check_length(Some(max + 1), max).unwrap_err().to_string();
        assert!(e.contains("201 MB, more than the 200 MB cap"), "{e}");
    }

    #[cfg(feature = "http")]
    #[test]
    fn https_reaches_tls_instead_of_a_refusal() {
        // Port 1 on loopback refuses the connection: the error is the connection's, not a note.
        let s = Source::from_arg("https://127.0.0.1:1/a.jpg", &no_headers());
        let e = s.read_bytes().unwrap_err().to_string();
        assert!(
            !e.contains("not compiled in") && !e.contains("[plugins]"),
            "{e}"
        );
    }

    #[cfg(feature = "http")]
    #[test]
    fn a_loopback_server_is_read_with_the_headers_and_capped() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;
        // A one-shot server per request: answers "ok" bytes if the Authorization header came, else 401;
        // the third request declares a body over the cap.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            for (n, conn) in listener.incoming().take(3).enumerate() {
                let mut conn = conn.unwrap();
                let mut auth = false;
                let mut reader = BufReader::new(conn.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line
                        .to_ascii_lowercase()
                        .starts_with("authorization: bearer t0k")
                    {
                        auth = true;
                    }
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                }
                let reply = match (n, auth) {
                    (2, _) => format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        HTTP_MAX_MB_DEFAULT * 1024 * 1024 + 1
                    ),
                    (_, true) => {
                        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                            .to_string()
                    }
                    (_, false) => {
                        "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            .to_string()
                    }
                };
                conn.write_all(reply.as_bytes()).unwrap();
            }
        });
        let url = format!("http://127.0.0.1:{port}/blob/ab");
        let auth: Arc<[(String, String)]> =
            Arc::from(parse_header_fields("Authorization: Bearer t0k").unwrap());
        assert_eq!(
            Source::from_arg(&url, &auth).read_bytes().unwrap(),
            b"ok".to_vec()
        );
        let e = Source::from_arg(&url, &no_headers())
            .read_bytes()
            .unwrap_err()
            .to_string();
        assert!(e.contains("401"), "{e}");
        let e = Source::from_arg(&url, &auth)
            .read_bytes()
            .unwrap_err()
            .to_string();
        assert!(e.contains("more than the 200 MB cap"), "{e}");
        server.join().unwrap();
    }
}
