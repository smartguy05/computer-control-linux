//! Which folders are his own, wherever the system keeps them, and how they are
//! called.
//!
//! One folder has several spellings: through a link (`/home` on another disk),
//! and on Windows also `c:\users\ann`, `C:/Users/ann` and `\\?\C:\Users\ann`
//! (what `Path::canonicalize` gives). `Path`'s own `==` and `starts_with` take
//! them for different places, so folders of his are only ever compared here.
//!
//! His Downloads, Documents and the like need not be in his home folder: on
//! Windows each can be moved to another drive or into OneDrive, on Linux
//! `user-dirs.dirs` says where they are.

use std::path::{Path, PathBuf};

/// Whether `path` is `folder` or in it, however both are spelled and whether or
/// not anything is there yet. On Windows upper and lower case are the same.
pub fn is_within(path: &Path, folder: &Path) -> bool {
    let _ = (path, folder);
    todo!("compare the real places")
}

/// Whether looking at `path` stays on this computer. On Windows a path to
/// another computer (`\\server\share`) or a device (`\\.\…`) does not: to look
/// whether it is there already sends that server his sign-in, so a path that a
/// model or a page wrote is checked with this BEFORE anything asks the system
/// about it. Elsewhere every path stays here.
pub fn is_local(path: &Path) -> bool {
    let _ = path;
    todo!("look at the path's prefix only")
}

/// His home folder and the folders the system knows as his.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HisFolders {
    home: Option<PathBuf>,
    /// What he calls it, and where it is.
    known: Vec<(&'static str, PathBuf)>,
}

impl HisFolders {
    /// The usual folders in `home`, and `downloads` wherever they are.
    pub fn new(home: Option<&Path>, downloads: &[PathBuf]) -> Self {
        let _ = (home, downloads);
        todo!()
    }

    /// The ones of this computer's user, where the system says they are.
    pub fn on_this_computer() -> Self {
        todo!()
    }

    /// `path` is his too, and called `name` ("Documents").
    pub fn with(self, name: &'static str, path: impl Into<PathBuf>) -> Self {
        let _ = (name, path.into());
        todo!()
    }

    /// Whether `folder` itself is one of them: its name is no page's or
    /// archive's, so it may be said aloud.
    pub fn is_one(&self, folder: &Path) -> bool {
        let _ = folder;
        todo!()
    }

    /// Whether `path` is in one of them.
    pub fn hold(&self, path: &Path) -> bool {
        let _ = path;
        todo!()
    }

    /// `folder` as said: "your home folder", "your Downloads folder" (by what
    /// the system knows it as, whatever its name on the disk is), "your Trip
    /// folder" for one in his, else "the Trip folder".
    pub fn words(&self, folder: &Path) -> String {
        let _ = folder;
        todo!()
    }
}
