//! The file a background task produced (a download, a saved document): named
//! by the task's hand-off or found as the newest finished file in a downloads
//! folder since the task began, and kept only when it is a real file inside
//! the user's own folders (never the app's settings). It is only ever shown in
//! its folder, never opened or run.

use cc_core::settings::guard::is_private_path;
use cc_core::transfer::{PARTIAL, is_partial};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// `raw` (from the hand-off: absolute, `~/…`, or relative to the home folder)
/// as a file that exists inside `home` and is not private; `None` otherwise.
pub fn checked_file(raw: &str, home: &Path) -> Option<PathBuf> {
    let raw = raw.trim();
    if raw.is_empty() || raw.contains("://") {
        return None;
    }
    let path = cc_core::home::expand_home_in(raw, Some(home));
    let path = if path.is_absolute() {
        path
    } else {
        home.join(path)
    };
    let real = path.canonicalize().ok()?;
    let home = home.canonicalize().ok()?;
    let ok = real.starts_with(&home)
        && real != home
        && real.is_file()
        && !is_private_path(&real)
        && !is_partial(&real);
    ok.then_some(real)
}

/// The newest finished file directly in one of `dirs`, changed at or after
/// `since` (a task's start), checked with [`checked_file`].
pub fn newest_since(dirs: &[PathBuf], since: SystemTime, home: &Path) -> Option<PathBuf> {
    dirs.iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let changed = meta.modified().ok()?;
            (meta.is_file() && changed >= since && !is_partial(&e.path()))
                .then(|| (changed, e.path()))
        })
        .max_by_key(|(changed, _)| *changed)
        .and_then(|(_, p)| checked_file(&p.to_string_lossy(), home))
}

/// Files are stamped with a coarser clock than the task's start: one made just
/// after it can look a little older.
const CLOCK: std::time::Duration = std::time::Duration::from_millis(20);

/// Files directly in `dirs` that a browser or download tool is still writing
/// (`.crdownload`, `.part` …), changed at or after `since`.
pub fn partial_since(dirs: &[PathBuf], since: SystemTime) -> Vec<PathBuf> {
    dirs.iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            PARTIAL.iter().any(|p| name.ends_with(p))
                && e.metadata()
                    .and_then(|m| m.modified())
                    .is_ok_and(|changed| changed + CLOCK >= since)
        })
        .map(|e| e.path())
        .collect()
}

/// Where `file` is, as said: "your Downloads folder", "your home folder",
/// "the Trip folder".
pub fn folder_words(file: &Path, home: &Path) -> String {
    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    let Some(dir) = file.parent() else {
        return "a folder".into();
    };
    if dir == home {
        return "your home folder".into();
    }
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "a".into());
    if dir.starts_with(&home) {
        format!("your {name} folder")
    } else {
        format!("the {name} folder")
    }
}

/// The folders a task's downloads land in: the user's downloads folder and
/// `~/Downloads` (the back desk's browser has its own settings, so it may not
/// know a renamed downloads folder).
pub fn download_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = cc_core::home::downloads_dir() {
        dirs.push(d);
    }
    if let Some(h) = cc_core::home::home_dir() {
        let d = h.join("Downloads");
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    }
    dirs
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn home() -> tempfile::TempDir {
        let h = tempfile::tempdir().unwrap();
        std::fs::create_dir(h.path().join("Downloads")).unwrap();
        h
    }

    #[test]
    fn a_named_file_is_kept_only_inside_his_folders() {
        let h = home();
        let iso = h.path().join("Downloads/fedora.iso");
        std::fs::write(&iso, b"x").unwrap();
        let real = iso.canonicalize().unwrap();
        for raw in [
            "~/Downloads/fedora.iso",
            "Downloads/fedora.iso",
            iso.to_str().unwrap(),
        ] {
            assert_eq!(checked_file(raw, h.path()), Some(real.clone()), "{raw}");
        }
        for raw in [
            "/etc/passwd",
            "~/Downloads",
            "~/Downloads/missing.iso",
            "~/../x",
            "https://x.example/a.iso",
            "",
        ] {
            assert_eq!(checked_file(raw, h.path()), None, "{raw}");
        }
        std::fs::write(h.path().join("Downloads/a.iso.part"), b"x").unwrap();
        assert_eq!(checked_file("~/Downloads/a.iso.part", h.path()), None);
    }

    #[test]
    fn the_newest_finished_download_since_the_task_began() {
        let h = home();
        let dir = h.path().join("Downloads");
        std::fs::write(dir.join("old.pdf"), b"x").unwrap();
        let since = SystemTime::now() + Duration::from_millis(5);
        std::thread::sleep(Duration::from_millis(30));
        std::fs::write(dir.join("fedora.iso"), b"x").unwrap();
        std::fs::write(dir.join("next.iso.crdownload"), b"x").unwrap();
        std::fs::write(dir.join(".hidden"), b"x").unwrap();
        let found = newest_since(std::slice::from_ref(&dir), since, h.path());
        assert_eq!(found, Some(dir.join("fedora.iso").canonicalize().unwrap()));
        let later = SystemTime::now() + Duration::from_secs(60);
        assert_eq!(newest_since(&[dir], later, h.path()), None);
    }

    #[test]
    fn downloads_still_being_written() {
        let h = home();
        let dir = h.path().join("Downloads");
        let since = SystemTime::now() - Duration::from_secs(1);
        std::fs::write(dir.join("fedora.iso.crdownload"), b"x").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        let partial = partial_since(std::slice::from_ref(&dir), since);
        assert_eq!(partial, [dir.join("fedora.iso.crdownload")]);
        let later = SystemTime::now() + Duration::from_secs(60);
        assert!(partial_since(&[dir], later).is_empty());
    }

    #[test]
    fn where_a_file_is_in_words() {
        let h = home();
        let home = h.path().canonicalize().unwrap();
        assert_eq!(
            folder_words(&home.join("Downloads/x.iso"), &home),
            "your Downloads folder"
        );
        assert_eq!(folder_words(&home.join("x.iso"), &home), "your home folder");
        assert_eq!(
            folder_words(Path::new("/media/usb/x.iso"), &home),
            "the usb folder"
        );
    }

    /// Downloads moved to another disk (Windows: the folder's Location tab):
    /// what lands there is his as well, and nothing else there is.
    #[test]
    fn a_download_is_found_where_his_downloads_are() {
        let h = home();
        let disk = tempfile::tempdir().unwrap();
        let dir = disk.path().join("Fetched");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("fedora.iso"), b"x").unwrap();
        std::fs::write(disk.path().join("other.iso"), b"x").unwrap();
        let since = SystemTime::now() - Duration::from_secs(5);
        let found = newest_since(std::slice::from_ref(&dir), since, h.path());
        assert_eq!(found, Some(dir.join("fedora.iso").canonicalize().unwrap()));
    }

    /// His folder is his by whatever name the app or the watcher has for it
    /// (Windows' `canonicalize` puts `\\?\` before every path).
    #[test]
    fn a_folder_is_the_same_by_each_of_its_names() {
        let dir = tempfile::tempdir().unwrap();
        let ann = dir.path().join("ann");
        std::fs::create_dir_all(ann.join("Downloads")).unwrap();
        let real = ann.canonicalize().unwrap();
        let told = cc_core::testing::by_another_name(&ann);
        for home in [&told, &real] {
            for file in [&told, &real] {
                let file = file.join("Downloads").join("x.iso");
                let words = folder_words(&file, home);
                assert_eq!(words, "your Downloads folder", "{file:?} {home:?}");
            }
        }
    }
}
