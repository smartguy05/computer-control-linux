//! Keeping a turn from going round in circles, and from ending in silence
//! (2026-12-21: a Discord search tried the same click three times, used all its
//! steps, said nothing, and the user's correction was lost).

use crate::CoreError;
use crate::action::{Action, ActionKind};
use crate::prompt::StepRecord;

/// The same step this many times in one turn is pointed out to the model.
pub(super) const REPEATS: usize = 3;

/// The outcome recorded for what the user said while the turn ran.
pub(super) fn note_outcome(text: &str) -> String {
    format!("The user just said: \"{text}\". Take it into account from now on.")
}

/// The outcome recorded before the last step.
pub(super) const LAST_STEP: &str = "This is your last step: reply with done, saying what you \
     found and what you could not do.";

/// The outcome recorded when the newest step repeats an earlier one
/// [`REPEATS`] times.
pub(super) fn repeat_outcome() -> String {
    format!(
        "You have tried this {REPEATS} times; try another way, or finish with done \
         and say what is in the way."
    )
}

/// What makes two steps "the same": the kind, where (to 1 % of the screen) and
/// what was typed or called. `None` for steps that are fine to repeat.
fn key(a: &Action) -> Option<String> {
    if matches!(a.action, ActionKind::Done) {
        return None;
    }
    let at = |v: Option<f64>| v.map(|v| (v * 100.0).round() as i64);
    Some(format!(
        "{:?} {:?} {:?} {:?} {:?} {:?}",
        a.action,
        at(a.x),
        at(a.y),
        a.text,
        a.name,
        a.args
    ))
}

/// Whether `action`, just taken, is the [`REPEATS`]th of its kind in `steps`
/// (which already hold it).
pub(super) fn repeated(steps: &[StepRecord], action: &Action) -> bool {
    let Some(k) = key(action) else {
        return false;
    };
    let n = steps
        .iter()
        .filter(|s| key(&s.action).as_ref() == Some(&k))
        .count();
    n == REPEATS
}

/// What the history keeps of a turn that did not finish, so a follow-up ("no, the
/// other site") makes sense to the next turn.
pub(super) fn failure_summary(error: &CoreError, steps: &[StepRecord]) -> String {
    let why = match error {
        CoreError::Cancelled => "the user stopped it".to_string(),
        CoreError::StepLimit(n) => format!("it used all {n} steps"),
        e => e.to_string(),
    };
    let last: Vec<String> = steps
        .iter()
        .rev()
        .take(4)
        .rev()
        .map(|s| {
            let a = serde_json::to_string(&s.action).unwrap_or_default();
            format!("{a} -> {}", s.outcome)
        })
        .collect();
    let mut out = format!("(Couldn't finish: {why}.)");
    if !last.is_empty() {
        out.push_str(" Last steps: ");
        out.push_str(&last.join("; "));
    }
    out
}

/// What the history keeps of a finished turn: its answer, or, when it ended
/// without a word because the app said it ("Okay, I'll download FreeBSD at
/// 7:06 PM."), what its last tool step did, in full. So "what is it?" and
/// "did you start it?" can be answered.
pub(super) fn kept_answer(answer: &str, steps: &[StepRecord]) -> String {
    if !answer.trim().is_empty() {
        return answer.to_string();
    }
    steps
        .last()
        .filter(|s| s.action.action == ActionKind::Tool)
        .and_then(|s| s.outcome.strip_prefix("ok: "))
        .unwrap_or_default()
        // A question mark here would read as our question (`workers::Asked`).
        .replace('?', ".")
}

/// What kind of reply was rejected, in fixed words (never the reply's text).
pub(super) fn rejected_kind(e: &CoreError) -> &'static str {
    match e {
        CoreError::Parse(_) => "it does not parse",
        CoreError::InvalidAction(_) => "an invalid action",
        _ => "an unusable reply",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(x: f64) -> Action {
        serde_json::from_str(&format!(r#"{{"action":"click","x":{x},"y":0.5}}"#)).unwrap()
    }

    fn steps(actions: &[Action]) -> Vec<StepRecord> {
        actions
            .iter()
            .map(|a| StepRecord {
                action: a.clone(),
                outcome: "ok".into(),
            })
            .collect()
    }

    #[test]
    fn only_the_third_same_step_counts() {
        let s = steps(&[click(0.5), click(0.3), click(0.501)]);
        assert!(!repeated(&s, &click(0.5)));
        let s = steps(&[click(0.5), click(0.3), click(0.501), click(0.5)]);
        assert!(repeated(&s, &click(0.5)));
        let s = steps(&[click(0.5), click(0.5), click(0.5), click(0.5)]);
        assert!(!repeated(&s, &click(0.5)), "said once, at the third");
    }

    #[test]
    fn notes_and_answers_are_not_repeats() {
        let note = Action::done("(the user said)");
        let s = steps(&[note.clone(), note.clone(), note.clone()]);
        assert!(!repeated(&s, &note));
    }

    #[test]
    fn a_failure_keeps_why_and_the_last_steps() {
        let s = steps(&[click(0.1), click(0.2), click(0.3), click(0.4), click(0.5)]);
        let text = failure_summary(&CoreError::StepLimit(20), &s);
        assert!(
            text.starts_with("(Couldn't finish: it used all 20 steps.)"),
            "{text}"
        );
        assert!(!text.contains("0.1") && text.contains("0.5"), "{text}");
        assert_eq!(
            failure_summary(&CoreError::Cancelled, &[]),
            "(Couldn't finish: the user stopped it.)"
        );
    }

    #[test]
    fn a_turn_the_app_answered_for_is_remembered_by_what_it_did() {
        let mut done = steps(&[Action {
            action: ActionKind::Tool,
            ..Action::default()
        }]);
        done[0].outcome = "ok: Started in the background: find out who won?".into();
        assert_eq!(
            kept_answer("", &done),
            "Started in the background: find out who won."
        );
        assert_eq!(kept_answer("Hi.", &done), "Hi.");
        assert_eq!(kept_answer("", &steps(&[click(0.5)])), "");
    }
}
