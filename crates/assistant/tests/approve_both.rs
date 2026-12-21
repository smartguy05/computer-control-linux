//! Spoken approvals under `approve_by = "both"` (the card and the voice race; the
//! first answer wins and the other is withdrawn), hidden-app reveals by voice,
//! and background steps, which still go to their card.

mod common;

use cc_assistant::UiEvent;
use cc_assistant::approve::{Heard, ScriptedHearing};
use cc_core::config::{ApproveBy, ConfirmPolicy};
use cc_core::session::question::{self, WONT_DO};
use cc_core::session::{Ask, Confirmer, Decision};
use cc_core::workers::BACKGROUND_BASE;
use common::approve::*;
use std::time::Duration;

const BOTH: ApproveBy = ApproveBy::Both;

/// The next card event (Confirm, Review or HandOff) and its id.
async fn next_card(v: &Voiced) -> (u64, UiEvent) {
    let wait = async {
        loop {
            let e = v.ui.recv().await.expect("the confirmer is alive");
            match &e {
                UiEvent::Confirm { id, .. }
                | UiEvent::Review { id, .. }
                | UiEvent::HandOff { id, .. } => return (*id, e),
                _ => {}
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), wait)
        .await
        .expect("a card goes up")
}

/// Whether `DismissCard(id)` arrives within 2 s.
async fn dismissed(v: &Voiced, id: u64) -> bool {
    let wait = async {
        loop {
            match v.ui.recv().await {
                Ok(UiEvent::DismissCard(i)) if i == id => return true,
                Ok(_) => {}
                Err(_) => return false,
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(2), wait)
        .await
        .unwrap_or(false)
}

#[tokio::test]
async fn the_card_answering_first_withdraws_the_listening() {
    let v = voiced(BOTH, ScriptedHearing::held([]), 2);
    let (mut a, _, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
    let running = tokio::spawn(async move {
        let r = turn(&mut a, "send it").await;
        (r, a)
    });
    let (id, card) = next_card(&v).await;
    assert!(
        matches!(card, UiEvent::Confirm { worker: 0, .. }),
        "{card:?}"
    );
    eventually("listening for the answer", || v.hearing.listening() == 1).await;
    assert!(v.floor.is_asking(), "the interceptor holds requests back");
    v.cards.answer(id, Decision::Run);
    let (result, _a) = running.await.unwrap();
    assert!(result.is_ok());
    assert_eq!(clicks(&desktop), 1, "the card's answer ran the step");
    eventually("listening withdrawn", || v.hearing.listening() == 0).await;
    assert_eq!(
        v.hearing.floor_seen(),
        [true],
        "the floor was open as it listened"
    );
    assert!(
        !v.floor.is_open() && !v.floor.is_asking(),
        "the microphone is given back"
    );
    assert!(
        !v.hearing.said().iter().any(|s| s == WONT_DO),
        "nothing is said about a step the card approved"
    );
}

#[tokio::test]
async fn the_voice_answering_first_takes_the_card_down() {
    let v = voiced(BOTH, ScriptedHearing::answers(["yes"]), 2);
    let (mut a, _, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
    let running = tokio::spawn(async move { turn(&mut a, "send it").await });
    let (id, _) = next_card(&v).await;
    assert!(dismissed(&v, id).await, "the card is withdrawn");
    assert!(running.await.unwrap().is_ok());
    assert_eq!(clicks(&desktop), 1);
    assert_eq!(
        v.hearing.floor_seen(),
        [true],
        "the floor was open as it listened"
    );
    v.cards.answer(id, Decision::Stop);
    assert_eq!(v.stops(), 0, "a late button press does nothing");
}

#[tokio::test]
async fn a_spoken_no_wins_over_a_card_nobody_pressed() {
    let v = voiced(BOTH, ScriptedHearing::answers(["no"]), 2);
    let (mut a, _, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
    let running = tokio::spawn(async move { turn(&mut a, "send it").await });
    let (id, _) = next_card(&v).await;
    assert!(dismissed(&v, id).await);
    assert!(running.await.unwrap().is_ok());
    assert_eq!(clicks(&desktop), 0);
}

#[tokio::test]
async fn under_both_a_review_card_never_counts_down() {
    let v = voiced(BOTH, ScriptedHearing::held([]), 2);
    let (mut a, _, desktop) = agent(&[BUY, DONE], v.confirmer.clone(), ConfirmPolicy::Risky);
    let running = tokio::spawn(async move { turn(&mut a, "buy the kettle").await });
    let (id, card) = next_card(&v).await;
    match card {
        UiEvent::Review { seconds, .. } => {
            assert_eq!(seconds, 0, "risky steps never run on their own")
        }
        other => panic!("expected a review card: {other:?}"),
    }
    v.cards.answer(id, Decision::Skip);
    assert!(running.await.unwrap().is_ok());
    assert_eq!(clicks(&desktop), 0);
}

#[tokio::test]
async fn under_both_an_unheard_question_leaves_the_card_to_decide() {
    for (hearing, gave_up) in [
        (
            ScriptedHearing::answers(["yes"]).no_speaker(),
            (|h: &ScriptedHearing| h.says() == 1) as fn(&ScriptedHearing) -> bool,
        ),
        (
            ScriptedHearing::heard([Heard::Failed("no microphone".into())]),
            |h: &ScriptedHearing| h.listens() == 1 && h.listening() == 0,
        ),
    ] {
        let v = voiced(BOTH, hearing, 2);
        let (mut a, _, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
        let running = tokio::spawn(async move { turn(&mut a, "send it").await });
        let (id, _) = next_card(&v).await;
        eventually("the question giving up", || gave_up(&v.hearing)).await;
        // The card decides: Skip, and nothing ran, before or after.
        assert_eq!(clicks(&desktop), 0, "a voice failure is not an answer");
        v.cards.answer(id, Decision::Skip);
        assert!(running.await.unwrap().is_ok());
        assert_eq!(clicks(&desktop), 0, "the card's Skip decided");
    }
}

#[tokio::test]
async fn a_stop_by_voice_under_both_stops_the_turn_and_the_card() {
    let v = voiced(BOTH, ScriptedHearing::answers(["stop"]), 2);
    let (mut a, _, desktop) = agent(
        &[CLICK, CLICK2, DONE],
        v.confirmer.clone(),
        ConfirmPolicy::Every,
    );
    let running = tokio::spawn(async move { turn(&mut a, "send it").await });
    let (id, _) = next_card(&v).await;
    assert!(dismissed(&v, id).await);
    assert!(running.await.unwrap().is_err());
    assert_eq!(clicks(&desktop), 0);
    assert_eq!(v.stops(), 1);
}

#[tokio::test]
async fn two_assistants_asking_at_once_take_turns_and_one_yes_answers_one() {
    for by in [ApproveBy::Voice, BOTH] {
        let v = voiced(by, ScriptedHearing::held([]), 2);
        let ask = |json: &'static str| {
            let c = v.confirmer.clone();
            tokio::spawn(async move {
                let step = action(json);
                c.confirm_step(Ask::new(1, &step, None, None)).await
            })
        };
        let first = ask(CLICK);
        eventually("the first question listening", || {
            v.hearing.listening() == 1
        })
        .await;
        let second = ask(CLICK2);
        tokio::task::yield_now().await;
        let said = v.hearing.said();
        assert_eq!(said.len(), 1, "the second waits its turn: {said:?}");
        v.hearing.release(Heard::Said("yes".into()));
        assert_eq!(first.await.unwrap(), Decision::Run, "{by:?}");
        eventually("the second question listening", || {
            v.hearing.listening() == 1
        })
        .await;
        assert_eq!(
            v.hearing.said().len(),
            2,
            "asked after the first was answered"
        );
        v.hearing.release(Heard::Said("no".into()));
        assert_eq!(second.await.unwrap(), Decision::Skip, "{by:?}");
        assert_eq!(
            v.hearing.most_listening(),
            1,
            "never two questions listening to the same microphone"
        );
    }
}

#[tokio::test]
async fn under_both_a_question_waiting_its_turn_can_be_answered_on_its_card() {
    let v = voiced(BOTH, ScriptedHearing::held([]), 2);
    let c = v.confirmer.clone();
    let first = tokio::spawn(async move {
        let step = action(CLICK);
        c.confirm_step(Ask::new(1, &step, None, None)).await
    });
    let (first_id, _) = next_card(&v).await;
    eventually("the first question listening", || {
        v.hearing.listening() == 1
    })
    .await;
    let c = v.confirmer.clone();
    let second = tokio::spawn(async move {
        let step = action(CLICK2);
        c.confirm_step(Ask::new(2, &step, None, None)).await
    });
    let (second_id, _) = next_card(&v).await;
    v.cards.answer(second_id, Decision::Run);
    assert_eq!(second.await.unwrap(), Decision::Run);
    assert_eq!(
        v.hearing.said().len(),
        1,
        "the second was never asked aloud"
    );
    v.cards.answer(first_id, Decision::Skip);
    assert_eq!(first.await.unwrap(), Decision::Skip);
}

#[tokio::test]
async fn a_hidden_app_is_shown_only_on_a_clear_spoken_yes() {
    for (answers, shown) in [
        (vec!["yes"], true),
        (vec!["yes, show it"], true),
        (vec!["no"], false),
        (vec![], false),
        (vec!["yeah right?"], false),
        (vec!["the cat", "blue", "green"], false),
    ] {
        let v = voiced(
            ApproveBy::Voice,
            ScriptedHearing::answers(answers.clone()),
            2,
        );
        assert_eq!(v.confirmer.reveal(0, "Signal").await, shown, "{answers:?}");
        assert_eq!(v.hearing.said()[0], question::reveal_question("Signal"));
        let events = v.events();
        assert!(
            !events.iter().any(|e| matches!(e, UiEvent::HandOff { .. })),
            "no card under voice: {events:?}"
        );
    }
}

#[tokio::test]
async fn a_spoken_reveal_under_both_takes_its_card_down() {
    let v = voiced(BOTH, ScriptedHearing::answers(["yes"]), 2);
    let c = v.confirmer.clone();
    let asking = tokio::spawn(async move { c.reveal(0, "Signal").await });
    let (id, card) = next_card(&v).await;
    assert!(matches!(card, UiEvent::HandOff { .. }), "{card:?}");
    assert!(dismissed(&v, id).await);
    assert!(asking.await.unwrap());
}

#[tokio::test]
async fn the_card_can_still_reveal_under_both() {
    let v = voiced(BOTH, ScriptedHearing::held([]), 2);
    let c = v.confirmer.clone();
    let asking = tokio::spawn(async move { c.reveal(0, "Signal").await });
    let (id, _) = next_card(&v).await;
    v.cards.answer(id, Decision::Run);
    assert!(asking.await.unwrap());
    eventually("listening withdrawn", || v.hearing.listening() == 0).await;
}

#[tokio::test]
async fn background_steps_still_wait_on_their_card_and_are_not_asked_here() {
    for by in [ApproveBy::Voice, BOTH] {
        let v = voiced(by, ScriptedHearing::answers(["yes"]), 2);
        let c = v.confirmer.clone();
        let asking = tokio::spawn(async move {
            let step = action(BUY);
            c.review_step(Ask::new(BACKGROUND_BASE, &step, None, Some("buys")))
                .await
        });
        let (id, card) = next_card(&v).await;
        assert!(
            matches!(card, UiEvent::Review { worker, seconds: 0, .. } if worker == BACKGROUND_BASE),
            "{card:?}"
        );
        assert!(
            v.hearing.said().is_empty(),
            "the session interceptor answers it"
        );
        assert_eq!(v.cards.only_background_review(), Some(id));
        v.cards.answer(id, Decision::Skip);
        assert_eq!(asking.await.unwrap(), Decision::Skip);
    }
}
