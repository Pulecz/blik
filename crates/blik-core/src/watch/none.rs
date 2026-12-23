//! No watch on Windows yet (T-544): every folder says that it is not followed.

use std::path::Path;

use super::{Change, Unwatched};

/// What Linux watches a folder with; here there is never one.
pub struct FolderWatch(std::convert::Infallible);

impl FolderWatch {
    pub fn start(
        _root: &Path,
        _recursive: bool,
        _wake: impl Fn() + Send + 'static,
    ) -> Result<FolderWatch, Unwatched> {
        Err(Unwatched::System)
    }

    pub fn try_next(&self) -> Option<Change> {
        match self.0 {}
    }

    pub fn try_ready(&self) -> Option<usize> {
        match self.0 {}
    }
}
