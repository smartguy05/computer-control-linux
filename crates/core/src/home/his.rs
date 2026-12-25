//! Which folders are his own, wherever the system keeps them, and how they are
//! called.
//!
//! His Downloads, Documents and the like need not be in his home folder: on
//! Windows each can be moved to another drive or into OneDrive, on Linux
//! `user-dirs.dirs` says where they are. Folders are compared as places
//! ([`is_within`](super::is_within)), never by their spelling.

use super::place::{drive, is_same_name, is_within, parts_in, real};
use std::path::{Path, PathBuf};

/// The folders every home has.
const USUAL: &[&str] = &[
    "Downloads",
    "Documents",
    "Pictures",
    "Videos",
    "Music",
    "Desktop",
];

/// His home folder and the folders the system knows as his.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HisFolders {
    home: Option<PathBuf>,
    /// What he calls it, and where it is.
    known: Vec<(&'static str, PathBuf)>,
}

fn same(a: &Path, b: &Path) -> bool {
    is_same_name(&real(a), &real(b))
}

/// Where the system keeps this computer's user's folders.
fn of_the_system() -> Vec<(&'static str, PathBuf)> {
    let Some(dirs) = directories::UserDirs::new() else {
        return vec![];
    };
    [
        ("Downloads", dirs.download_dir()),
        ("Documents", dirs.document_dir()),
        ("Pictures", dirs.picture_dir()),
        ("Videos", dirs.video_dir()),
        ("Music", dirs.audio_dir()),
        ("Desktop", dirs.desktop_dir()),
    ]
    .into_iter()
    .filter_map(|(name, at)| Some((name, at?.to_path_buf())))
    .collect()
}

impl HisFolders {
    /// The usual folders in `home`, and `downloads` wherever they are. With
    /// this computer's user's `home` also his other ones, where the system
    /// says they are.
    pub fn new(home: Option<&Path>, downloads: &[PathBuf]) -> Self {
        let mut his = Self {
            home: home.map(Path::to_path_buf),
            known: vec![],
        };
        for at in downloads {
            his = his.with("Downloads", at);
        }
        let Some(home) = home else {
            return his;
        };
        if super::home_dir().is_some_and(|h| same(&h, home)) {
            his.known.extend(of_the_system());
        }
        USUAL
            .iter()
            .fold(his, |his, name| his.with(name, home.join(name)))
    }

    /// The ones of this computer's user, where the system says they are.
    pub fn on_this_computer() -> Self {
        Self::new(super::home_dir().as_deref(), &[])
    }

    /// `path` is his too, and called `name` ("Documents").
    pub fn with(mut self, name: &'static str, path: impl Into<PathBuf>) -> Self {
        self.known.push((name, path.into()));
        self
    }

    pub fn home(&self) -> Option<&Path> {
        self.home.as_deref()
    }

    /// `raw` (`~`, `~/…`, or any other path) as a path, as a shell takes it.
    pub fn as_written(&self, raw: &str) -> PathBuf {
        let raw = raw.trim();
        match self.home() {
            Some(home) if raw == "~" => home.to_path_buf(),
            home => super::expand_home_in(raw, home),
        }
    }

    /// `raw` as a path, as a model means it: one in a folder that was moved out
    /// of his home folder (`~/Downloads/x.iso`) is in that folder where it is
    /// now. Not for what a command says: a shell knows of no such move
    /// ([`as_written`](Self::as_written)).
    pub fn at(&self, raw: &str) -> PathBuf {
        let path = self.as_written(raw);
        let Some(home) = self.home() else {
            return path;
        };
        let moved = self.known.iter().find_map(|(name, at)| {
            let usual = home.join(name);
            let rest = parts_in(&path, &usual)?;
            (!usual.is_dir() && at.is_dir()).then(|| at.components().chain(rest).collect())
        });
        moved.unwrap_or(path)
    }

    fn name_of(&self, folder: &Path) -> Option<&'static str> {
        let known = self.known.iter().find(|(_, at)| same(at, folder));
        known.map(|(name, _)| *name)
    }

    fn is_home(&self, folder: &Path) -> bool {
        self.home().is_some_and(|h| same(h, folder))
    }

    /// Whether `folder` itself is one of them: its name is no page's or
    /// archive's, so it may be said aloud.
    pub fn is_one(&self, folder: &Path) -> bool {
        self.is_home(folder) || self.name_of(folder).is_some()
    }

    /// Whether `path` is in one of them. Nothing is asked of another computer
    /// that `path` names ([`is_local`](super::is_local)).
    pub fn hold(&self, path: &Path) -> bool {
        let known = self.known.iter().map(|(_, at)| at.as_path());
        self.home()
            .into_iter()
            .chain(known)
            .any(|f| is_within(path, f))
    }

    /// `folder` as said: "your home folder", "your Downloads folder" (by what
    /// the system knows it as, whatever its name on the disk is), "your Trip
    /// folder" for one in his, else "the Trip folder".
    pub fn words(&self, folder: &Path) -> String {
        if self.is_home(folder) {
            return "your home folder".into();
        }
        if let Some(name) = self.name_of(folder) {
            return format!("your {name} folder");
        }
        let Some(name) = folder.file_name().map(|n| n.to_string_lossy()) else {
            return drive(folder).map_or("another folder".into(), |d| format!("the {d} drive"));
        };
        match self.hold(folder) {
            true => format!("your {name} folder"),
            false => format!("the {name} folder"),
        }
    }
}
