//! The shared crates start programs in exactly one place, `cc_audio::exe::command`,
//! which keeps Windows from opening a console window for each run. A spawn anywhere
//! else would bring the flashing terminal back, so it fails here.

use std::path::{Path, PathBuf};

/// The one place, relative to `crates/`.
const ALLOWED: &str = "audio/src/exe.rs";

/// Crates only the Linux app builds. Every other crate also builds on Windows, a
/// new one included, and is held to the rule.
const LINUX_ONLY: [&str; 3] = ["app", "desktop", "ui"];

/// Ways to start a program, or to import the type under a name this test would miss.
/// Naming the type (`&mut tokio::process::Command`) is fine: it was made by the helper.
const SPAWNS: [&str; 6] = [
    "Command::new",
    "use std::process",
    "use tokio::process",
    "process::Command as",
    "CreateProcess",
    "ShellExecute",
];

/// Setting the creation flags again replaces the helper's (std and tokio do not add
/// them up), so it is the helper's alone too.
const FLAGS: &str = "creation_flags";

fn crates() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Whether a line of code, its comment left out, starts a program.
fn spawns(code: &str) -> bool {
    SPAWNS.iter().any(|s| code.contains(s))
}

/// Whether a line of code may stand only in the helper.
fn only_in_the_helper(code: &str) -> bool {
    spawns(code) || code.contains(FLAGS)
}

/// `file:line: code` of every line `wanted` picks in the crates Windows builds,
/// comments left out.
fn lines(wanted: fn(&str) -> bool) -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(crates()).unwrap() {
        let dir = entry.unwrap().path();
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        if LINUX_ONLY.contains(&name.as_str()) || !dir.join("src").is_dir() {
            continue;
        }
        let mut files = Vec::new();
        sources(&dir.join("src"), &mut files);
        for file in files {
            let rel = file.strip_prefix(crates()).unwrap().to_string_lossy();
            let rel = rel.replace('\\', "/");
            let text = std::fs::read_to_string(&file).unwrap();
            for (n, line) in text.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                if wanted(code) {
                    found.push(format!("{rel}:{}: {}", n + 1, code.trim()));
                }
            }
        }
    }
    found.sort();
    found
}

#[test]
fn programs_are_started_only_through_the_helper() {
    let outside: Vec<String> = lines(only_in_the_helper)
        .into_iter()
        .filter(|s| !s.starts_with(&format!("{ALLOWED}:")))
        .collect();
    assert!(
        outside.is_empty(),
        "use cc_audio::exe::command and leave its creation flags alone, or Windows opens a console window:\n{}",
        outside.join("\n")
    );
}

#[test]
fn the_helper_s_flags_are_not_set_again() {
    for code in [
        "cmd.creation_flags(0x0000_0200);",
        "    .creation_flags(BELOW_NORMAL)",
        "CommandExt::creation_flags(&mut cmd, 0);",
    ] {
        assert!(only_in_the_helper(code), "{code}");
    }
    assert!(!only_in_the_helper("cmd.kill_on_drop(true);"));
}

#[test]
fn the_helper_makes_the_command_in_one_line() {
    let inside: Vec<String> = lines(spawns)
        .into_iter()
        .filter(|s| s.starts_with(&format!("{ALLOWED}:")))
        .collect();
    assert_eq!(inside.len(), 1, "{inside:?}");
}

/// The Windows half cannot run on Linux, so its line is held here: without it the
/// pure tests of `creation_flags_for` would still pass and the terminal be back.
#[test]
fn the_helper_sets_the_flag_on_windows() {
    let text = std::fs::read_to_string(crates().join(ALLOWED)).unwrap();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    assert!(
        lines.windows(2).any(|w| w
            == [
                "#[cfg(windows)]",
                "cmd.creation_flags(creation_flags_for(true));"
            ]),
        "{ALLOWED} must set the creation flags under cfg(windows)"
    );
}
