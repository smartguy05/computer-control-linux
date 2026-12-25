//! Folders that are not his to look into, though they are in his home folder:
//! where programs keep their own files. A page could talk the model into
//! asking what happens there.

use cc_core::home::HisFolders;
use std::path::{Component, Path, PathBuf};

/// Whether `path` is hidden, in a hidden folder (below his downloads or home
/// folder, where it is in one), or the app's own.
pub(super) fn is_private(path: &Path, his: &HisFolders, downloads: &[PathBuf]) -> bool {
    let mut folders = downloads.iter().map(PathBuf::as_path).chain(his.home());
    let below = folders.find_map(|f| path.strip_prefix(f.canonicalize().ok()?).ok());
    let hidden = |c: Component| c.as_os_str().as_encoded_bytes().starts_with(b".");
    below.unwrap_or(path).components().any(hidden)
        || cc_core::settings::guard::is_private_path(path)
        || is_a_programs(path, his)
}

/// Whether Windows keeps programs' own files at `path`: in `AppData`, or in
/// anything it hides, below the closest folder that is one of `his`. Elsewhere
/// no folder is known for one by more than the dot of its name.
#[cfg(not(windows))]
pub fn is_a_programs(_path: &Path, _his: &HisFolders) -> bool {
    false
}

#[cfg(windows)]
pub fn is_a_programs(path: &Path, his: &HisFolders) -> bool {
    use cc_core::home::{is_local, is_same_name, real};
    use std::os::windows::fs::MetadataExt;
    /// `FILE_ATTRIBUTE_HIDDEN`. Not the system's: that is also on a folder of
    /// his with an icon of its own.
    const HIDDEN: u32 = 0x2;
    if !path.is_absolute() || !is_local(path) {
        return false;
    }
    let path = real(path);
    let app_data = his.home().map(|h| real(&h.join("AppData")));
    let kept = |at: &Path| {
        let hidden = || {
            at.symlink_metadata()
                .is_ok_and(|m| m.file_attributes() & HIDDEN != 0)
        };
        app_data.as_deref().is_some_and(|a| is_same_name(a, at)) || hidden()
    };
    // The root of a drive is always marked hidden.
    path.ancestors()
        .take_while(|at| at.file_name().is_some() && !his.is_one(at))
        .any(kept)
}
