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

/// Moved in from another folder it is whole; moved out it is somewhere else,
/// which is told from a removal.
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
    assert_eq!(all, [FileEvent::Left { path: path.clone() }]);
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
    assert!(seen.made.elapsed().unwrap() < Duration::from_secs(60));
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

/// A folder that is unpacked under a working name and then given its own: its
/// files go along, and later ones are heard of there.
#[tokio::test(flavor = "multi_thread")]
async fn a_renamed_folder_takes_its_files_along() {
    let (_dir, at) = folder();
    let mut w = watch(&at);
    std::fs::create_dir(at.join(".work")).unwrap();
    std::fs::write(at.join(".work/a.txt"), b"abc").unwrap();
    let whole = |e: &FileEvent| matches!(e, FileEvent::Closed { size: 3, .. });
    events(&mut w, whole).await;
    std::fs::rename(at.join(".work"), at.join("Trip")).unwrap();
    let all = events(&mut w, |e| matches!(e, FileEvent::Renamed { .. })).await;
    let renamed = FileEvent::Renamed {
        from: at.join(".work/a.txt"),
        to: at.join("Trip/a.txt"),
        size: 3,
    };
    assert_eq!(all.last(), Some(&renamed));
    std::fs::write(at.join("Trip/b.txt"), b"abc").unwrap();
    let all = events(&mut w, whole).await;
    let path = at.join("Trip/b.txt");
    assert_eq!(all.last(), Some(&FileEvent::Closed { path, size: 3 }));
    // Taken away, all of it is gone.
    let (_other, elsewhere) = folder();
    std::fs::rename(at.join("Trip"), elsewhere.join("Trip")).unwrap();
    let gone = |e: &FileEvent| matches!(e, FileEvent::Left { .. });
    events(&mut w, gone).await;
    events(&mut w, gone).await;
}

/// `cp` over a file that was there: no new name, but it is written and closed.
#[tokio::test(flavor = "multi_thread")]
async fn writing_over_a_file_is_told() {
    let (_dir, at) = folder();
    let path = at.join("film.mkv");
    std::fs::write(&path, b"old").unwrap();
    let mut w = watch(&at);
    assert!(w.there[0].changed.elapsed().unwrap() < Duration::from_secs(60));
    std::fs::write(&path, b"new").unwrap();
    let all = events(&mut w, |e| matches!(e, FileEvent::Closed { .. })).await;
    assert_eq!(all.last(), Some(&FileEvent::Closed { path, size: 3 }));
}

/// The kernel's events and the rules together, as a browser and `cp` do it.
#[tokio::test(flavor = "multi_thread")]
async fn real_files_come_to_one_end() {
    use cc_core::transfer::{How, Kind, Rules, State, Tracker};
    use std::time::{Instant, SystemTime};
    for kind in [Kind::Download, Kind::Copy] {
        let (_dir, at) = folder();
        std::fs::write(at.join("old.iso.crdownload"), b"half").unwrap();
        tokio::time::sleep(Duration::from_millis(60)).await;
        let step = SystemTime::now();
        let writing = at.clone();
        // It begins before the watch does.
        let mut part = std::fs::File::create(writing.join("x.iso.crdownload")).unwrap();
        let mut w = watch(&at);
        let rules = Rules {
            settle: Duration::from_millis(400),
            ..Rules::default()
        };
        let mut tracker = Tracker::new(kind, rules, &w.there, step, Instant::now());
        let writer = tokio::task::spawn_blocking(move || {
            for _ in 0..8 {
                part.write_all(&[0; 4096]).unwrap();
                std::thread::sleep(Duration::from_millis(50));
            }
            drop(part);
            std::fs::rename(writing.join("x.iso.crdownload"), writing.join("x.iso")).unwrap();
        });
        let ended = loop {
            if let State::Over(ended) = tracker.check(Instant::now(), Folders.free_space(&at)) {
                break ended;
            }
            let next = tokio::time::Instant::from_std(tracker.next_check().unwrap());
            tokio::select! {
                Some(e) = w.events.recv() => tracker.on(&e, Instant::now()),
                () = tokio::time::sleep_until(next) => {}
            }
        };
        writer.await.unwrap();
        assert_eq!((ended.how, ended.lost), (How::Finished, 0), "{kind:?}");
        assert_eq!(ended.files, [at.join("x.iso")]);
    }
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
