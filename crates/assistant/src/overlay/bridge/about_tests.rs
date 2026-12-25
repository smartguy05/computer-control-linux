//! Review cards say what they are for; the chip says when a background task
//! needs an answer.

use super::tests::caps;
use super::*;
use crate::confirm::{PEEK_HINT, Peek, review_text};
use cc_core::Action;
use cc_core::action::about::{Place, about};
use cc_core::workers::BACKGROUND_BASE;

fn enter_after(cmd: &str) -> (Action, Action) {
    let typed = Action {
        action: cc_core::ActionKind::Type,
        text: Some(cmd.into()),
        message: Some("Type the command".into()),
        ..Action::default()
    };
    let enter: Action = serde_json::from_str(r#"{"action":"key","text":"return"}"#).unwrap();
    (typed, enter)
}

const REASON: &str = "Pressing Enter will submit what was just typed.";

fn review(worker: usize, place: Option<Place>) -> UiEvent {
    let (typed, enter) = enter_after("wget -c https://example.com/big.iso");
    UiEvent::Review {
        id: 9,
        worker,
        about: about(&enter, Some(&typed), place),
        action: enter,
        reason: REASON.into(),
        seconds: if worker == 0 { 3 } else { 0 },
    }
}

#[test]
fn a_background_card_says_what_enter_runs_where_and_offers_peek() {
    let e = review(BACKGROUND_BASE, Some(Place::App("Terminal".into())));
    let UiEvent::Review { about, .. } = &e else {
        unreachable!()
    };
    let want = review_text(BACKGROUND_BASE, about, REASON, Peek::Offered);
    match Bridge::new(caps(3)).map(&e).as_slice() {
        [Call::Card(9, title, detail, buttons)] => {
            assert_eq!((title, detail), (&want.title, &want.detail));
            assert!(
                detail.contains("wget -c https://example.com/big.iso"),
                "{detail}"
            );
            assert!(title.contains("in Terminal"), "{title}");
            assert!(detail.contains(PEEK_HINT), "{detail}");
            assert!(buttons.iter().any(|b| b == "peek=Peek"));
            assert!(!title.contains("Return"), "words, not a key name: {title}");
        }
        other => panic!("{other:?}"),
    }
    // An older overlay's Allow card says the same, but has no Peek to offer.
    match Bridge::default().map(&e).as_slice() {
        [Call::Ask(9, title, detail)] => {
            assert_eq!(title, &want.title);
            assert!(detail.contains("wget -c"), "{detail}");
            assert!(!detail.contains(PEEK_HINT), "no Peek button: {detail}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_foreground_countdown_card_says_what_it_sends() {
    let e = review(0, None);
    match Bridge::new(caps(5)).map(&e).as_slice() {
        [Call::Review(9, title, detail, 3)] => {
            assert!(
                title.contains("Download a file from example.com"),
                "{title}"
            );
            assert!(detail.contains("wget -c"), "{detail}");
            assert!(!detail.contains(PEEK_HINT), "{detail}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_chip_says_when_a_background_task_needs_you() {
    let mut b = Bridge::new(caps(3));
    assert_eq!(
        b.map(&UiEvent::Background(1)),
        vec![Call::Background(1, "1 background task".into())]
    );
    assert_eq!(
        b.map(&UiEvent::BackgroundWaiting(true)),
        vec![Call::Background(1, "1 background task needs you".into())]
    );
    assert_eq!(
        b.map(&UiEvent::Background(2)),
        vec![Call::Background(
            2,
            "2 background tasks: one needs you".into()
        )]
    );
    assert_eq!(
        b.map(&UiEvent::BackgroundWaiting(false)),
        vec![Call::Background(2, "2 background tasks".into())]
    );
    assert_eq!(
        b.map(&UiEvent::Background(0)),
        vec![Call::Background(0, String::new())]
    );
    // With no task counted there is no chip to change.
    assert_eq!(b.map(&UiEvent::BackgroundWaiting(true)), vec![]);
}

#[test]
fn background_work_leaves_the_pills_state_to_the_foreground() {
    // The extension draws the "working in the background" dot itself from the
    // resting state and the chip's count (look.js), so an older extension
    // never gets a state it does not know.
    let mut b = Bridge::new(caps(6));
    b.map(&UiEvent::Background(1));
    assert_eq!(
        b.map(&UiEvent::Voice(VoiceState::Armed)),
        vec![Call::State("armed")]
    );
}

fn confirm(worker: usize, place: Option<Place>) -> UiEvent {
    let (typed, enter) = enter_after("wget -c https://example.com/big.iso");
    UiEvent::Confirm {
        id: 4,
        worker,
        about: about(&enter, Some(&typed), place),
        action: enter,
    }
}

/// `confirm = "every"`: the cards say what they are for, never coordinates.
#[test]
fn confirm_cards_say_what_they_are_for() {
    let e = confirm(BACKGROUND_BASE, Some(Place::App("Terminal".into())));
    match Bridge::new(caps(3)).map(&e).as_slice() {
        [Call::Card(4, title, detail, buttons)] => {
            assert!(
                title.contains("Download a file from example.com in Terminal"),
                "{title}"
            );
            assert!(detail.contains("wget -c"), "{detail}");
            assert!(detail.contains(PEEK_HINT), "{detail}");
            assert!(buttons.iter().any(|b| b == "peek=Peek"));
        }
        other => panic!("{other:?}"),
    }
    match Bridge::default().map(&e).as_slice() {
        [Call::Ask(4, title, detail)] => {
            assert!(
                title.contains("Download a file from example.com"),
                "{title}"
            );
            assert!(!detail.contains(PEEK_HINT), "{detail}");
        }
        other => panic!("{other:?}"),
    }
    match Bridge::new(caps(5)).map(&confirm(0, None)).as_slice() {
        [Call::Ask(4, title, detail)] => {
            assert_eq!(title, "Download a file from example.com");
            assert!(detail.contains("wget -c"), "{detail}");
            assert!(!title.contains('%'), "{title}");
        }
        other => panic!("{other:?}"),
    }
}
