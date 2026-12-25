//! Enter right after typing, when the text can only look: a read-only command
//! line in a terminal ([`is_read_only`]), a folder's path in the file manager,
//! or a web address in the browser's address bar. Such an Enter is not held for [`super::SUBMIT_REASON`]; every other reason
//! ([`super::risky_review`]: the model's flag, the wording, the danger of what
//! was typed) still holds it.
//!
//! Decided from the typed text and the turn's own steps only, never from
//! anyone's wording, and closed when in doubt: the text typed last must be all
//! that Enter submits, so the steps before it must show that the line was
//! empty. The rules are fixed by `harmless_tests/`.

mod line;

use super::level;
use crate::action::Action;
use crate::action::command::readonly::{
    Local, RealDisk, is_folder_path, is_read_only, is_web_page,
};
use line::Place;

/// A step already taken in this turn and the outcome recorded for it ("ok",
/// "ok: Launched Terminal", "skipped by the user; …", "failed: …").
#[derive(Debug, Clone, Copy)]
pub struct Step<'a> {
    pub action: &'a Action,
    pub outcome: &'a str,
}

/// [`super::risky_review`] for a step after all of `steps` (oldest first):
/// what the agent loop asks under `confirm = "risky"`, in the foreground and
/// for a background task alike.
pub fn risky_review_after(action: &Action, steps: &[Step<'_>]) -> Option<String> {
    let home = crate::home::home_dir();
    risky_review_in(
        action,
        steps,
        Local {
            home: home.as_deref(),
            disk: &RealDisk,
        },
    )
}

/// [`risky_review_after`] with the home folder and disk given.
pub fn risky_review_in(action: &Action, steps: &[Step<'_>], local: Local<'_>) -> Option<String> {
    let previous = steps.last().map(|s| s.action);
    let reason = super::risky_review(action, previous)?;
    if reason != super::SUBMIT_REASON || !line::is_enter(action) {
        return Some(reason);
    }
    let Some(place) = only_looks(steps, local) else {
        return Some(reason);
    };
    // Everything but the typing still counts: the flag, the wording (not the
    // name of the file looked at), the danger of what was typed.
    super::review_reason(action, None).or_else(|| {
        let danger = match place {
            Place::Terminal => level::danger_of_a_look(action, previous),
            _ => level::danger_in_a_box(action, previous),
        };
        danger.map(|d| level::high_reason(action, d))
    })
}

/// Where the last of `steps` typed all that Enter submits, when it only looks
/// there. The rules know Linux shells and paths: on Windows nothing passes.
fn only_looks(steps: &[Step<'_>], local: Local<'_>) -> Option<Place> {
    let (typing, before) = steps.split_last().filter(|_| !cfg!(windows))?;
    if typing.outcome != "ok" {
        return None;
    }
    let text = typing.action.text.as_deref().unwrap_or("");
    let place = line::empty_line(before, local)?;
    let looks = match place {
        Place::Terminal => is_read_only(text, local),
        Place::FilesLocation => is_folder_path(text, local),
        Place::AddressBar => is_web_page(text),
    };
    looks.then_some(place)
}

/// On Windows the rule is off: every Enter after typing asks as before.
#[cfg(all(test, windows))]
mod windows_tests {
    use super::{Step, risky_review_after};
    use crate::action::Action;

    fn a(json: &str) -> Action {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn every_enter_after_typing_asks() {
        let open = a(r#"{"action":"tool","name":"open_app","args":{"name":"Terminal"}}"#);
        let enter = a(r#"{"action":"key","text":"return"}"#);
        for text in ["ls", "sha256sum FreeBSD.iso", "cd Downloads"] {
            let typed = a(&format!(r#"{{"action":"type","text":"{text}"}}"#));
            let steps = [
                Step {
                    action: &open,
                    outcome: "ok: Launched Terminal",
                },
                Step {
                    action: &typed,
                    outcome: "ok",
                },
            ];
            assert_eq!(
                risky_review_after(&enter, &steps).as_deref(),
                Some(crate::action::risk::SUBMIT_REASON),
                "{text}"
            );
        }
    }
}
