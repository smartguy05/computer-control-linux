//! cc-assistant is platform-neutral: the platform comes in from the binary
//! (`Host`, `Secrets`, `OverlaySink`, `PeekSource`, …), so the crate builds on
//! Windows and a Windows binary can reuse it.

use std::path::{Path, PathBuf};

/// Crates the assistant must never depend on, directly or through another
/// workspace crate: desktop and UI toolkits, D-Bus, PipeWire and the keyring.
const FORBIDDEN_CRATES: [&str; 10] = [
    "cc-desktop",
    "cc-desktop-win",
    "cc-ui",
    "gtk4",
    "ksni",
    "zbus",
    "ashpd",
    "pipewire",
    "keyring",
    "cclinux",
];

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workspace_dir() -> PathBuf {
    manifest_dir().join("../..")
}

/// The dependency names a manifest lists (any section), e.g. `cc-core`.
fn dependencies(manifest: &str) -> Vec<String> {
    let mut deps = Vec::new();
    let mut in_deps = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_deps = line.contains("dependencies");
            continue;
        }
        if !in_deps || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let name = line
            .split(['=', '.', ' '])
            .next()
            .unwrap_or_default()
            .trim_matches('"');
        if !name.is_empty() {
            deps.push(name.to_string());
        }
    }
    deps
}

/// The folder of a workspace crate, from the root manifest's
/// `[workspace.dependencies]` (`cc-core = { path = "crates/core" }`).
fn workspace_crate(name: &str) -> Option<PathBuf> {
    let root = std::fs::read_to_string(workspace_dir().join("Cargo.toml")).unwrap();
    root.lines().find_map(|l| {
        let (key, value) = l.split_once('=')?;
        (key.trim() == name).then_some(())?;
        let path = value.split('"').nth(1)?;
        value.contains("path").then(|| workspace_dir().join(path))
    })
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

/// A source file without its comment lines (docs may name the platform).
fn code_lines(file: &Path) -> String {
    std::fs::read_to_string(file)
        .unwrap()
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn depends_on_no_platform_crate() {
    let manifest = std::fs::read_to_string(manifest_dir().join("Cargo.toml")).unwrap();
    for dep in dependencies(&manifest) {
        assert!(
            !FORBIDDEN_CRATES.contains(&dep.as_str()),
            "cc-assistant must not depend on {dep}"
        );
    }
}

#[test]
fn workspace_crates_it_uses_bring_no_platform_crate_either() {
    let manifest = std::fs::read_to_string(manifest_dir().join("Cargo.toml")).unwrap();
    let mut todo: Vec<String> = dependencies(&manifest);
    let mut seen = Vec::new();
    while let Some(dep) = todo.pop() {
        if seen.contains(&dep) {
            continue;
        }
        seen.push(dep.clone());
        let Some(dir) = workspace_crate(&dep) else {
            continue;
        };
        let text = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        for inner in dependencies(&text) {
            assert!(
                !FORBIDDEN_CRATES.contains(&inner.as_str()),
                "cc-assistant reaches {inner} through {dep}"
            );
            todo.push(inner);
        }
    }
    assert!(
        seen.iter().any(|d| d == "cc-core"),
        "the walk found cc-core"
    );
}

#[test]
fn source_has_no_platform_code() {
    let mut files = Vec::new();
    sources(&manifest_dir().join("src"), &mut files);
    assert!(!files.is_empty());
    for file in files {
        let text = code_lines(&file);
        for needle in [
            "cc_desktop",
            "cc_ui",
            "std::os::unix",
            "zbus",
            "keyring",
            "gtk",
            "WAYLAND_DISPLAY",
            "XDG_SESSION_TYPE",
            "Command::new(\"gio\")",
            "Command::new(\"notify-send\")",
            "Command::new(\"xdg-open\")",
            "Command::new(\"date\")",
        ] {
            assert!(!text.contains(needle), "{} uses {needle}", file.display());
        }
    }
}

#[test]
fn source_names_the_running_app_not_cclinux() {
    // Hints like "run `cclinux key set openai`" come from cc_core::app::current().
    let mut files = Vec::new();
    sources(&manifest_dir().join("src"), &mut files);
    for file in files {
        let code = code_lines(&file);
        assert!(
            !code.contains("cclinux"),
            "{} hard-codes cclinux (use cc_core::app::current())",
            file.display()
        );
    }
}
