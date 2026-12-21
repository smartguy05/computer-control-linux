//! Small data files shared by the daemon, the CLI and the user's text editor.
//!
//! Changes take a file lock, start from what is on disk now and replace the file in
//! one step. Reads notice edits made elsewhere. A file that no longer parses (a typo
//! in a hand edit) is never overwritten: the last good copy stays in use.

use crate::error::{CoreError, Result};
use serde::{Serialize, de::DeserializeOwned};
use std::fs;
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

/// How a [`StoreFile`] is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// For files people edit.
    Toml,
    Json,
}

type Stamp = Option<(SystemTime, u64)>;

struct Cached<T> {
    value: T,
    stamp: Stamp,
    /// Why the file on disk is not in use, until someone asks.
    problem: Option<String>,
}

/// One value kept in one file, private to the user (0600 on unix; on Windows the
/// profile folder it lives in is already private).
pub struct StoreFile<T> {
    path: PathBuf,
    format: Format,
    cached: Mutex<Option<Cached<T>>>,
}

fn stamp(path: &Path) -> Stamp {
    let m = fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Write `data` to `path` (0600) in one step.
pub fn write_private(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        make_dir(dir)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let mut f = private_file().truncate(true).open(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f); // Windows cannot rename a file that is still open.
    if let Err(e) = replace(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

/// Move `tmp` over `path`. On Windows a virus scanner or the search indexer may hold
/// `path` open for a moment, which refuses the move, so it is tried a few times.
fn replace(tmp: &Path, path: &Path) -> std::io::Result<()> {
    let tries = if cfg!(windows) { 6 } else { 1 };
    let mut last = Ok(());
    for attempt in 0..tries {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(25 * attempt));
        }
        last = fs::rename(tmp, path);
        match &last {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => continue,
            _ => break,
        }
    }
    last
}

/// Options for a new file only the user can read (0600 on unix).
fn private_file() -> fs::OpenOptions {
    let mut o = fs::OpenOptions::new();
    o.write(true).create(true);
    #[cfg(unix)]
    o.mode(0o600);
    o
}

/// Create `dir` and its parents, only the user's (0700 on unix).
fn make_dir(dir: &Path) -> Result<()> {
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    b.mode(0o700);
    b.create(dir)?;
    Ok(())
}

impl<T: Clone + Default + Serialize + DeserializeOwned> StoreFile<T> {
    pub fn new(path: impl Into<PathBuf>, format: Format) -> Self {
        Self {
            path: path.into(),
            format,
            cached: Mutex::new(None),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn read(&self) -> Result<T> {
        let text = match fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
            Err(e) => return Err(e.into()),
        };
        match self.format {
            Format::Toml => toml::from_str(&text).map_err(|e| e.to_string()),
            Format::Json => serde_json::from_str(&text).map_err(|e| e.to_string()),
        }
        .map_err(|e| CoreError::Config(format!("{}: {e}", self.path.display())))
    }

    /// The current value, re-read if the file changed.
    pub fn get(&self) -> T {
        let mut cached = self.cached.lock().unwrap();
        let now = stamp(&self.path);
        if let Some(c) = cached.as_ref()
            && c.stamp == now
        {
            return c.value.clone();
        }
        let (value, problem) = match self.read() {
            Ok(v) => (v, None),
            Err(e) => {
                tracing::warn!("{e}");
                let last = cached.take().map(|c| c.value).unwrap_or_default();
                (last, Some(e.to_string()))
            }
        };
        *cached = Some(Cached {
            value: value.clone(),
            stamp: now,
            problem,
        });
        value
    }

    /// Why the file cannot be used, reported once per change.
    pub fn take_problem(&self) -> Option<String> {
        self.get();
        self.cached.lock().unwrap().as_mut()?.problem.take()
    }

    /// Change the value on disk. Fails, changing nothing, if the file does not parse.
    pub fn update<R>(&self, change: impl FnOnce(&mut T) -> R) -> Result<R> {
        if let Some(dir) = self.path.parent() {
            make_dir(dir)?;
        }
        let lock = private_file()
            .truncate(false)
            .open(self.path.with_extension("lock"))?;
        lock.lock()?;
        let mut value = self.read()?;
        let out = change(&mut value);
        let text = match self.format {
            Format::Toml => toml::to_string_pretty(&value).map_err(|e| e.to_string()),
            Format::Json => serde_json::to_string_pretty(&value).map_err(|e| e.to_string()),
        }
        .map_err(CoreError::Config)?;
        write_private(&self.path, text.as_bytes())?;
        *self.cached.lock().unwrap() = Some(Cached {
            value,
            stamp: stamp(&self.path),
            problem: None,
        });
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::Arc;

    type Map = BTreeMap<String, u32>;

    #[test]
    fn two_handles_see_each_others_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/x.toml");
        let a = StoreFile::<Map>::new(&path, Format::Toml);
        let b = StoreFile::<Map>::new(&path, Format::Toml);
        assert!(a.get().is_empty());
        a.update(|m| m.insert("one".into(), 1)).unwrap();
        assert_eq!(b.get()["one"], 1);
        b.update(|m| m.insert("two".into(), 2)).unwrap();
        assert_eq!(a.get().len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn files_and_folders_are_private_on_unix() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/x.toml");
        StoreFile::<Map>::new(&path, Format::Toml)
            .update(|m| m.insert("one".into(), 1))
            .unwrap();
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&path.with_extension("lock")), 0o600);
        assert_eq!(mode(&dir.path().join("sub")), 0o700);
        let raw = dir.path().join("deep/raw.bin");
        write_private(&raw, b"x").unwrap();
        assert_eq!(mode(&raw), 0o600);
        assert_eq!(mode(&dir.path().join("deep")), 0o700);
    }

    #[test]
    fn write_private_replaces_and_leaves_no_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a/b/v.bin");
        write_private(&path, b"first").unwrap();
        write_private(&path, b"second, longer").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second, longer");
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["v.bin"], "only the file itself");
    }

    #[test]
    fn updates_replace_an_existing_file_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        fs::write(&path, "{\"one\": 1}").unwrap();
        let s = StoreFile::<Map>::new(&path, Format::Json);
        s.update(|m| m.insert("two".into(), 2)).unwrap();
        let back: Map = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back.len(), 2);
        let mut names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["x.json", "x.lock"]);
    }

    #[test]
    fn concurrent_updates_are_not_lost() {
        let dir = tempfile::tempdir().unwrap();
        let path = Arc::new(dir.path().join("count.json"));
        let threads: Vec<_> = (0..6)
            .map(|_| {
                let path = path.clone();
                std::thread::spawn(move || {
                    // Each thread has its own handle, as the daemon and the CLI do.
                    let s = StoreFile::<Map>::new(path.as_path(), Format::Json);
                    for _ in 0..20 {
                        s.update(|m| *m.entry("n".into()).or_default() += 1)
                            .unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let s = StoreFile::<Map>::new(path.as_path(), Format::Json);
        assert_eq!(s.get()["n"], 120);
    }

    #[test]
    fn a_broken_file_is_kept_and_reported_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.toml");
        let s = StoreFile::<Map>::new(&path, Format::Toml);
        s.update(|m| m.insert("one".into(), 1)).unwrap();
        fs::write(&path, "one = = oops").unwrap();
        assert_eq!(s.get()["one"], 1, "last good copy");
        assert!(s.update(|m| m.insert("two".into(), 2)).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "one = = oops");
        assert!(s.take_problem().is_some());
        assert!(s.take_problem().is_none());
        fs::write(&path, "three = 3").unwrap();
        assert_eq!(s.get()["three"], 3, "fixed by hand");
    }
}
