//! The decode INPUT abstraction (DESIGN.md section 4). blik must NOT assume a filesystem path: a media library organizer's
//! packed images are `/blob/<blake3>` HTTP URLs needing an `Authorization: Bearer` header, and stdin /
//! raw-bytes pipelines exist too. v0.1 implements only `File`; the other variants are the declared seam,
//! wired with the a media library organizer backend (v0.5+). Designed in now because it shapes the decode input day 0.

use std::path::PathBuf;

/// Where the encoded bytes of an image come from.
#[derive(Debug, Clone)]
pub enum Source {
    /// A local filesystem path.
    File(PathBuf),
    // Planned, not yet wired (a media library organizer backend / pipelines):
    //   Url { url: String, headers: Vec<(String, String)> },
    //   Bytes(std::sync::Arc<[u8]>),
    //   Stdin,
}

impl Source {
    /// Read the raw encoded bytes for this source. v0.1: the file contents.
    ///
    /// Reading fully into memory (rather than streaming from the path) keeps the future URL / bytes
    /// variants on the same code path; the streaming/scaled-decode fast path is O-8, deferred.
    pub fn read_bytes(&self) -> std::io::Result<Vec<u8>> {
        match self {
            Source::File(p) => std::fs::read(p),
        }
    }

    /// A short human label (the file name) for window titles and status.
    pub fn label(&self) -> String {
        match self {
            Source::File(p) => p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("?")
                .to_string(),
        }
    }

    /// A full human location for logs/verbose output: the file path (a URL for future non-file sources).
    pub fn location(&self) -> String {
        match self {
            Source::File(p) => p.display().to_string(),
        }
    }

    /// The filesystem path, if this is a `File` source - needed by cull file operations (move/trash).
    /// `None` for the future URL/bytes/stdin variants (which cannot be file-op'd).
    pub fn path(&self) -> Option<&std::path::Path> {
        match self {
            Source::File(p) => Some(p.as_path()),
        }
    }

    /// The lowercase file extension, if any - a hint for decode-backend dispatch.
    pub fn ext(&self) -> Option<String> {
        match self {
            Source::File(p) => p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase()),
        }
    }
}
