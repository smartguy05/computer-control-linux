//! A [`FolderWatcher`] whose files a test makes up.

use crate::error::Result;
use crate::traits::{FileEvent, FolderWatch, FolderWatcher, Seen};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::{Arc, Weak};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

/// `folder`, which is there, by another name than the system's own: through a
/// link beside it, on Windows in other letters.
pub fn by_another_name(folder: &Path) -> PathBuf {
    let name = folder.file_name().expect("a name").to_string_lossy();
    #[cfg(unix)]
    {
        let link = folder.with_file_name(format!("{name}-link"));
        std::os::unix::fs::symlink(folder, &link).expect("a link");
        link
    }
    #[cfg(not(unix))]
    folder.with_file_name(name.to_uppercase())
}

struct Watch {
    folders: Vec<PathBuf>,
    events: UnboundedSender<FileEvent>,
    held: Weak<()>,
}

/// `path` as a watch of `folder` names it: the folder as it was given to the
/// watch, then the file. Real watchers do that, however the test (or his home
/// folder) spells the same place. `None`: not in it.
fn as_watched(path: &Path, folder: &Path) -> Option<PathBuf> {
    if path.starts_with(folder) {
        return Some(path.to_path_buf());
    }
    let folder_is = folder.canonicalize().ok()?;
    path.ancestors().find_map(|a| {
        let inside = a.canonicalize().ok()?;
        let inside = inside.strip_prefix(&folder_is).ok()?;
        // Not `join`: an empty rest would end the name with a slash.
        let rest = path.strip_prefix(a).ok()?;
        let parts = folder.components().chain(inside.components());
        Some(parts.chain(rest.components()).collect())
    })
}

impl Watch {
    fn names(&self, path: &Path) -> Option<PathBuf> {
        self.folders.iter().find_map(|f| as_watched(path, f))
    }

    /// `event` as this watch tells it; `None` when it is not about it.
    fn told(&self, event: &FileEvent) -> Option<FileEvent> {
        let mut event = event.clone();
        match &mut event {
            FileEvent::Created { path, .. }
            | FileEvent::Grew { path, .. }
            | FileEvent::Closed { path, .. }
            | FileEvent::Removed { path }
            | FileEvent::Left { path } => *path = self.names(path)?,
            FileEvent::Renamed { from, to, .. } => {
                *to = self.names(to)?;
                if let Some(named) = self.names(from) {
                    *from = named;
                }
            }
        }
        Some(event)
    }
}

/// Tells every watch still held what the test says happened
/// ([`happen`](Self::happen)), and remembers which folders were watched.
#[derive(Default)]
pub struct MockFolders {
    /// What is there as a watch begins. What [`happen`](Self::happen)s changes it.
    pub there: Mutex<Vec<Seen>>,
    /// What `free_space` answers.
    pub free: Mutex<Option<u64>>,
    watches: Mutex<Vec<Watch>>,
}

impl MockFolders {
    /// `event` happened: every watch of a folder it is in hears of it.
    pub fn happen(&self, event: FileEvent) {
        self.keep(&event);
        let watches = self.watches.lock().unwrap();
        for w in watches.iter().filter(|w| w.held.strong_count() > 0) {
            if let Some(event) = w.told(&event) {
                let _ = w.events.send(event);
            }
        }
    }

    /// The files as `event` leaves them, for the next watch.
    fn keep(&self, event: &FileEvent) {
        let mut there = self.there.lock().unwrap();
        let (path, size) = match event {
            FileEvent::Created { path, size }
            | FileEvent::Grew { path, size }
            | FileEvent::Closed { path, size } => (path, *size),
            FileEvent::Renamed { from, to, size } => {
                there.retain(|s| s.path != *from);
                (to, *size)
            }
            FileEvent::Removed { path } | FileEvent::Left { path } => {
                there.retain(|s| s.path != *path);
                return;
            }
        };
        let now = std::time::SystemTime::now();
        let made = there.iter().find(|s| s.path == *path).map(|s| s.made);
        there.retain(|s| s.path != *path);
        there.push(Seen {
            path: path.clone(),
            size,
            made: made.unwrap_or(now),
            changed: now,
        });
    }

    /// Watches held now.
    pub fn watching(&self) -> usize {
        let watches = self.watches.lock().unwrap();
        watches.iter().filter(|w| w.held.strong_count() > 0).count()
    }

    /// The folders of every watch begun so far.
    pub fn watched(&self) -> Vec<Vec<PathBuf>> {
        let watches = self.watches.lock().unwrap();
        watches.iter().map(|w| w.folders.clone()).collect()
    }
}

impl FolderWatcher for MockFolders {
    fn watch(&self, folders: &[PathBuf]) -> Result<FolderWatch> {
        let (tx, events) = unbounded_channel();
        let held = Arc::new(());
        let watch = Watch {
            folders: folders.to_vec(),
            events: tx,
            held: Arc::downgrade(&held),
        };
        let mut there = self.there.lock().unwrap().clone();
        for seen in &mut there {
            if let Some(named) = watch.names(&seen.path) {
                seen.path = named;
            }
        }
        self.watches.lock().unwrap().push(watch);
        Ok(FolderWatch {
            there,
            events,
            keep: Box::new(held),
        })
    }

    fn free_space(&self, _folder: &Path) -> Option<u64> {
        *self.free.lock().unwrap()
    }
}
