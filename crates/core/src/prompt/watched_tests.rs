//! Where the app itself hears when a download or copy is done, the prompt
//! neither makes the model wait for one nor look at its progress (the owner's
//! run of 2026-12-24: Ctrl+J, another screenshot, and "is downloading").

use super::SystemPrompt;

const OLD: &str = "Wait until the download has finished before you hand off.";

fn prompt(background: bool, watched: bool) -> String {
    SystemPrompt {
        screen: true,
        control: true,
        background,
        watched,
        ..SystemPrompt::default()
    }
    .render()
}

#[test]
fn the_model_leaves_the_waiting_to_the_app() {
    for background in [false, true] {
        let text = prompt(background, true);
        assert!(!text.contains(OLD), "background {background}");
        let line = text
            .lines()
            .find(|l| l.contains("wait_for"))
            .unwrap_or_else(|| panic!("background {background}: nothing about it: {text}"));
        for part in [
            // How to say that a step starts one the app cannot tell by itself.
            "\"saves_to\"",
            "download",
            "copy",
            // Who tells him, and what not to do meanwhile.
            "the app tells the user",
            "progress",
            "never",
        ] {
            assert!(
                line.contains(part),
                "background {background}: no {part:?} in: {line}"
            );
        }
        assert!(!text.to_lowercase().contains("ctrl+j"));
    }
}

/// Without a watcher (a platform that has none, or the setting off) the model
/// is told what it was told before.
#[test]
fn without_a_watcher_nothing_is_promised() {
    let task = prompt(true, false);
    assert!(task.contains(OLD));
    for text in [task, prompt(false, false)] {
        assert!(!text.contains("wait_for") && !text.contains("saves_to"));
    }
}

#[test]
fn a_guide_without_input_is_not_told() {
    let text = SystemPrompt {
        screen: true,
        control: false,
        watched: true,
        ..SystemPrompt::default()
    }
    .render();
    assert!(!text.contains("saves_to"));
}
