//! cc-tools is platform-neutral: the platform comes in through cc-core traits
//! (`AppLauncher`, `BackDesk`, `FileIndex`), so the crate builds on Windows.

use std::path::{Path, PathBuf};

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn depends_on_no_desktop_crate() {
    let manifest = std::fs::read_to_string(manifest_dir().join("Cargo.toml")).unwrap();
    for platform in ["cc-desktop", "cc-desktop-win"] {
        assert!(
            !manifest
                .lines()
                .any(|l| l.trim_start().starts_with(platform)),
            "cc-tools must not depend on {platform}"
        );
    }
}

#[test]
fn runs_no_desktop_programs() {
    let mut files = Vec::new();
    sources(&manifest_dir().join("src"), &mut files);
    assert!(!files.is_empty());
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for needle in [
            "cc_desktop",
            "Command::new(\"gio\")",
            "Command::new(\"localsearch\")",
            "Command::new(\"xdg-open\")",
        ] {
            assert!(!text.contains(needle), "{} uses {needle}", file.display());
        }
    }
}
