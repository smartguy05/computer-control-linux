//! Which Enter after typing runs without a review
//! ([`super::risky_review_after`]), and which still asks.

use super::{Step, risky_review_in};
use crate::action::command::readonly_tests::ann;
use crate::action::{Action, ActionKind};

mod asks;
mod doubt;
mod runs;
mod wording;

type Taken = (Action, &'static str);

fn a(json: &str) -> Action {
    serde_json::from_str(json).unwrap()
}

fn key(chord: &str) -> Action {
    Action {
        action: ActionKind::Key,
        text: Some(chord.into()),
        ..Action::default()
    }
}

fn typed(text: &str) -> Action {
    Action {
        action: ActionKind::Type,
        text: Some(text.into()),
        ..Action::default()
    }
}

fn open_app(name: &str) -> Action {
    a(&format!(
        r#"{{"action":"tool","name":"open_app","args":{{"name":"{name}"}}}}"#
    ))
}

fn open(target: &str) -> Action {
    a(&format!(
        r#"{{"action":"tool","name":"open","args":{{"target":"{target}"}}}}"#
    ))
}

fn click() -> Action {
    a(r#"{"action":"click","x":0.5,"y":0.5}"#)
}

/// A terminal just opened: its line is empty.
fn terminal() -> Vec<Taken> {
    vec![(open_app("Terminal"), "ok: Launched Terminal")]
}

fn files_location() -> Vec<Taken> {
    vec![
        (open_app("Files"), "ok: Launched Files"),
        (key("ctrl+l"), "ok"),
    ]
}

fn address_bar() -> Vec<Taken> {
    vec![
        (
            open("https://www.freebsd.org"),
            "ok: Opened https://www.freebsd.org",
        ),
        (key("ctrl+l"), "ok"),
    ]
}

fn review(action: &Action, steps: &[Taken]) -> Option<String> {
    let steps: Vec<Step> = steps
        .iter()
        .map(|(action, outcome)| Step { action, outcome })
        .collect();
    risky_review_in(action, &steps, ann())
}

/// The review of Enter after `text` was typed after `before`.
fn enter_after(before: &[Taken], text: &str) -> Option<String> {
    let mut steps = before.to_vec();
    steps.push((typed(text), "ok"));
    review(&key("return"), &steps)
}
