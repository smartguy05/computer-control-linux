//! Replacing the config file: checked before it replaces anything, a backup of
//! the old file kept, one atomic step, and nothing written over someone
//! else's change.

use cc_core::settings::Written;
use cc_core::settings::write::{BACKUPS_KEPT, backup_path, save};
use jiff::Timestamp;
use std::path::Path;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn names(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

#[test]
fn backups_are_named_as_ccwin_setup_names_them() {
    let p = backup_path(Path::new("/x/config.toml"), at("2026-12-21T10:15:00Z"));
    assert_eq!(p, Path::new("/x/config.toml.20261221-101500.bak"));
}

#[test]
fn a_new_file_is_written_without_a_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cclinux").join("config.toml");
    let w = save(
        &path,
        None,
        "[voice]\nwake = true\n",
        at("2026-12-21T10:15:00Z"),
    )
    .unwrap();
    assert_eq!(w, Written::Saved { backup: None });
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "[voice]\nwake = true\n"
    );
}

#[test]
fn the_old_file_is_kept_beside_the_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "[voice]\nwake = false\n").unwrap();
    let now = at("2026-12-21T10:15:00Z");
    let w = save(
        &path,
        Some("[voice]\nwake = false\n"),
        "[voice]\nwake = true\n",
        now,
    )
    .unwrap();
    let backup = backup_path(&path, now);
    assert_eq!(
        w,
        Written::Saved {
            backup: Some(backup.clone())
        }
    );
    assert_eq!(
        std::fs::read_to_string(&backup).unwrap(),
        "[voice]\nwake = false\n"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "[voice]\nwake = true\n"
    );
    assert_eq!(
        names(dir.path()),
        ["config.toml", "config.toml.20261221-101500.bak"],
        "no temporary file is left behind"
    );
}

#[test]
fn the_same_text_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "[voice]\nwake = true\n").unwrap();
    let text = "[voice]\nwake = true\n";
    let w = save(&path, Some(text), text, at("2026-12-21T10:15:00Z")).unwrap();
    assert_eq!(w, Written::Unchanged);
    assert_eq!(names(dir.path()), ["config.toml"]);
}

#[test]
fn text_that_is_not_a_valid_config_never_replaces_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let old = "[voice]\nwake = true\n";
    std::fs::write(&path, old).unwrap();
    for bad in [
        "[voice\nwake = true\n",
        "[voice]\nsilence_ms = \"slow\"\n",
        "profile = \"x\"\n",
    ] {
        assert!(
            save(&path, Some(old), bad, at("2026-12-21T10:15:00Z")).is_err(),
            "{bad}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), old);
    }
    assert_eq!(names(dir.path()), ["config.toml"]);
}

#[test]
fn a_file_changed_since_it_was_read_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "[voice]\nwake = true\n# edited by hand meanwhile\n").unwrap();
    let err = save(
        &path,
        Some("[voice]\nwake = true\n"),
        "[voice]\nwake = false\n",
        at("2026-12-21T10:15:00Z"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("changed"), "{err}");
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("edited by hand")
    );
    // A file that appeared since the window found none counts as a change too.
    let fresh = dir.path().join("new.toml");
    std::fs::write(&fresh, "[voice]\n").unwrap();
    assert!(
        save(
            &fresh,
            None,
            "[voice]\nwake = true\n",
            at("2026-12-21T10:15:00Z")
        )
        .is_err()
    );
}

#[test]
fn only_the_newest_backups_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let mut text = String::from("[voice]\nsilence_ms = 1000\n");
    std::fs::write(&path, &text).unwrap();
    for i in 1..=BACKUPS_KEPT + 3 {
        let next = format!("[voice]\nsilence_ms = {}\n", 1000 + i);
        let now = at(&format!("2026-12-21T10:{:02}:00Z", i));
        save(&path, Some(&text), &next, now).unwrap();
        text = next;
    }
    let backups: Vec<String> = names(dir.path())
        .into_iter()
        .filter(|n| n.ends_with(".bak"))
        .collect();
    assert_eq!(backups.len(), BACKUPS_KEPT, "{backups:?}");
    assert!(
        backups
            .last()
            .unwrap()
            .contains(&format!("-10{:02}00.bak", BACKUPS_KEPT + 3)),
        "the newest stays: {backups:?}"
    );
}
