//! What the session is doing, followed from its UI events, so a saved
//! setting asks before a restart that would stop something.

use cc_assistant::UiEvent;
use cc_assistant::settings::Activity;
use cc_core::AgentEvent;
use cc_core::action::parse_action;
use cc_core::settings::Busy;
use cc_core::workers::is_background;

fn click() -> cc_core::Action {
    parse_action(r#"{"action":"click","x":0.5,"y":0.5,"message":"Click it"}"#).unwrap()
}

/// A background worker's id.
fn background() -> usize {
    let worker = cc_core::workers::BACKGROUND_BASE + 1;
    assert!(is_background(worker));
    worker
}

#[test]
fn idle_until_a_turn_starts_and_after_it_finishes() {
    let mut a = Activity::default();
    assert_eq!(a.busy(), Busy::default());
    a.observe(&UiEvent::Agent(AgentEvent::Started {
        worker: 0,
        prompt: "hi".into(),
    }));
    assert!(a.busy().turn && !a.busy().approval);
    a.observe(&UiEvent::Agent(AgentEvent::Finished { worker: 0 }));
    assert_eq!(a.busy(), Busy::default());
}

#[test]
fn a_card_is_a_waiting_approval_until_its_step_runs_or_is_skipped() {
    let mut a = Activity::default();
    a.observe(&UiEvent::Agent(AgentEvent::Started {
        worker: 0,
        prompt: "click".into(),
    }));
    a.observe(&UiEvent::Confirm {
        id: 1,
        worker: 0,
        action: click(),
        about: Default::default(),
    });
    assert!(a.busy().approval);
    a.observe(&UiEvent::Agent(AgentEvent::Skipped {
        worker: 0,
        action: click(),
    }));
    assert!(!a.busy().approval && a.busy().turn);
    a.observe(&UiEvent::Review {
        id: 2,
        worker: 0,
        action: click(),
        reason: "sends".into(),
        seconds: 3,
        about: cc_core::action::about::about(&click(), None, None),
    });
    assert!(a.busy().approval);
    a.observe(&UiEvent::Agent(AgentEvent::Executed {
        worker: 0,
        action: click(),
    }));
    assert!(!a.busy().approval);
}

#[test]
fn background_work_and_its_reviews_count() {
    let mut a = Activity::default();
    a.observe(&UiEvent::Background(1));
    assert!(
        a.busy().background && !a.busy().turn,
        "a background task is not the turn"
    );
    a.observe(&UiEvent::Review {
        id: 3,
        worker: background(),
        action: click(),
        reason: "sends".into(),
        seconds: 0,
        about: cc_core::action::about::about(&click(), None, None),
    });
    assert!(
        a.busy().approval,
        "a waiting background step is an approval too"
    );
    a.observe(&UiEvent::Agent(AgentEvent::Finished {
        worker: background(),
    }));
    a.observe(&UiEvent::Background(0));
    assert_eq!(a.busy(), Busy::default());
}

#[test]
fn a_finished_turn_ends_its_open_approval() {
    let mut a = Activity::default();
    a.observe(&UiEvent::Confirm {
        id: 1,
        worker: 0,
        action: click(),
        about: Default::default(),
    });
    a.observe(&UiEvent::Agent(AgentEvent::Finished { worker: 0 }));
    assert_eq!(
        a.busy(),
        Busy::default(),
        "Stop ends the turn without an Executed"
    );
}
