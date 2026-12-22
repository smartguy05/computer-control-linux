//! What is said when a foreground request does not finish. Before 2026-12-21 a
//! request that ran out of steps ended in silence (only the pill's caption said
//! so), and an empty answer said nothing at all. A turn that ended because the
//! screen could not be seen (the computer is locked) says what the user must do
//! instead (`ScreenBlock::spoken`), and offers no retry.

use cc_core::event::AgentEvent;
use cc_core::workers::is_background;
use cc_core::{CoreError, ScreenBlock};

/// The line for a foreground turn that failed, or `None` (it was stopped, it is
/// background work, or it did not fail). With `retry`, a step-limit failure ends
/// with the stronger-model offer.
pub fn line(event: &AgentEvent, retry: bool) -> Option<String> {
    let AgentEvent::Error { worker, message } = event else {
        return None;
    };
    if is_background(*worker) || *message == CoreError::Cancelled.to_string() {
        return None;
    }
    if let Some(block) = ScreenBlock::in_message(message) {
        return Some(block.spoken().into());
    }
    if let Some(n) = step_limit(message) {
        let line = format!("I couldn't finish that in {n} steps.");
        return Some(if retry {
            format!("{line} Want me to try again with a stronger model?")
        } else {
            line
        });
    }
    Some(format!(
        "I couldn't finish that: {}",
        super::sentence(message)
    ))
}

/// The step count in a step-limit error's text.
pub(super) fn step_limit(message: &str) -> Option<usize> {
    let prefix = CoreError::StepLimit(0).to_string();
    let head = prefix.split('(').next()?;
    message
        .strip_prefix(head)?
        .strip_prefix('(')?
        .split(')')
        .next()?
        .parse()
        .ok()
}

/// Whether `event` is a foreground step-limit failure (the retry can be offered).
pub fn is_step_limit(event: &AgentEvent) -> bool {
    matches!(event, AgentEvent::Error { worker, message }
        if !is_background(*worker) && step_limit(message).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::workers::BACKGROUND_BASE;

    fn error(worker: usize, e: CoreError) -> AgentEvent {
        AgentEvent::Error {
            worker,
            message: e.to_string(),
        }
    }

    #[test]
    fn running_out_of_steps_is_said_and_offers_a_retry() {
        let e = error(0, CoreError::StepLimit(20));
        assert!(is_step_limit(&e));
        assert_eq!(
            line(&e, true).as_deref(),
            Some("I couldn't finish that in 20 steps. Want me to try again with a stronger model?")
        );
        assert_eq!(
            line(&e, false).as_deref(),
            Some("I couldn't finish that in 20 steps.")
        );
    }

    #[test]
    fn other_failures_are_said_and_a_stop_is_not() {
        let e = error(0, CoreError::Model("HTTP 500 from the provider".into()));
        assert!(
            line(&e, true)
                .unwrap()
                .starts_with("I couldn't finish that: ")
        );
        assert!(!is_step_limit(&e));
        assert_eq!(line(&error(0, CoreError::Cancelled), true), None);
        // Background failures have their own line.
        assert_eq!(
            line(&error(BACKGROUND_BASE, CoreError::StepLimit(40)), true),
            None
        );
    }

    #[test]
    fn a_screen_that_cannot_be_seen_says_what_to_do_and_offers_no_retry() {
        const LOCKED: &str =
            "The computer is locked, so I can't see the screen. Unlock it and ask me again.";
        const PERMISSION: &str = "Windows is asking for permission. That needs a helper.";
        let cases = [
            (
                CoreError::screen_unavailable(ScreenBlock::Locked, "WTS_SESSION_LOCK"),
                LOCKED,
            ),
            (
                CoreError::screen_unavailable(ScreenBlock::PermissionPrompt, "UAC"),
                PERMISSION,
            ),
            // The Windows desktop's texts before it switches to the variant.
            (
                CoreError::Desktop(
                    "locked: the computer is locked, so ccwin cannot see or use the screen \
                     until it is unlocked"
                        .into(),
                ),
                LOCKED,
            ),
            (
                CoreError::Desktop(
                    "secure desktop: Windows is asking for permission. That needs a helper.".into(),
                ),
                PERMISSION,
            ),
        ];
        for (e, want) in cases {
            let event = error(0, e);
            assert!(!is_step_limit(&event), "no stronger-model offer");
            assert_eq!(line(&event, true).as_deref(), Some(want));
            assert_eq!(line(&event, false).as_deref(), Some(want));
        }
        let other = error(
            0,
            CoreError::screen_unavailable(ScreenBlock::Other, "no frames"),
        );
        assert_eq!(
            line(&other, true).as_deref(),
            Some(ScreenBlock::Other.spoken())
        );
        // Background work keeps its own line.
        let bg = error(
            BACKGROUND_BASE,
            CoreError::screen_unavailable(ScreenBlock::Locked, "lock"),
        );
        assert_eq!(line(&bg, true), None);
    }
}
