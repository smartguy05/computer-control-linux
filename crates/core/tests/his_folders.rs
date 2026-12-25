//! Which folders are his and how they are called, however they are spelled and
//! wherever the system keeps them.

use cc_core::home::{HisFolders, is_local, is_within};
use std::path::{Path, PathBuf};

/// A home folder with Downloads and Documents, and a second disk.
struct Pc {
    _dir: tempfile::TempDir,
    home: PathBuf,
    disk: PathBuf,
}

fn pc() -> Pc {
    let dir = tempfile::tempdir().unwrap();
    let (home, disk) = (dir.path().join("ann"), dir.path().join("disk"));
    for folder in ["Downloads", "Documents", "Trip", "OneDrive/Documents"] {
        std::fs::create_dir_all(home.join(folder)).unwrap();
    }
    for folder in ["Fetched/Trip", "Downloads"] {
        std::fs::create_dir_all(disk.join(folder)).unwrap();
    }
    std::fs::create_dir_all(dir.path().join("anna")).unwrap();
    Pc {
        _dir: dir,
        home,
        disk,
    }
}

/// `path` as `Path::canonicalize` spells it, whose last part may not be there.
fn real(path: &Path) -> PathBuf {
    let folder = path.parent().unwrap().canonicalize().unwrap();
    folder.join(path.file_name().unwrap())
}

/// Other spellings of `path`, for this system.
fn spellings(path: &Path) -> Vec<PathBuf> {
    let mut all = vec![path.to_path_buf(), real(path)];
    if cfg!(windows) {
        let text = path.to_str().unwrap();
        all.push(text.to_lowercase().into());
        all.push(text.to_uppercase().into());
        all.push(text.replace('\\', "/").into());
        all.push(format!("{text}\\").into());
        all.push(real(path).to_str().unwrap().to_uppercase().into());
    }
    all
}

#[test]
fn a_place_is_the_same_however_it_is_spelled() {
    let pc = pc();
    let file = pc.home.join("Downloads").join("x.iso");
    for folder in spellings(&pc.home) {
        // It need not be there.
        for file in spellings(&file) {
            assert!(is_within(&file, &folder), "{file:?} in {folder:?}");
        }
        assert!(is_within(&folder, &pc.home), "{folder:?}");
        assert!(!is_within(&folder, &pc.home.join("Downloads")));
        // `ann` is not `anna`.
        let other = pc.home.with_file_name("anna");
        assert!(!is_within(&other, &folder), "{other:?} in {folder:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_place_is_the_same_through_a_link_but_not_in_other_letters() {
    let pc = pc();
    let link = cc_core::testing::by_another_name(&pc.home);
    assert!(is_within(&link.join("Downloads/x.iso"), &pc.home));
    assert!(is_within(&pc.home.join("Downloads/x.iso"), &link));
    assert!(!is_within(
        &pc.home.join("DOWNLOADS"),
        &pc.home.join("Downloads")
    ));
}

#[test]
fn a_folder_is_called_by_what_it_is_to_him() {
    let pc = pc();
    let fetched = pc.disk.join("Fetched");
    let downloads = [fetched.clone(), pc.home.join("Downloads")];
    let his = HisFolders::new(Some(&pc.home), &downloads)
        .with("Documents", pc.home.join("OneDrive").join("Documents"));
    for (folder, want, own) in [
        (pc.home.clone(), "your home folder", true),
        (pc.home.join("Downloads"), "your Downloads folder", true),
        // Moved to another disk, under another name.
        (fetched.clone(), "your Downloads folder", true),
        (pc.home.join("Documents"), "your Documents folder", true),
        (
            pc.home.join("OneDrive").join("Documents"),
            "your Documents folder",
            true,
        ),
        // His, but its name can be an archive's.
        (pc.home.join("Trip"), "your Trip folder", false),
        (fetched.join("Trip"), "your Trip folder", false),
        // Named like one of his, and not his.
        (pc.disk.join("Downloads"), "the Downloads folder", false),
    ] {
        for folder in spellings(&folder) {
            // One known only by its name is said as it is spelled.
            if own || folder.file_name().unwrap() == folder_name(want) {
                assert_eq!(his.words(&folder), want, "{folder:?}");
            }
            assert_eq!(his.is_one(&folder), own, "{folder:?}");
            let his_own = want.starts_with("your");
            assert_eq!(his.hold(&folder.join("x.iso")), his_own, "{folder:?}");
        }
    }
}

/// `Trip` of "your Trip folder".
fn folder_name(words: &str) -> &str {
    words.split(' ').nth(1).unwrap_or_default()
}

/// No home folder: nothing is his, and nothing goes wrong.
#[test]
fn without_a_home_folder_only_the_downloads_are_his() {
    let pc = pc();
    let his = HisFolders::new(None, &[pc.disk.join("Fetched")]);
    assert_eq!(his.words(&pc.disk.join("Fetched")), "your Downloads folder");
    assert_eq!(his.words(&pc.home.join("Trip")), "the Trip folder");
    assert!(!his.hold(&pc.home.join("Trip")));
}

/// A model writes `~/Downloads/x.iso` wherever his Downloads are.
#[test]
fn a_moved_folder_is_found_by_its_usual_name() {
    let pc = pc();
    let fetched = pc.disk.join("Fetched");
    let his = HisFolders::new(Some(&pc.home), std::slice::from_ref(&fetched));
    let in_home = pc.home.join("Downloads").join("x.iso");
    // The one in his home folder is there too.
    assert_eq!(his.at("~/Downloads/x.iso"), in_home);
    std::fs::remove_dir(pc.home.join("Downloads")).unwrap();
    for raw in ["~/Downloads/x.iso", in_home.to_str().unwrap()] {
        assert_eq!(his.at(raw), fetched.join("x.iso"), "{raw}");
    }
    assert_eq!(his.at("~/Downloads"), fetched);
    assert_eq!(his.at(" ~ "), pc.home);
    assert_eq!(his.at("~/Trip/a"), pc.home.join("Trip").join("a"));
    // Nowhere else: as it was written.
    assert_eq!(
        his.at("~/Downloads2/a"),
        pc.home.join("Downloads2").join("a")
    );
}

/// The root of a drive has no name.
#[cfg(windows)]
#[test]
fn a_drive_is_called_by_its_letter() {
    let his = HisFolders::new(None, &[]);
    for root in [r"E:\", r"\\?\e:\"] {
        assert_eq!(his.words(Path::new(root)), "the E drive");
    }
    let his = HisFolders::new(None, &[r"E:\".into()]);
    assert_eq!(his.words(Path::new(r"\\?\E:\")), "your Downloads folder");
}

/// Wherever this computer's user has them (on Windows: the known folders).
#[test]
fn this_computers_folders_are_his() {
    let his = HisFolders::on_this_computer();
    let home = cc_core::home::home_dir().unwrap();
    assert_eq!(his.words(&home), "your home folder");
    if let Some(downloads) = cc_core::home::downloads_dir() {
        assert_eq!(his.words(&downloads), "your Downloads folder");
        assert!(his.is_one(&downloads));
    }
}

#[cfg(windows)]
#[test]
fn another_computers_path_is_known_by_its_name_alone() {
    for (path, want) in [
        (r"C:\Users\ann\Downloads", true),
        ("c:/Users/ann", true),
        (r"\\?\D:\iso", true),
        (r"\\nas\films\x.iso", false),
        ("//nas/films/x.iso", false),
        (r"\\?\UNC\nas\films", false),
        (r"\\.\PhysicalDrive0", false),
        (r"\\.\pipe\x", false),
    ] {
        assert_eq!(is_local(Path::new(path)), want, "{path}");
    }
}

#[cfg(not(windows))]
#[test]
fn every_path_is_on_this_computer() {
    for path in ["/home/ann", "//nas/films", r"\\nas\films"] {
        assert!(is_local(Path::new(path)), "{path}");
    }
}
