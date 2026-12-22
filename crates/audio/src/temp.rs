//! A temp file removed when its guard goes, also when the future using it is
//! dropped mid-run (a wake word check given up on, a reply stopped), so no
//! `stt-*.wav` or `tts-*.wav` is left behind.

use std::path::{Path, PathBuf};

/// Owns one path from `cc_core::app::AppId::temp_path` (its own per call).
pub(crate) struct TempFile(PathBuf);

impl TempFile {
    /// A fresh path for `stem` and `ext`; nothing is created yet.
    pub(crate) fn new(stem: &str, ext: &str) -> Self {
        Self(cc_core::app::current().temp_path(stem, ext))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_goes_with_its_guard() {
        let temp = TempFile::new("test", "tmp");
        std::fs::write(temp.path(), b"x").unwrap();
        let path = temp.path().to_path_buf();
        assert!(path.exists());
        drop(temp);
        assert!(!path.exists());
    }
}
