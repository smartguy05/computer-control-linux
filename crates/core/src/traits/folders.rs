//! Hearing from the system what happens to the files in a folder, so nobody
//! has to look at the screen (or ask a model to) for the end of a download or
//! a copy. Implemented by `cc-desktop` on inotify (ccwin: on
//! `ReadDirectoryChangesW`) and by [`crate::testing::MockFolders`].
//!
//! Names, sizes and times only: a watcher never reads, moves or runs a file,
//! and never opens one where the system tells when a writer lets go of it
//! (inotify does). Where it does not (Windows), a watcher may open a file for a
//! moment to see whether somebody still writes it, reading nothing: sharing
//! reading AND deleting, so that a rename or removal meanwhile still works, and
//! never one named as unfinished (`crate::transfer::is_partial`). It runs only
//! while a [`FolderWatch`] is held.

use crate::error::Result;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tokio::sync::mpsc::UnboundedReceiver;

/// A file that was in the folder when the watch began.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub path: PathBuf,
    pub size: u64,
    /// When it was made; when it last changed, where that is not known. (One
    /// that is only still written was made before.)
    pub made: SystemTime,
    /// When it was last written.
    pub changed: SystemTime,
}

/// What happened to one file. Never about a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileEvent {
    /// A new name, made here. One moved in from outside is `Created` and then
    /// `Closed`: it is whole.
    Created { path: PathBuf, size: u64 },
    /// Its size changed. At most about once a second for each file, however
    /// often it is written.
    Grew { path: PathBuf, size: u64 },
    /// Whoever wrote it let go of it. Also a file that was there and was
    /// written again.
    Closed { path: PathBuf, size: u64 },
    /// It has another name, both in watched folders; also over a file that was
    /// there.
    Renamed {
        from: PathBuf,
        to: PathBuf,
        size: u64,
    },
    /// It is gone.
    Removed { path: PathBuf },
    /// It was moved out of what is watched: it is somewhere else now. (Where
    /// the system does not tell the two apart: [`Removed`](Self::Removed).)
    Left { path: PathBuf },
}

impl FileEvent {
    /// The file it is about, by its name now.
    pub fn path(&self) -> &Path {
        match self {
            Self::Created { path, .. }
            | Self::Grew { path, .. }
            | Self::Closed { path, .. }
            | Self::Removed { path }
            | Self::Left { path }
            | Self::Renamed { to: path, .. } => path,
        }
    }
}

/// A watch that runs until it is dropped.
pub struct FolderWatch {
    /// The files directly in the folders as it began. A file that comes while
    /// it begins is in here, in `events`, or in both, never in neither.
    pub there: Vec<Seen>,
    pub events: UnboundedReceiver<FileEvent>,
    /// Ends the watch when dropped.
    pub keep: Box<dyn std::any::Any + Send>,
}

/// See the module docs.
pub trait FolderWatcher: Send + Sync {
    /// Watch the files directly in `folders`, and those in folders made
    /// inside them from now on (a copied or unpacked folder), at any depth. A
    /// folder that was there already is not looked into, and links are not
    /// followed. An error when none of `folders` can be watched.
    fn watch(&self, folders: &[PathBuf]) -> Result<FolderWatch>;

    /// Bytes free for the user where `folder` is; `None` when unknown.
    fn free_space(&self, _folder: &Path) -> Option<u64> {
        None
    }
}
