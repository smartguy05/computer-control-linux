//! The assistant's own pill, cards and panel are his, not the model's (the
//! owner's report, 2026-12-24: it pressed "Stop" on one of its own cards).

use super::SystemPrompt;
use crate::session::live::live_instructions;

/// The line of `text` about the assistant's own controls.
fn line(text: &str) -> String {
    let text = text.to_lowercase();
    text.lines()
        .find(|l| l.contains("your own") && l.contains("pill"))
        .unwrap_or_else(|| panic!("nothing about its own controls: {text}"))
        .to_string()
}

fn prompt(control: bool, by_context: bool) -> String {
    SystemPrompt {
        screen: true,
        control,
        by_context,
        ..SystemPrompt::default()
    }
    .render()
}

#[test]
fn every_assistant_that_acts_on_his_screen_is_told_they_are_not_for_it() {
    for text in [
        prompt(true, false),
        prompt(true, true),
        live_instructions(true, &[], "now", "", false),
    ] {
        let line = line(&text);
        for word in ["cards", "panel", "never", "click", "the user"] {
            assert!(line.contains(word), "no {word:?} in: {line}");
        }
    }
}

/// Without a way to click there is nothing to forbid.
#[test]
fn a_guide_is_not_told() {
    assert!(!prompt(false, false).to_lowercase().contains("pill"));
}

/// The contract is documented with it.
#[test]
fn the_tool_that_stops_a_task_instead_is_documented() {
    let actions = include_str!("../../../../docs/ACTIONS.md");
    assert!(actions.contains("`background_tasks`"));
}
