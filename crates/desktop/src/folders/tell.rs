//! The kernel's events as [`FileEvent`]s: about files only, the two halves of
//! a move joined, growth told at most once a second, new folders followed.

use super::kernel::{Kernel, Raw, Read};
use cc_core::traits::{FileEvent, Seen};
use rustix::fs::inotify::ReadFlags;
use std::collections::{HashMap, HashSet};
use std::fs::Metadata;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// A growing file is told this often at most.
const EVERY: Duration = Duration::from_secs(1);
/// The second half of a move comes with the first, or it went elsewhere.
const HALF: Duration = Duration::from_millis(100);
/// Buffers read before what they say is told.
const READS: usize = 64;
/// How deep new folders are followed.
const DEPTH: usize = 32;

/// A file that was told, or was there.
#[derive(Debug, Clone, Copy)]
struct Known {
    size: u64,
    told: Instant,
}

/// A file or folder that was moved away, until its other half comes.
struct Moving {
    from: PathBuf,
    cookie: u32,
    folder: bool,
    since: Instant,
}

pub(super) struct Teller {
    pub kernel: Kernel,
    known: HashMap<PathBuf, Known>,
    /// The known ones written since they were told.
    growing: HashSet<PathBuf>,
    /// Folders that were there as the watch began: not looked into.
    old: HashSet<PathBuf>,
    moving: Option<Moving>,
}

/// `path` when it is a file itself: no folder, no link.
fn file(path: &Path) -> Option<Metadata> {
    path.symlink_metadata().ok().filter(Metadata::is_file)
}

/// When it was made, or last changed where the disk does not say.
fn made(meta: &Metadata) -> SystemTime {
    meta.created()
        .or_else(|_| meta.modified())
        .unwrap_or_else(|_| SystemTime::now())
}

/// When it was last written.
fn changed(meta: &Metadata) -> SystemTime {
    meta.modified().unwrap_or_else(|_| SystemTime::now())
}

fn entries(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let all = std::fs::read_dir(folder).into_iter().flatten();
    all.flatten().map(|entry| entry.path())
}

impl Teller {
    pub fn new(kernel: Kernel) -> Self {
        Self {
            kernel,
            known: HashMap::new(),
            growing: HashSet::new(),
            old: HashSet::new(),
            moving: None,
        }
    }

    pub fn watches_nothing(&self) -> bool {
        self.kernel.is_empty()
    }

    /// Watch `folders`, then list their files: one that comes meanwhile is in
    /// the list, among the events, or both.
    pub fn begin(&mut self, folders: &[PathBuf]) -> Vec<Seen> {
        for folder in folders {
            if let Err(e) = self.kernel.add(folder, false) {
                tracing::info!("a folder cannot be watched: {e}");
            }
        }
        let now = Instant::now();
        let mut there = Vec::new();
        for folder in self.kernel.folders() {
            for path in entries(&folder) {
                let Some(meta) = file(&path) else {
                    self.old.insert(path);
                    continue;
                };
                self.know(&path, meta.len(), now);
                there.push(Seen {
                    size: meta.len(),
                    made: made(&meta),
                    changed: changed(&meta),
                    path,
                });
            }
        }
        there
    }

    fn know(&mut self, path: &Path, size: u64, now: Instant) {
        self.growing.remove(path);
        let known = Known { size, told: now };
        self.known.insert(path.to_path_buf(), known);
    }

    /// When something is due though no event comes.
    pub fn next_due(&self) -> Option<Instant> {
        let growing = self.growing.iter().filter_map(|p| self.known.get(p));
        let growth = growing.map(|k| k.told + EVERY).min();
        let half = self.moving.as_ref().map(|m| m.since + HALF);
        growth.into_iter().chain(half).min()
    }

    /// What happened up to `now`; true when more is waiting to be read.
    pub fn take(&mut self, now: Instant, out: &mut Vec<FileEvent>) -> io::Result<bool> {
        let mut more = true;
        for _ in 0..READS {
            let read = self.kernel.read()?;
            if read.is_empty() {
                more = false;
                break;
            }
            for one in read {
                match one {
                    Read::Event(raw) => self.event(raw, now, out),
                    Read::Overflow => {
                        tracing::info!("the folder watch missed events; looking again");
                        for folder in self.kernel.folders() {
                            self.look_in(&folder, DEPTH, now, out);
                        }
                        self.missing(out);
                    }
                    Read::Gone(folder) => self.all_gone(&folder, out),
                }
            }
        }
        if self.moving.as_ref().is_some_and(|m| now >= m.since + HALF) {
            self.moved_out(out);
        }
        self.growth(now, out);
        Ok(more)
    }

    fn event(&mut self, raw: Raw, now: Instant, out: &mut Vec<FileEvent>) {
        let Raw { path, what, cookie } = raw;
        let folder = what.contains(ReadFlags::ISDIR);
        if what.contains(ReadFlags::MOVED_TO) {
            return self.moved_to(path, cookie, folder, now, out);
        }
        if what.contains(ReadFlags::MOVED_FROM) {
            self.moved_out(out);
            self.moving = Some(Moving {
                from: path,
                cookie,
                folder,
                since: now,
            });
        } else if folder {
            if what.contains(ReadFlags::CREATE) {
                self.follow(&path, DEPTH, now, out);
            }
        } else if what.contains(ReadFlags::CREATE) {
            self.created(&path, now, out);
        } else if what.contains(ReadFlags::MODIFY) {
            if self.known.contains_key(&path) {
                self.growing.insert(path);
            }
        } else if what.contains(ReadFlags::CLOSE_WRITE) {
            self.closed(&path, now, out);
        } else if what.contains(ReadFlags::DELETE) {
            self.gone(path, out);
        }
    }

    /// A new name: told once, and never for a link. One that is gone again
    /// already is told, for the events that follow.
    fn created(&mut self, path: &Path, now: Instant, out: &mut Vec<FileEvent>) {
        let size = match path.symlink_metadata() {
            Ok(meta) if !meta.is_file() => return,
            Ok(meta) => meta.len(),
            Err(_) => 0,
        };
        if self.known.contains_key(path) {
            return;
        }
        self.know(path, size, now);
        let path = path.to_path_buf();
        out.push(FileEvent::Created { path, size });
    }

    fn closed(&mut self, path: &Path, now: Instant, out: &mut Vec<FileEvent>) {
        let Some(known) = self.known.get(path) else {
            return;
        };
        // Renamed or removed since: its last known size.
        let size = file(path).map_or(known.size, |m| m.len());
        self.know(path, size, now);
        let path = path.to_path_buf();
        out.push(FileEvent::Closed { path, size });
    }

    /// The half of a move that nothing followed: out of what is watched.
    fn moved_out(&mut self, out: &mut Vec<FileEvent>) {
        let Some(moving) = self.moving.take() else {
            return;
        };
        let files = if moving.folder {
            self.kernel.moved(&moving.from, None);
            self.known_in(&moving.from)
        } else {
            vec![moving.from]
        };
        for path in files {
            self.growing.remove(&path);
            if self.known.remove(&path).is_some() {
                out.push(FileEvent::Left { path });
            }
        }
    }

    fn moved_to(
        &mut self,
        to: PathBuf,
        cookie: u32,
        folder: bool,
        now: Instant,
        out: &mut Vec<FileEvent>,
    ) {
        let from = match self.moving.take_if(|m| m.cookie == cookie) {
            Some(moving) => moving.from,
            None => {
                self.moved_out(out);
                // From elsewhere: whole.
                if folder {
                    self.follow(&to, DEPTH, now, out);
                } else if file(&to).is_some() {
                    self.known.remove(&to);
                    self.created(&to, now, out);
                    self.closed(&to, now, out);
                }
                return;
            }
        };
        if !folder {
            return self.renamed(&from, &to, now, out);
        }
        self.kernel.moved(&from, Some(&to));
        for path in self.known_in(&from) {
            if let Ok(rest) = path.strip_prefix(&from) {
                self.renamed(&path, &to.join(rest), now, out);
            }
        }
    }

    fn renamed(&mut self, from: &Path, to: &Path, now: Instant, out: &mut Vec<FileEvent>) {
        let before = self.known.remove(from);
        self.growing.remove(from);
        let meta = to.symlink_metadata().ok();
        if meta.as_ref().is_some_and(|m| !m.is_file()) {
            return;
        }
        let size = meta.map_or(before.map_or(0, |k| k.size), |m| m.len());
        self.know(to, size, now);
        out.push(FileEvent::Renamed {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
            size,
        });
    }

    /// A new folder: watched from now on, and the files already in it told as
    /// whole (one still written says so by growing).
    fn follow(&mut self, folder: &Path, depth: usize, now: Instant, out: &mut Vec<FileEvent>) {
        if let Err(e) = self.kernel.add(folder, true) {
            tracing::info!("a new folder cannot be watched: {e}");
        }
        self.look_in(folder, depth, now, out);
    }

    /// Tell the files of `folder` that are not known yet, and follow its new
    /// folders.
    fn look_in(&mut self, folder: &Path, depth: usize, now: Instant, out: &mut Vec<FileEvent>) {
        for path in entries(folder) {
            let Ok(meta) = path.symlink_metadata() else {
                continue;
            };
            if meta.is_dir() {
                let new = !self.old.contains(&path) && !self.kernel.watches(&path);
                if new && depth > 0 {
                    self.follow(&path, depth - 1, now, out);
                }
            } else if meta.is_file() && !self.known.contains_key(&path) {
                self.created(&path, now, out);
                self.closed(&path, now, out);
            }
        }
    }

    fn gone(&mut self, path: PathBuf, out: &mut Vec<FileEvent>) {
        self.growing.remove(&path);
        if self.known.remove(&path).is_some() {
            out.push(FileEvent::Removed { path });
        }
    }

    fn known_in(&self, folder: &Path) -> Vec<PathBuf> {
        let inside = self.known.keys().filter(|p| p.starts_with(folder));
        inside.cloned().collect()
    }

    /// `folder` and all in it can no longer be seen.
    fn all_gone(&mut self, folder: &Path, out: &mut Vec<FileEvent>) {
        for path in self.known_in(folder) {
            self.gone(path, out);
        }
    }

    /// The known files that are no longer there.
    fn missing(&mut self, out: &mut Vec<FileEvent>) {
        let missing = self.known.keys().filter(|p| file(p).is_none());
        for path in missing.cloned().collect::<Vec<_>>() {
            self.gone(path, out);
        }
    }

    /// Tell the sizes of files written since, each once a second.
    fn growth(&mut self, now: Instant, out: &mut Vec<FileEvent>) {
        let known = &self.known;
        let due = |p: &&PathBuf| known.get(*p).is_none_or(|k| now >= k.told + EVERY);
        let due: Vec<PathBuf> = self.growing.iter().filter(due).cloned().collect();
        for path in due {
            self.growing.remove(&path);
            let (Some(known), Some(meta)) = (self.known.get(&path).copied(), file(&path)) else {
                continue;
            };
            self.know(&path, meta.len(), now);
            if meta.len() != known.size {
                let size = meta.len();
                out.push(FileEvent::Grew { path, size });
            }
        }
    }
}
