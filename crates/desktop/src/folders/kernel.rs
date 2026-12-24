//! One inotify instance and the folders it watches.

use rustix::fs::inotify::{self, CreateFlags, ReadFlags, Reader, WatchFlags};
use rustix::io::Errno;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// One event, its folder's number resolved.
#[derive(Debug, Clone)]
pub(super) struct Raw {
    pub path: PathBuf,
    pub what: ReadFlags,
    /// The same on both halves of a move.
    pub cookie: u32,
}

pub(super) enum Read {
    Event(Raw),
    /// The kernel dropped events.
    Overflow,
    /// This folder is no longer watched (removed, unmounted).
    Gone(PathBuf),
}

pub(super) struct Kernel {
    fd: OwnedFd,
    folders: HashMap<i32, PathBuf>,
}

/// The instance, to wait on.
impl AsFd for Kernel {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.fd.as_fd()
    }
}

impl Kernel {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            fd: inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC)?,
            folders: HashMap::new(),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.folders.is_empty()
    }

    pub fn folders(&self) -> Vec<PathBuf> {
        self.folders.values().cloned().collect()
    }

    pub fn watches(&self, folder: &Path) -> bool {
        self.folders.values().any(|f| f == folder)
    }

    /// Watch what is directly in `folder`; not through a link when `inside`
    /// another one.
    pub fn add(&mut self, folder: &Path, inside: bool) -> io::Result<()> {
        let mut flags = WatchFlags::CREATE
            | WatchFlags::MODIFY
            | WatchFlags::CLOSE_WRITE
            | WatchFlags::MOVED_FROM
            | WatchFlags::MOVED_TO
            | WatchFlags::DELETE
            | WatchFlags::ONLYDIR
            | WatchFlags::EXCL_UNLINK;
        if inside {
            flags |= WatchFlags::DONT_FOLLOW;
        }
        let number = inotify::add_watch(&self.fd, folder, flags)?;
        self.folders.insert(number, folder.to_path_buf());
        Ok(())
    }

    /// The folder `from` and what is in it are now at `to`, or (`None`) out
    /// of what is watched.
    pub fn moved(&mut self, from: &Path, to: Option<&Path>) {
        let inside: Vec<i32> = self
            .folders
            .iter()
            .filter(|(_, path)| path.starts_with(from))
            .map(|(number, _)| *number)
            .collect();
        for number in inside {
            match to {
                Some(to) => {
                    if let Some(path) = self.folders.get_mut(&number)
                        && let Ok(rest) = path.strip_prefix(from).map(Path::to_path_buf)
                    {
                        *path = if rest.as_os_str().is_empty() {
                            to.to_path_buf()
                        } else {
                            to.join(rest)
                        };
                    }
                }
                None => {
                    self.folders.remove(&number);
                    let _ = inotify::remove_watch(&self.fd, number);
                }
            }
        }
    }

    /// One buffer of what happened since: empty when there is nothing.
    pub fn read(&mut self) -> io::Result<Vec<Read>> {
        let mut buffer = [MaybeUninit::uninit(); 16 * 1024];
        let mut reader = Reader::new(&self.fd, &mut buffer);
        let mut all = Vec::new();
        loop {
            let event = match reader.next() {
                Ok(event) => event,
                Err(Errno::AGAIN) => break,
                Err(Errno::INTR) => continue,
                Err(e) => return Err(e.into()),
            };
            let what = event.events();
            if what.contains(ReadFlags::QUEUE_OVERFLOW) {
                all.push(Read::Overflow);
            } else if what.contains(ReadFlags::IGNORED) {
                all.extend(self.folders.remove(&event.wd()).map(Read::Gone));
            } else if let (Some(folder), Some(name)) =
                (self.folders.get(&event.wd()), event.file_name())
            {
                all.push(Read::Event(Raw {
                    path: folder.join(OsStr::from_bytes(name.to_bytes())),
                    what,
                    cookie: event.cookie(),
                }));
            }
            if reader.is_buffer_empty() {
                break;
            }
        }
        Ok(all)
    }
}
