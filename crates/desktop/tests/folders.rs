//! The inotify layer in a temporary folder, with real files.

use cc_core::traits::{FileEvent, FolderWatch, FolderWatcher};
use cc_desktop::folders::Folders;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn folder() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();
    (dir, path)
}

fn watch(dir: &Path) -> FolderWatch {
    Folders.watch(&[dir.to_path_buf()]).unwrap()
}

/// Every event up to the first that `last` accepts.
async fn events(watch: &mut FolderWatch, last: impl Fn(&FileEvent) -> bool) -> Vec<FileEvent> {
    let mut all = Vec::new();
    let wait = async {
        loop {
            let event = watch.events.recv().await.expect("the watch goes on");
            let done = last(&event);
            all.push(event);
            if done {
                break;
            }
        }
    };
    let ended = tokio::time::timeout(Duration::from_secs(5), wait).await;
    assert!(ended.is_ok(), "the last one did not come: {all:?}");
    all
}

#[tokio::test(flavor = "multi_thread")]
async fn a_partial_file_and_its_rename_are_told() {
    let (_dir, at) = folder();
    let (partial, done) = (at.join("x.iso.crdownload"), at.join("x.iso"));
    let mut w = watch(&at);
    assert!(w.there.is_empty());
    std::fs::write(&partial, vec![0; 4096]).unwrap();
    std::fs::rename(&partial, &done).unwrap();
    let all = events(&mut w, |e| matches!(e, FileEvent::Renamed { .. })).await;
    assert!(
        matches!(&all[0], FileEvent::Created { path, .. } if *path == partial),
        "{all:?}"
    );
    assert!(
        all.iter()
            .any(|e| matches!(e, FileEvent::Closed { path, .. } if *path == partial)),
        "{all:?}"
    );
    let renamed = FileEvent::Renamed {
        from: partial,
        to: done,
        size: 4096,
    };
    assert_eq!(all.last(), Some(&renamed));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_grows_is_told_now_and_then_not_at_every_write() {
    let (_dir, at) = folder();
    let path = at.join("film.mkv");
    let mut w = watch(&at);
    let writing = path.clone();
    let writer = tokio::task::spawn_blocking(move || {
        let mut file = std::fs::File::create(writing).unwrap();
        for _ in 0..300 {
            file.write_all(&[0; 1024]).unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    let all = events(&mut w, |e| matches!(e, FileEvent::Closed { .. })).await;
    writer.await.unwrap();
    let size = 300 * 1024;
    assert_eq!(all.last(), Some(&FileEvent::Closed { path, size }));
    let grew = all
        .iter()
        .filter(|e| matches!(e, FileEvent::Grew { .. }))
        .count();
    assert!((1..=5).contains(&grew), "{grew} times in 1.5 s");
}

/// Moved in from another folder it is whole; moved out it is gone.
#[tokio::test(flavor = "multi_thread")]
async fn moving_in_and_out() {
    let (_dir, at) = folder();
    let (_other, elsewhere) = folder();
    std::fs::write(elsewhere.join("a.txt"), b"abc").unwrap();
    let mut w = watch(&at);
    let path = at.join("a.txt");
    std::fs::rename(elsewhere.join("a.txt"), &path).unwrap();
    let all = events(&mut w, |e| matches!(e, FileEvent::Closed { .. })).await;
    assert_eq!(
        all,
        [
            FileEvent::Created {
                path: path.clone(),
                size: 3
            },
            FileEvent::Closed {
                path: path.clone(),
                size: 3
            },
        ]
    );
    std::fs::rename(&path, elsewhere.join("a.txt")).unwrap();
    let all = events(&mut w, |_| true).await;
    assert_eq!(all, [FileEvent::Removed { path: path.clone() }]);
    std::fs::write(&path, b"x").unwrap();
    events(&mut w, |e| matches!(e, FileEvent::Closed { .. })).await;
    std::fs::remove_file(&path).unwrap();
    let all = events(&mut w, |_| true).await;
    assert_eq!(all, [FileEvent::Removed { path }]);
}

/// A copied or unpacked folder: its files count, also those written before
/// the new folder could be watched. The folder itself is no file.
#[tokio::test(flavor = "multi_thread")]
async fn the_files_of_a_new_folder_are_told() {
    let (_dir, at) = folder();
    std::fs::create_dir(at.join("old")).unwrap();
    let mut w = watch(&at);
    std::fs::write(at.join("old/hidden.txt"), b"x").unwrap();
    std::fs::create_dir_all(at.join("Trip/day 1")).unwrap();
    let files: Vec<PathBuf> = (0..20)
        .map(|n| at.join(format!("Trip/day 1/{n}.jpg")))
        .collect();
    for f in &files {
        std::fs::write(f, b"jpg").unwrap();
    }
    let mut left = files.clone();
    let mut all = Vec::new();
    while !left.is_empty() {
        let event = events(&mut w, |_| true).await.remove(0);
        if let FileEvent::Closed { path, size: 3 } = &event {
            left.retain(|f| f != path);
        }
        all.push(event);
    }
    for e in &all {
        let (FileEvent::Created { path, .. }
        | FileEvent::Grew { path, .. }
        | FileEvent::Closed { path, .. }) = e
        else {
            panic!("{e:?}")
        };
        assert!(files.contains(path), "a file of the new folder: {e:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_there_is_listed_and_links_are_not_followed() {
    let (_dir, at) = folder();
    let (_other, elsewhere) = folder();
    std::fs::write(at.join("old.iso.crdownload"), b"half").unwrap();
    std::fs::create_dir(at.join("folder")).unwrap();
    let mut w = watch(&at);
    assert_eq!(w.there.len(), 1, "{:?}", w.there);
    let seen = &w.there[0];
    assert_eq!((&seen.path, seen.size), (&at.join("old.iso.crdownload"), 4));
    assert!(seen.modified.elapsed().unwrap() < Duration::from_secs(60));
    std::os::unix::fs::symlink(&elsewhere, at.join("link")).unwrap();
    std::fs::write(elsewhere.join("his.txt"), b"x").unwrap();
    std::fs::write(at.join("last.txt"), b"x").unwrap();
    let last = at.join("last.txt");
    let all = events(
        &mut w,
        |e| matches!(e, FileEvent::Closed { path, .. } if *path == last),
    )
    .await;
    assert!(!format!("{all:?}").contains("his.txt"), "{all:?}");
}

/// How many inotify instances this process holds.
fn instances() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .flatten()
        .filter_map(|e| std::fs::read_link(e.path()).ok())
        .filter(|l| l.to_string_lossy().contains("inotify"))
        .count()
}

/// Nothing is left behind by a watch that is over. The other tests of this
/// file watch meanwhile, so many are begun and only the growth counts.
#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_watch_is_gone() {
    let (_dir, at) = folder();
    let held: Vec<_> = (0..20).map(|_| watch(&at)).collect();
    assert!(instances() >= 20);
    drop(held);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while instances() >= 20 {
        assert!(tokio::time::Instant::now() < deadline, "still watching");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn a_missing_folder_is_an_error_unless_another_is_there() {
    let (_dir, at) = folder();
    let missing = at.join("none");
    assert!(Folders.watch(std::slice::from_ref(&missing)).is_err());
    assert!(Folders.watch(&[missing, at]).is_ok());
}

#[test]
fn the_room_left_is_known() {
    let (_dir, at) = folder();
    assert!(Folders.free_space(&at).is_some_and(|b| b > 0));
    assert_eq!(Folders.free_space(&at.join("none")), None);
}
