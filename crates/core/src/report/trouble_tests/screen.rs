//! A turn that ended because the screen could not be seen (the computer is
//! locked, a permission prompt is up) is not a fault: it never counts towards a
//! report offer, in the new variant's words or the legacy Windows ones.

use super::*;
use crate::ScreenBlock;

/// What `AgentEvent::Error` carries for each way of saying it.
fn messages() -> Vec<String> {
    vec![
        CoreError::screen_unavailable(ScreenBlock::Locked, "WTS_SESSION_LOCK").to_string(),
        CoreError::screen_unavailable(ScreenBlock::PermissionPrompt, "UAC").to_string(),
        CoreError::screen_unavailable(ScreenBlock::Other, "no frames").to_string(),
        CoreError::Desktop(
            "locked: the computer is locked, so ccwin cannot see or use the screen until it is \
             unlocked"
                .into(),
        )
        .to_string(),
        CoreError::Desktop(
            "secure desktop: Windows is asking for permission. That needs a helper.".into(),
        )
        .to_string(),
    ]
}

/// How the session turns a finished turn's error into `Ended`
/// (`cc_assistant::report::follow`).
fn ended_by(message: &str) -> Ended {
    Trouble::of(message).map_or(Ended::Cancelled, Ended::Failed)
}

#[test]
fn a_screen_that_cannot_be_seen_is_no_trouble() {
    for m in messages() {
        assert_eq!(Trouble::of(&m), None, "{m}");
    }
    // Ordinary desktop failures still are.
    assert_eq!(
        Trouble::of(&CoreError::Desktop("the stream ended".into()).to_string()),
        Some(Trouble::Other)
    );
    assert_eq!(
        Trouble::of(&CoreError::Hidden("Bank".into()).to_string()),
        Some(Trouble::Refused)
    );
}

#[test]
fn two_locked_turns_never_lead_to_an_offer() {
    for m in messages() {
        let mut d = detector();
        ended(&mut d, "open my email", ended_by(&m), 0);
        ended(&mut d, "read me the news", ended_by(&m), 1);
        ended(&mut d, "what is on my screen", ended_by(&m), 2);
        assert_eq!(d.offer(at(3), free()), None, "{m}");
    }
}

#[test]
fn locked_turns_do_not_add_to_real_failures() {
    let mut d = detector();
    failed(&mut d, "open my email", Trouble::Model, 0);
    let locked = CoreError::screen_unavailable(ScreenBlock::Locked, "lock").to_string();
    ended(&mut d, "open my email", ended_by(&locked), 1);
    ended(&mut d, "read me the news", ended_by(&locked), 2);
    assert_eq!(d.offer(at(3), free()), None);
}
