//! Which folder is watched for a step, and which of its files count. The
//! folder is the model's words: only his own folders and drives are watched
//! (`cc_tools::wait::checked_folder`).

use super::TransferHost;
use cc_core::home::{HisFolders, is_named_in, is_same_name};
use cc_core::traits::FileEvent;
use cc_core::transfer::{Kind, Start, final_of, is_partial};
use cc_tools::wait::{checked_folder, is_a_programs};
use std::ffi::OsStr;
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
    /// when it does not say). Nothing is followed for one that names a
    /// program's own folder.
    pub fn of(start: &Start, typed: bool, host: &TransferHost) -> Option<Self> {
        let home = host.home.as_deref().and_then(|h| h.canonicalize().ok());
        let his = host.his();
        // `~/Downloads` in a command is that folder, wherever his Downloads
        // were moved; the model's own word for it is the one he has now.
        let path = start.folder.as_deref().map(|raw| match typed {
            true => his.as_written(raw),
            false => his.at(raw),
        });
        if path.as_deref().is_some_and(|p| is_a_programs(p, &his)) {
            return None;
        }
        let named = path.and_then(|path| Self::named(&path, &his));
        let mut place = match named {
            Some(place) => place,
            // A copy goes nowhere else.
            None if start.kind == Kind::Copy => return None,
            None => {
                let real = |f: &PathBuf| f.canonicalize().ok().filter(|f| f.is_dir());
                Self::all_of(host.folders.iter().filter_map(real).collect())
            }
        };
        if typed && start.folder.is_none() {
            place.folders.extend(home.clone());
        }
        // Two names of one folder: it is watched once.
        let mut seen: Vec<PathBuf> = Vec::new();
        place.folders.retain(|f| {
            let new = !seen.iter().any(|s| is_same_name(s, f));
            seen.extend(new.then(|| f.clone()));
            new
        });
        place.hidden = home;
        (!place.folders.is_empty()).then_some(place)
    }

    /// The folder `path`; where it is not there yet, or is a file, the folder
    /// it comes in.
    fn named(path: &Path, his: &HisFolders) -> Option<Self> {
        if let Some(folder) = checked_folder(path, his) {
            return Some(Self::all_of(vec![folder]));
        }
        let folder = checked_folder(path.parent()?, his)?;
        Some(Self {
            only: Some(folder.join(path.file_name()?)),
            folders: vec![folder],
            hidden: None,
        })
    }

    /// The folders watched, and the only file or folder in them that counts.
    pub fn target(&self) -> (&[PathBuf], Option<&Path>) {
        (&self.folders, self.only.as_deref())
    }

    pub fn admits(&self, path: &Path) -> bool {
        let name = path.file_name().unwrap_or_default();
        let hidden = self.hidden.as_deref().is_some_and(|home| {
            path.parent().is_some_and(|p| is_same_name(p, home)) && is_kept_there(name)
        });
        let only = self.only.as_deref().is_none_or(|only| {
            is_named_in(path, only) || final_of(path).is_some_and(|f| is_same_name(&f, only))
        });
        only && !hidden
    }

    /// `event` as far as it is about files that count.
    pub fn admitted(&self, event: FileEvent) -> Vec<FileEvent> {
        match event {
            FileEvent::Renamed { from, to, size } => match (self.admits(&from), self.admits(&to)) {
                (true, true) => vec![FileEvent::Renamed { from, to, size }],
                (true, false) => vec![FileEvent::Left { path: from }],
                (false, true) => {
                    let whole = !is_partial(&to);
                    let path = to.clone();
                    let mut all = vec![FileEvent::Created { path, size }];
                    all.extend(whole.then_some(FileEvent::Closed { path: to, size }));
                    all
                }
                (false, false) => vec![],
            },
            event if self.admits(event.path()) => vec![event],
            _ => vec![],
        }
    }
}

/// Whether programs or the system keep `name` in his home folder: a hidden
/// file, on Windows also his part of the registry (`NTUSER.DAT` and its logs,
/// written all the time).
fn is_kept_there(name: &OsStr) -> bool {
    let registry = || {
        let name = name.to_string_lossy().to_ascii_lowercase();
        cfg!(windows) && name.starts_with("ntuser.")
    };
    name.as_encoded_bytes().starts_with(b".") || registry()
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

    /// The app may be told his folders by another name than the system's: what
    /// is watched has one name only, or `wait_for` and the words at the end
    /// take his Downloads folder for somebody else's.
    #[test]
    fn what_is_watched_has_the_systems_name() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().canonicalize().unwrap().join("ann");
        std::fs::create_dir_all(real.join("Downloads")).unwrap();
        let told = cc_core::testing::by_another_name(&dir.path().join("ann"));
        let host = host(&told);
        let get = start(Kind::Download, None);
        let place = Place::of(&get, false, &host).unwrap();
        assert_eq!(place.folders, [real.join("Downloads")]);
        let place = Place::of(&get, true, &host).unwrap();
        assert_eq!(place.folders, [real.join("Downloads"), real]);
    }

    /// Downloads moved out of his home folder, which the model does not know;
    /// and one folder told twice.
    #[test]
    fn moved_downloads_are_watched_where_they_are() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (home, fetched) = (root.join("ann"), root.join("Fetched"));
        std::fs::create_dir(&home).unwrap();
        std::fs::create_dir(&fetched).unwrap();
        let told = cc_core::testing::by_another_name(&fetched);
        let host = TransferHost {
            folders: vec![told, fetched.clone()],
            ..host(&home)
        };
        for raw in [None, Some("~/Downloads"), Some("~/Downloads/x.iso")] {
            let place = Place::of(&start(Kind::Download, raw), false, &host).unwrap();
            assert_eq!(place.folders, std::slice::from_ref(&fetched), "{raw:?}");
            assert!(place.admits(&fetched.join("x.iso")), "{raw:?}");
        }
    }

    /// A shell knows nothing of a moved folder: `wget -P ~/Downloads` makes
    /// one of that name in his home folder.
    #[test]
    fn a_command_writes_where_it_says_though_downloads_were_moved() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (home, fetched) = (root.join("ann"), root.join("Fetched"));
        std::fs::create_dir(&home).unwrap();
        std::fs::create_dir(&fetched).unwrap();
        let host = TransferHost {
            folders: vec![fetched.clone()],
            ..host(&home)
        };
        let get = start(Kind::Download, Some("~/Downloads"));
        let place = Place::of(&get, true, &host).unwrap();
        assert_eq!(place.folders, std::slice::from_ref(&home));
        assert!(place.admits(&home.join("Downloads").join("x.iso")));
        assert!(!place.admits(&home.join("notes.txt")));
        // Once it is there.
        std::fs::create_dir(home.join("Downloads")).unwrap();
        let place = Place::of(&get, true, &host).unwrap();
        assert_eq!(place.folders, [home.join("Downloads")]);
    }

    /// Where Windows' programs keep their own files nothing is followed, also
    /// not in his downloads instead.
    #[cfg(windows)]
    #[test]
    fn a_programs_own_folder_is_not_watched() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        std::fs::create_dir(home.join("Downloads")).unwrap();
        std::fs::create_dir_all(home.join("AppData").join("Roaming").join("Signal")).unwrap();
        let host = host(&home);
        for raw in [
            "~/AppData/Roaming/Signal",
            r"~\appdata\roaming\signal",
            "~/AppData",
            "~/AppData/Roaming/New",
        ] {
            for kind in [Kind::Copy, Kind::Download] {
                for typed in [true, false] {
                    let place = Place::of(&start(kind, Some(raw)), typed, &host);
                    assert_eq!(place, None, "{raw}");
                }
            }
        }
    }

    /// Windows writes his part of the registry in his home folder.
    #[cfg(windows)]
    #[test]
    fn the_registry_is_no_download() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let place = Place::of(&start(Kind::Download, None), true, &host(&home)).unwrap();
        for name in ["NTUSER.DAT", "ntuser.dat.LOG1", "ntuser.ini"] {
            assert!(!place.admits(&home.join(name)), "{name}");
        }
        assert!(place.admits(&home.join("x.iso")));
    }

    /// The model writes the name as it likes; the folder is made as the
    /// program likes.
    #[cfg(windows)]
    #[test]
    fn the_letters_of_a_name_do_not_matter() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        std::fs::create_dir(home.join("Downloads")).unwrap();
        let host = host(&home);
        for raw in ["~/trip", r"~\TRIP"] {
            let copy = start(Kind::Copy, Some(raw));
            let place = Place::of(&copy, true, &host).unwrap();
            assert!(place.admits(&home.join("Trip").join("1.jpg")), "{raw}");
            assert!(!place.admits(&home.join("Tripod.jpg")), "{raw}");
        }
        let get = start(Kind::Download, Some("~/downloads/X.iso"));
        let place = Place::of(&get, true, &host).unwrap();
        let partial = home.join("Downloads").join("x.ISO.crdownload");
        assert!(place.admits(&partial));
    }
}
