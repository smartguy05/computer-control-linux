//! What a file's name says about it: still being written, and by which name
//! it will be known.

use super::Kind;
use std::path::{Path, PathBuf};

/// Endings of files a browser or a download tool is still writing.
pub const PARTIAL: &[&str] = &[
    ".part",
    ".crdownload",
    ".download",
    ".partial",
    ".tmp",
    ".opdownload",
];

/// The ones nothing but an unfinished download has: a copied folder may well
/// hold a finished `notes.tmp`.
const ONLY_DOWNLOADS: &[&str] = &[".crdownload", ".opdownload", ".part"];

fn name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Whether `path` is named like a file still being downloaded: one of
/// [`PARTIAL`], or a hidden name (Chrome's first one).
pub fn is_partial(path: &Path) -> bool {
    let name = name(path);
    name.starts_with('.') || PARTIAL.iter().any(|p| name.ends_with(p))
}

/// Whether `path` is named as only a browser names a file it is fetching.
pub(super) fn is_browsers(path: &Path) -> bool {
    let name = name(path);
    let endings = [".crdownload", ".opdownload"];
    name.starts_with('.') || endings.iter().any(|e| name.ends_with(e))
}

/// Whether a file of a `kind` at `path` is unfinished by its name, however
/// still it is.
pub(super) fn unfinished(kind: Kind, path: &Path) -> bool {
    match kind {
        Kind::Download => is_partial(path),
        Kind::Copy => {
            let name = name(path);
            ONLY_DOWNLOADS.iter().any(|p| name.ends_with(p))
        }
    }
}

/// `x.iso` of `x.iso.crdownload`.
pub fn final_of(partial: &Path) -> Option<PathBuf> {
    let name = partial.file_name()?.to_str()?;
    let lower = name.to_ascii_lowercase();
    let ending = PARTIAL.iter().find(|p| lower.ends_with(*p))?;
    let stem = &name[..name.len() - ending.len()];
    (!stem.is_empty()).then(|| partial.with_file_name(stem))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_tells_an_unfinished_download() {
        for (kind, file, want) in [
            (Kind::Download, "x.iso.crdownload", true),
            (Kind::Download, ".com.google.Chrome.a1", true),
            (Kind::Download, "x.iso", false),
            (Kind::Copy, "notes.tmp", false),
            (Kind::Copy, ".bashrc", false),
            (Kind::Copy, "x.iso.part", true),
        ] {
            assert_eq!(unfinished(kind, Path::new(file)), want, "{kind:?} {file}");
        }
        assert_eq!(
            final_of(Path::new("/d/É.ISO.CRDOWNLOAD")),
            Some("/d/É.ISO".into())
        );
        assert_eq!(final_of(Path::new("/d/x.iso")), None);
        assert_eq!(final_of(Path::new("/d/.part")), None);
    }
}
