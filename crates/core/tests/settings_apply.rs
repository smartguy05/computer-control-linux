//! After Save: restart the running assistant at once when it is idle, ask
//! first when it is busy, and never approve a waiting step by restarting.

use cc_core::settings::apply::{LATER, NOW, decide, question};
use cc_core::settings::form::Outcome;
use cc_core::settings::{Apply, Busy};

fn saved(restart: bool) -> Outcome {
    Outcome::Saved {
        restart,
        backup: None,
        unsaved_keys: vec![],
    }
}

const IDLE: Busy = Busy {
    turn: false,
    approval: false,
    background: false,
};

#[test]
fn nothing_saved_or_nothing_needing_a_restart_tells_the_assistant_nothing() {
    assert_eq!(decide(&Outcome::Nothing, true, IDLE), Apply::Nothing);
    assert_eq!(
        decide(&Outcome::Refused("no".into()), true, IDLE),
        Apply::Nothing
    );
    assert_eq!(decide(&saved(false), true, IDLE), Apply::Nothing);
    assert_eq!(
        decide(&saved(true), false, IDLE),
        Apply::Nothing,
        "no assistant running: the next start reads the file"
    );
}

#[test]
fn an_idle_assistant_restarts_at_once() {
    assert_eq!(decide(&saved(true), true, IDLE), Apply::Restart);
}

#[test]
fn a_busy_assistant_is_never_restarted_without_asking() {
    for busy in [
        Busy { turn: true, ..IDLE },
        Busy {
            approval: true,
            ..IDLE
        },
        Busy {
            background: true,
            ..IDLE
        },
    ] {
        assert!(busy.any());
        assert_eq!(decide(&saved(true), true, busy), Apply::Ask(busy));
    }
    assert!(!IDLE.any());
}

#[test]
fn the_question_says_what_restarting_now_stops_and_never_approves() {
    let waiting = question(Busy {
        approval: true,
        turn: true,
        ..IDLE
    });
    assert!(
        waiting.contains("skip"),
        "a waiting step is skipped: {waiting}"
    );
    assert!(!waiting.to_lowercase().contains("approve it"), "{waiting}");
    let working = question(Busy { turn: true, ..IDLE });
    assert!(working.contains("stop"), "{working}");
    let background = question(Busy {
        background: true,
        ..IDLE
    });
    assert!(background.contains("background"), "{background}");
    for q in [&waiting, &working, &background] {
        assert!(q.contains(NOW) || q.contains("now"), "{q}");
        assert!(q.trim_end().ends_with('?'), "a question: {q}");
    }
    assert_ne!(NOW, LATER);
}

#[test]
fn the_status_after_save_says_what_happens_next() {
    use cc_core::settings::apply::status;
    let now = status(&saved(true), Apply::Restart, true);
    assert!(
        now.starts_with("Saved.") && now.contains("Restarting"),
        "{now}"
    );
    let later = status(&saved(true), Apply::Nothing, false);
    assert!(later.contains("next time"), "{later}");
    let nothing = status(&Outcome::Nothing, Apply::Nothing, true);
    assert_eq!(nothing, Outcome::Nothing.message());
    let refused = status(&Outcome::Refused("no".into()), Apply::Nothing, true);
    assert!(refused.starts_with("Not saved"), "{refused}");
}
