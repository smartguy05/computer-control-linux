//! Which folder is watched for a step, and which of its files count. The
//! folder is the model's words: only his own folders and drives are watched
//! (`cc_tools::wait::checked_folder`).

use super::TransferHost;
use cc_core::traits::FileEvent;
use cc_core::transfer::{Kind, Start, final_of, is_partial};
use cc_tools::wait::checked_folder;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Place {
    pub folders: Vec<PathBuf>,
    /// Only this file or folder in them: the one the step makes.
    only: Option<PathBuf>,
    /// Hidden files right in here are not the step's: the settings and
    /// histories programs keep in his home folder.
    hidden: Option<PathBuf>,
}

impl Place {
    /// Every file right in `folders`.
    pub fn all_of(folders: Vec<PathBuf>) -> Self {
        Self {
            folders,
            ..Self::default()
        }
    }

    /// Where `start` puts its files, if that may be watched. `typed`: a
    /// command does it, which saves where the terminal is (his home folder,
    /// when it does not say).
    pub fn of(start: &Start, typed: bool, host: &TransferHost) -> Option<Self> {
        let home = host.home.as_deref().and_then(|h| h.canonicalize().ok());
        let named = start
            .folder
            .as_deref()
            .zip(host.home.as_deref())
            .and_then(|(raw, home)| Self::named(raw, home));
        let mut place = match named {
            Some(place) => place,
            // A copy goes nowhere else.
            None if start.kind == Kind::Copy => return None,
            None => Self {
                folders: host
                    .folders
                    .iter()
                    .filter(|f| f.is_dir())
                    .cloned()
                    .collect(),
                ..Self::default()
            },
        };
        if typed && start.folder.is_none() {
            place.folders.extend(home.clone());
        }
        place.hidden = home;
        (!place.folders.is_empty()).then_some(place)
    }

    /// The folder `raw` names; where it is not there yet, or is a file, the
    /// folder it comes in.
    fn named(raw: &str, home: &Path) -> Option<Self> {
        if let Some(folder) = checked_folder(raw, home) {
            return Some(Self::all_of(vec![folder]));
        }
        let path = Path::new(raw.trim());
        let folder = checked_folder(path.parent()?.to_str()?, home)?;
        Some(Self {
            only: Some(folder.join(path.file_name()?)),
            folders: vec![folder],
            hidden: None,
        })
    }

    pub fn admits(&self, path: &Path) -> bool {
        let name = path.file_name().unwrap_or_default();
        let hidden = self.hidden.as_deref().is_some_and(|home| {
            path.parent() == Some(home) && name.as_encoded_bytes().starts_with(b".")
        });
        let only = self
            .only
            .as_deref()
            .is_none_or(|only| path.starts_with(only) || final_of(path).as_deref() == Some(only));
        only && !hidden
    }

    /// `event` as far as it is about files that count.
    pub fn admitted(&self, event: FileEvent) -> Vec<FileEvent> {
        match event {
            FileEvent::Renamed { from, to, size } => match (self.admits(&from), self.admits(&to)) {
                (true, true) => vec![FileEvent::Renamed { from, to, size }],
                (true, false) => vec![FileEvent::Removed { path: from }],
                (false, true) => {
                    let whole = !is_partial(&to);
                    let path = to.clone();
                    let mut all = vec![FileEvent::Created { path, size }];
                    all.extend(whole.then_some(FileEvent::Closed { path: to, size }));
                    all
                }
                (false, false) => vec![],
            },
            FileEvent::Created { ref path, .. }
            | FileEvent::Grew { ref path, .. }
            | FileEvent::Closed { ref path, .. }
            | FileEvent::Removed { ref path } => {
                if self.admits(path) {
                    vec![event]
                } else {
                    vec![]
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::testing::MockFolders;
    use std::sync::Arc;

    fn host(home: &Path) -> TransferHost {
        TransferHost {
            watcher: Arc::new(MockFolders::default()),
            folders: vec![home.join("Downloads")],
            home: Some(home.to_path_buf()),
            rules: None,
        }
    }

    fn start(kind: Kind, folder: Option<&str>) -> Start {
        let folder = folder.map(str::to_string);
        Start { kind, folder }
    }

    #[test]
    fn only_what_the_step_writes_counts() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        std::fs::create_dir(home.join("Downloads")).unwrap();
        let host = host(&home);
        // A folder that is not there yet: only it, in the one it comes in.
        let copy = start(Kind::Copy, Some("~/Trip"));
        let place = Place::of(&copy, true, &host).unwrap();
        assert_eq!(place.folders, std::slice::from_ref(&home));
        assert!(place.admits(&home.join("Trip").join("1.jpg")));
        assert!(!place.admits(&home.join("notes.txt")));
        // A command that names no folder: where it runs, but for what
        // programs keep there.
        let get = start(Kind::Download, None);
        let place = Place::of(&get, true, &host).unwrap();
        assert_eq!(place.folders, [home.join("Downloads"), home.clone()]);
        assert!(place.admits(&home.join("x.iso")));
        assert!(place.admits(&home.join("Downloads").join(".com.google.Chrome.a1")));
        assert!(!place.admits(&home.join(".bash_history-0123.tmp")));
        // A click saves where the browser does.
        let place = Place::of(&get, false, &host).unwrap();
        assert_eq!(place.folders, [home.join("Downloads")]);
    }

    #[test]
    fn a_folder_that_is_not_his_is_not_watched() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        std::fs::create_dir(home.join("Downloads")).unwrap();
        let host = host(&home);
        for raw in ["/etc", "/etc/new", "~/..", "/"] {
            let copy = start(Kind::Copy, Some(raw));
            assert_eq!(Place::of(&copy, true, &host), None, "{raw}");
        }
        // A download named into nowhere still lands in his downloads.
        let get = start(Kind::Download, Some("/etc"));
        let place = Place::of(&get, false, &host).unwrap();
        assert_eq!(place.folders, [home.join("Downloads")]);
    }
}
