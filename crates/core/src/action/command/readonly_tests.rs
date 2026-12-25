//! Which typed lines only look ([`super::readonly::is_read_only`]): a short
//! table that does, and an adversarial one that must never be let through.

use super::danger_of;
use super::readonly::{Disk, Entry, Local, MAX_CHARS, RealDisk, is_read_only};
use super::readonly_tables::{LOOKS, STILL_ASKS};
use std::path::Path;

/// Ann's computer.
pub(in crate::action) struct AnnsDisk;

impl Disk for AnnsDisk {
    fn entry(&self, path: &Path) -> Entry {
        match path.to_string_lossy().trim_end_matches('/') {
            "/home/ann"
            | "/home/ann/Downloads"
            | "/home/ann/Downloads/My Files"
            | "/home/ann/.ssh"
            | "/home/ann/.config/autostart"
            | "/home/ann/bin"
            | "/tmp" => Entry::Folder,
            "/home/ann/Downloads/FreeBSD.iso"
            | "/home/ann/Downloads/setup.exe"
            | "/home/ann/Downloads/install.sh"
            | "/home/ann/Downloads/Tool.AppImage"
            | "/home/ann/Downloads/tool.desktop"
            | "/home/ann/Downloads/runme"
            | "/home/ann/Downloads/letter.pdf" => Entry::File,
            "/root" => Entry::Unknown,
            _ => Entry::Missing,
        }
    }
}

pub(in crate::action) fn ann() -> Local<'static> {
    Local {
        home: Some(Path::new("/home/ann")),
        disk: &AnnsDisk,
    }
}

#[cfg(not(windows))]
#[test]
fn commands_that_only_look_are_read_only() {
    let asked: Vec<_> = LOOKS.iter().filter(|l| !is_read_only(l, ann())).collect();
    assert!(asked.is_empty(), "these only look: {asked:#?}");
}

#[test]
fn anything_else_is_not() {
    for (trick, lines) in STILL_ASKS {
        for l in *lines {
            assert!(!is_read_only(l, ann()), "{trick}: {l:?}");
        }
    }
}

#[test]
fn a_very_long_line_is_never_read_only() {
    let fits = format!("ls {}", "a".repeat(MAX_CHARS - 3));
    assert!(is_read_only(&fits, ann()), "at the limit");
    let long = format!("ls {}", "a".repeat(MAX_CHARS - 2));
    assert!(!is_read_only(&long, ann()));
    let many = format!("ls{}", " && ls".repeat(MAX_CHARS));
    assert!(!is_read_only(&many, ann()));
    // Deep nesting neither passes nor overflows the stack.
    let deep = format!("{}ls{}", "(".repeat(500), ")".repeat(500));
    assert!(!is_read_only(&deep, ann()));
}

#[test]
fn without_a_home_folder_a_tilde_path_is_not_opened() {
    let nowhere = Local {
        home: None,
        disk: &AnnsDisk,
    };
    assert!(!is_read_only("xdg-open ~/Downloads", nowhere));
}

/// The two tables never disagree: what only looks has no danger of its own.
#[test]
fn a_command_that_only_looks_has_no_danger() {
    for l in LOOKS {
        assert_eq!(danger_of(l), None, "{l}");
    }
}

#[test]
fn the_real_disk_tells_folders_from_files() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("x");
    std::fs::write(&file, "x").unwrap();
    assert_eq!(RealDisk.entry(dir.path()), Entry::Folder);
    assert_eq!(RealDisk.entry(&file), Entry::File);
    assert_eq!(RealDisk.entry(&dir.path().join("y")), Entry::Missing);
}

/// Saving "to" a link that points nowhere would make a file somewhere else.
#[cfg(unix)]
#[test]
fn a_link_to_nothing_is_not_a_free_name() {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("new.txt");
    std::os::unix::fs::symlink(dir.path().join("elsewhere"), &link).unwrap();
    assert_eq!(RealDisk.entry(&link), Entry::Unknown);
}
