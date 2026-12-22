//! The model can never change the settings: no tool is about them, and no
//! code the model's steps run through (tools, the agent loop, prompts, voice,
//! narration, background tasks, memory, reports) names the settings writer or
//! the config file's save. Only the binary's window, its tray and panel
//! buttons and the `settings` command do (`cc_core::settings::form`).

use cc_core::testing::MockLauncher;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What writes the config: none of it may appear on a model-visible path.
const WRITERS: [&str; 7] = [
    "settings::edit",
    "settings::write",
    "settings::form",
    "settings::Form",
    "settings::Edit",
    "config::save_to",
    "save_to(",
];

fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let path = e.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

/// Code the model's actions and words pass through.
const MODEL_VISIBLE: [&str; 20] = [
    "crates/tools/src",
    "crates/core/src/action",
    "crates/core/src/session",
    "crates/core/src/prompt",
    "crates/core/src/workers",
    "crates/core/src/memory",
    "crates/core/src/schedule",
    "crates/core/src/report",
    "crates/core/src/traits",
    "crates/assistant/src/voice",
    "crates/assistant/src/narrate",
    "crates/assistant/src/approve",
    "crates/assistant/src/background",
    "crates/assistant/src/memory",
    "crates/assistant/src/schedule",
    "crates/assistant/src/report",
    "crates/assistant/src/confirm",
    "crates/assistant/src/overlay",
    "crates/assistant/src/session",
    "crates/assistant/src/wiring.rs",
];

#[test]
fn nothing_the_model_reaches_names_the_settings_writer() {
    let mut files = Vec::new();
    for part in MODEL_VISIBLE {
        let path = workspace().join(part);
        if path.is_file() {
            files.push(path);
        } else {
            rust_files(&path, &mut files);
        }
    }
    assert!(files.len() > 50, "the folders were found: {}", files.len());
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for w in WRITERS {
            assert!(
                !text.contains(w),
                "{} names {w}: the model must never reach the settings",
                file.display()
            );
        }
    }
}

#[test]
fn no_tool_is_about_the_settings() {
    let platform = cc_tools::Platform {
        launcher: Arc::new(MockLauncher::default()),
        index: None,
    };
    for tool in cc_tools::default_tools("/tmp/cc-settings-test", &platform) {
        let name = tool.name().to_lowercase();
        let usage = tool.usage().to_lowercase();
        for word in ["setting", "config", "preference"] {
            assert!(!name.contains(word), "{name}");
            assert!(!usage.contains(word), "{name}: {usage}");
        }
    }
}

#[test]
fn no_action_opens_the_settings() {
    for kind in ["settings", "open_settings", "config", "set_setting"] {
        let text = format!(r#"{{"action":"{kind}"}}"#);
        assert!(
            cc_core::action::parse_action(&text).is_err(),
            "{kind} is not an action"
        );
    }
}
