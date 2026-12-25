//! Which folders are on a drive of his (a stick, a second disk), so that a copy
//! to one may be followed.

use std::path::Path;

/// Where his drives are, each in a folder of its own.
#[cfg(not(windows))]
const DRIVES: &[&str] = &["/media", "/run/media", "/mnt"];

/// Whether `real` (canonical) is a drive of his or on one. Never the disk the
/// system or his `home` is on: there only his own folders are his.
#[cfg(not(windows))]
pub(super) fn is_on_one(real: &Path, _home: &Path) -> bool {
    let on = |d: &&str| real.starts_with(d) && real != Path::new(d);
    DRIVES.iter().any(on)
}

/// Whether `real` is on another letter than the system and his `home`. A path
/// to another computer has none, also behind a letter he gave it: its real
/// name begins with `\\?\UNC`. It is not followed.
#[cfg(windows)]
pub(super) fn is_on_one(real: &Path, home: &Path) -> bool {
    use cc_core::home::drive;
    let system = std::env::var_os("SystemDrive")
        .and_then(|d| drive(Path::new(&d)))
        .unwrap_or('C');
    let homes = [drive(home), drive(&cc_core::home::real(home))];
    drive(real).is_some_and(|d| d != system && !homes.contains(&Some(d)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn drives_are_folders_of_their_own() {
        let home = Path::new("/home/ann");
        for (path, want) in [
            ("/media/ann/STICK", true),
            ("/run/media/ann/STICK/films", true),
            ("/mnt/a", true),
            ("/media", false),
            ("/mnt", false),
            ("/mntx/a", false),
            ("/srv/a", false),
            ("/", false),
        ] {
            assert_eq!(is_on_one(Path::new(path), home), want, "{path}");
        }
    }

    /// The system's own disk is `C:` in all of these.
    #[cfg(windows)]
    #[test]
    fn drives_are_the_other_letters() {
        for (path, home, want) in [
            (r"\\?\E:\", r"C:\Users\ann", true),
            (r"\\?\E:\Backup", r"C:\Users\ann", true),
            (r"E:\Backup", r"\\?\C:\Users\ann", true),
            (r"\\?\C:\Backup", r"C:\Users\ann", false),
            (r"\\?\c:\Backup", r"C:\Users\ann", false),
            // His profile is on another disk: neither that one nor Windows' is
            // a stick.
            (r"\\?\D:\Backup", r"D:\Users\ann", false),
            (r"\\?\C:\Windows", r"D:\Users\ann", false),
            (r"\\?\E:\Backup", r"D:\Users\ann", true),
            // Another computer, a letter of his for it or not.
            (r"\\?\UNC\nas\films", r"C:\Users\ann", false),
            (r"\\nas\films", r"C:\Users\ann", false),
        ] {
            let got = is_on_one(Path::new(path), Path::new(home));
            assert_eq!(got, want, "{path} for {home}");
        }
    }
}
