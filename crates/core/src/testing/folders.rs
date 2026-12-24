//! A [`FolderWatcher`] whose files a test makes up.

use crate::error::Result;
use crate::traits::{FileEvent, FolderWatch, FolderWatcher, Seen};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::{Arc, Weak};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

struct Watch {
    folders: Vec<PathBuf>,
    events: UnboundedSender<FileEvent>,
    held: Weak<()>,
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
        let at = match &event {
            FileEvent::Created { path, .. }
            | FileEvent::Grew { path, .. }
            | FileEvent::Closed { path, .. }
            | FileEvent::Removed { path } => path,
            FileEvent::Renamed { to, .. } => to,
        };
        self.keep(&event);
        for w in self.watches.lock().unwrap().iter() {
            if w.held.strong_count() > 0 && w.folders.iter().any(|f| at.starts_with(f)) {
                let _ = w.events.send(event.clone());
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
            FileEvent::Removed { path } => {
                there.retain(|s| s.path != *path);
                return;
            }
        };
        there.retain(|s| s.path != *path);
        there.push(Seen {
            path: path.clone(),
            size,
            modified: std::time::SystemTime::now(),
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
        self.watches.lock().unwrap().push(Watch {
            folders: folders.to_vec(),
            events: tx,
            held: Arc::downgrade(&held),
        });
        Ok(FolderWatch {
            there: self.there.lock().unwrap().clone(),
            events,
            keep: Box::new(held),
        })
    }

    fn free_space(&self, _folder: &Path) -> Option<u64> {
        *self.free.lock().unwrap()
    }
}
