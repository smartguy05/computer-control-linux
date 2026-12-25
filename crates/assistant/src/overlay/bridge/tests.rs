//! The bridge's mapping, event by event.

use super::*;
use cc_core::{Action, AgentEvent};

/// What the extension of protocol `version` can show (cards from v3, marks
/// from v4, the hidden-apps menu from v5).
pub(super) fn caps(version: u32) -> OverlayCaps {
    OverlayCaps {
        cards: version >= 3,
        marks: version >= 4,
        privacy: version >= 5,
    }
}

fn click(message: &str) -> Action {
    serde_json::from_str(&format!(
        r#"{{"action":"click","x":0.25,"y":0.5,"message":"{message}"}}"#
    ))
    .unwrap()
}

#[test]
fn agent_turn_maps_to_state_pointer_and_caption() {
    let mut b = Bridge::default();
    let started = UiEvent::Agent(AgentEvent::Started {
        worker: 0,
        prompt: "x".into(),
    });
    assert_eq!(b.map(&started), vec![Call::Clear, Call::State("thinking")]);
    let planned = UiEvent::Agent(AgentEvent::Planned {
        worker: 0,
        action: click("Click Save"),
        // On the whole desktop the click is elsewhere than in the screenshot.
        at: Some(cc_core::action::Point { x: 0.625, y: 0.5 }),
        plan: cc_core::StepPlan::Runs,
    });
    assert_eq!(
        b.map(&planned),
        vec![
            Call::State("acting"),
            Call::Pointer(0.625, 0.5),
            Call::Caption("status", "Click Save".into())
        ]
    );
    // Voice going idle mid-turn keeps showing work in progress.
    assert_eq!(
        b.map(&UiEvent::Voice(VoiceState::Armed)),
        vec![Call::State("thinking")]
    );
    let done = UiEvent::Agent(AgentEvent::Finished { worker: 0 });
    assert_eq!(b.map(&done), vec![Call::State("armed"), Call::Dismiss(0)]);
}

#[test]
fn follow_up_window_has_its_own_state() {
    let mut b = Bridge::default();
    assert_eq!(
        b.map(&UiEvent::Voice(VoiceState::FollowUp)),
        vec![Call::State("followup")]
    );
    b.map(&UiEvent::Agent(AgentEvent::Started {
        worker: 0,
        prompt: "x".into(),
    }));
    assert_eq!(
        b.map(&UiEvent::Voice(VoiceState::FollowUp)),
        vec![Call::State("thinking")]
    );
}

#[test]
fn partial_transcripts_accumulate() {
    let mut b = Bridge::default();
    b.map(&UiEvent::AssistantPartial("Hel".into()));
    assert_eq!(
        b.map(&UiEvent::AssistantPartial("lo".into())),
        vec![Call::Caption("assistant", "Hello".into())]
    );
    b.map(&UiEvent::UserSaid("next".into()));
    assert_eq!(
        b.map(&UiEvent::AssistantPartial("A".into())),
        vec![Call::Caption("assistant", "A".into())]
    );
}

#[test]
fn reviews_go_to_the_overlay_not_the_panel() {
    let mut b = Bridge::default();
    let review = UiEvent::Review {
        id: 7,
        worker: 0,
        action: click("Send"),
        reason: "Send the email".into(),
        seconds: 3,
        about: cc_core::action::about::about(&click("Send"), None, None),
    };
    assert_eq!(
        b.map(&review),
        // The card's words come from `confirm::review_text`: the step's own
        // wording, never coordinates.
        vec![Call::Review(7, "Send".into(), "Send the email".into(), 3)]
    );
    assert!(!Bridge::panel_wants(&review));
    assert!(Bridge::panel_wants(&UiEvent::Notice("hi".into())));
}

/// "It waits and never runs on its own" (`approve_by = "both"`, live voice): the
/// extension counts a review of 0 seconds down from 1, so it is an Ask card.
#[test]
fn a_review_without_a_countdown_is_asked() {
    let review = UiEvent::Review {
        id: 7,
        worker: 0,
        action: click("Send"),
        reason: "Send the email".into(),
        seconds: 0,
        about: cc_core::action::about::about(&click("Send"), None, None),
    };
    let ask = Call::Ask(7, "Send".into(), "Send the email".into());
    assert_eq!(Bridge::default().map(&review), vec![ask]);
}

#[test]
fn background_work_stays_off_the_users_pill() {
    let mut b = Bridge::default();
    let w = cc_core::workers::BACKGROUND_BASE;
    for e in [
        AgentEvent::Started {
            worker: w,
            prompt: "x".into(),
        },
        AgentEvent::Planned {
            worker: w,
            action: click("Click Search"),
            at: None,
            plan: cc_core::StepPlan::Runs,
        },
        AgentEvent::Status {
            worker: w,
            text: "Thinking…".into(),
        },
        AgentEvent::Reply {
            worker: w,
            text: "done".into(),
        },
        AgentEvent::Finished { worker: w },
    ] {
        assert_eq!(
            b.map(&UiEvent::Agent(e)),
            vec![],
            "background events are silent"
        );
    }
    assert_eq!(
        b.map(&UiEvent::Agent(AgentEvent::Error {
            worker: w,
            message: "no network".into()
        })),
        vec![Call::Caption(
            "notice",
            "Background task: no network".into()
        )]
    );
    assert!(matches!(
        b.map(&UiEvent::Background(2)).as_slice(),
        [Call::Background(2, _)]
    ));
}

#[test]
fn background_reviews_wait_for_an_answer() {
    let review = UiEvent::Review {
        id: 9,
        worker: cc_core::workers::BACKGROUND_BASE,
        action: click("Submit"),
        reason: "Submits the form".into(),
        seconds: 0,
        about: cc_core::action::about::about(&click("Submit"), None, None),
    };
    let mut v3 = Bridge::new(caps(3));
    match v3.map(&review).as_slice() {
        [Call::Card(9, title, detail, buttons)] => {
            assert!(title.starts_with("Background task wants to"));
            assert!(detail.starts_with("Submits the form"), "{detail}");
            assert!(detail.contains(crate::confirm::PEEK_HINT), "{detail}");
            assert!(buttons.iter().any(|b| b.starts_with("approve=")));
            assert!(buttons.iter().any(|b| b.starts_with("peek=")));
        }
        other => panic!("{other:?}"),
    }
    let mut v2 = Bridge::default();
    assert!(matches!(v2.map(&review).as_slice(), [Call::Ask(9, _, _)]));
}

#[test]
fn the_hidden_apps_list_goes_to_overlays_that_know_it() {
    let e = UiEvent::Privacy("[]".into());
    assert_eq!(
        Bridge::new(caps(5)).map(&e),
        vec![Call::Privacy("[]".into())]
    );
    assert!(Bridge::new(caps(4)).map(&e).is_empty());
    assert!(!Bridge::panel_wants(&e));
}

#[test]
fn hand_offs_become_cards() {
    let h = UiEvent::HandOff {
        id: 1 << 40,
        title: "Done: Flights".into(),
        summary: "Cheapest is $212.".into(),
        buttons: vec!["show=Show me".into(), "dismiss=Dismiss".into()],
    };
    let mut v3 = Bridge::new(caps(3));
    assert!(matches!(v3.map(&h).as_slice(), [Call::Card(_, _, _, b)] if b.len() == 2));
    let mut v2 = Bridge::default();
    assert_eq!(
        v2.map(&h),
        vec![Call::Caption(
            "assistant",
            "Done: Flights: Cheapest is $212.".into()
        )]
    );
}
