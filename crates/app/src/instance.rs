//! One running assistant per user session.
//!
//! The running copy holds an exclusive lock on `cclinux.lock` next to the IPC
//! socket for as long as it lives (the kernel drops it even after a crash), and
//! removes the socket on exit only if it is still the one it bound. Before this,
//! every copy that exited deleted the socket, so the next start could not see the
//! copy still running and a second assistant started (2026-12-21).

use std::fs::{File, OpenOptions, TryLockError};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The lock that marks the running assistant. Dropping it lets another start.
#[derive(Debug)]
pub struct Lock {
    _file: File,
}

/// Take the lock at `path`. `Ok(None)` when another process holds it.
pub fn lock(path: &Path) -> std::io::Result<Option<Lock>> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(Lock { _file: file })),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

/// Whether a process holds the lock at `path` now (a missing file: no). Only
/// looks: the shared lock it takes for that is dropped at once.
pub fn held(path: &Path) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock))
}

/// [`lock`], tried a few times over a few milliseconds: another process's
/// [`held`] holds a shared lock for a moment.
pub fn lock_soon(path: &Path) -> std::io::Result<Option<Lock>> {
    for _ in 0..4 {
        if let Some(lock) = lock(path)? {
            return Ok(Some(lock));
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    Ok(None)
}

/// The lock file for the socket at `socket`.
pub fn lock_path(socket: &Path) -> PathBuf {
    socket.with_extension("lock")
}

/// A socket this process bound: removed on exit only if it is still that one.
#[derive(Debug, Clone)]
pub struct OwnSocket {
    path: PathBuf,
    id: (u64, u64),
}

impl OwnSocket {
    /// Remember the socket just bound at `path`.
    pub fn bound(path: &Path) -> std::io::Result<Self> {
        let m = std::fs::metadata(path)?;
        Ok(Self {
            path: path.to_path_buf(),
            id: (m.dev(), m.ino()),
        })
    }

    /// Remove the socket unless another process has bound its own there since.
    pub fn remove(&self) {
        let ours = std::fs::metadata(&self.path).is_ok_and(|m| (m.dev(), m.ino()) == self.id);
        if ours {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_says_whether_another_holder_has_the_lock() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cclinux-settings.lock");
        assert!(!held(&path), "no file: nobody");
        let first = lock(&path).unwrap().expect("free at first");
        assert!(held(&path), "held, also seen from this process");
        drop(first);
        assert!(!held(&path), "a file left behind is not a holder");
        let again = lock_soon(&path).unwrap();
        assert!(again.is_some(), "looking never keeps the lock");
    }

    #[test]
    fn a_second_lock_is_refused_while_the_first_is_held() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cclinux.lock");
        let first = lock(&path).unwrap().expect("free at first");
        assert!(lock(&path).unwrap().is_none());
        drop(first);
        assert!(lock(&path).unwrap().is_some());
    }

    #[test]
    fn an_exiting_copy_leaves_another_copys_socket_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cclinux.sock");
        let _ours = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let ours = OwnSocket::bound(&path).unwrap();
        // Another copy replaced it.
        std::fs::remove_file(&path).unwrap();
        let _theirs = std::os::unix::net::UnixListener::bind(&path).unwrap();
        ours.remove();
        assert!(path.exists(), "the other copy's socket was deleted");
        OwnSocket::bound(&path).unwrap().remove();
        assert!(!path.exists());
    }

    #[test]
    fn the_lock_sits_next_to_the_socket() {
        assert_eq!(
            lock_path(Path::new("/run/user/1/cclinux.sock")),
            PathBuf::from("/run/user/1/cclinux.lock")
        );
    }
}
