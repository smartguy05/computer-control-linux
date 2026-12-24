//! UiConfirmer: cards, background reviews, Stop and the shared questions.

use super::*;
use cc_core::workers::BACKGROUND_BASE;
use std::sync::Mutex;

async fn review(
    c: &std::sync::Arc<UiConfirmer>,
    worker: WorkerId,
) -> tokio::task::JoinHandle<Decision> {
    let c = c.clone();
    tokio::spawn(async move {
        c.review(worker, &Action::done("Send"), "sends a message")
            .await
    })
}

/// The next card, past the background-waiting flags (`UiEvent::BackgroundWaiting`).
async fn card(rx: &async_channel::Receiver<UiEvent>) -> UiEvent {
    loop {
        match rx.recv().await.unwrap() {
            UiEvent::BackgroundWaiting(_) => {}
            e => return e,
        }
    }
}

#[tokio::test]
async fn background_reviews_wait_and_survive_stop() {
    let (tx, rx) = async_channel::unbounded();
    let c = std::sync::Arc::new(UiConfirmer::new(tx, 3));
    let bg = review(&c, BACKGROUND_BASE).await;
    let fg = review(&c, 0).await;
    let mut seconds = Vec::new();
    for _ in 0..2 {
        if let UiEvent::Review {
            worker, seconds: s, ..
        } = card(&rx).await
        {
            seconds.push((worker, s));
        }
    }
    seconds.sort();
    assert_eq!(seconds, [(0, 3), (BACKGROUND_BASE, 0)]);
    c.stop_all();
    assert_eq!(fg.await.unwrap(), Decision::Stop);
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    assert!(
        !bg.is_finished(),
        "Stop must not answer the background task"
    );
    c.stop_background();
    assert_eq!(bg.await.unwrap(), Decision::Stop);
}

#[tokio::test]
async fn without_a_countdown_no_review_runs_on_its_own() {
    let (tx, rx) = async_channel::unbounded();
    let c = std::sync::Arc::new(UiConfirmer::without_countdown(tx));
    let fg = review(&c, 0).await;
    match rx.recv().await.unwrap() {
        UiEvent::Review { id, seconds, .. } => {
            assert_eq!(seconds, 0, "it waits for a button");
            c.answer(id, Decision::Skip);
        }
        other => panic!("expected a review card: {other:?}"),
    }
    assert_eq!(fg.await.unwrap(), Decision::Skip);
}

#[tokio::test]
async fn a_hidden_app_is_shown_only_on_allow_once() {
    for (answer, shown) in [
        (Decision::Run, true),
        (Decision::Skip, false),
        (Decision::Stop, false),
    ] {
        let (tx, rx) = async_channel::unbounded();
        let c = Arc::new(UiConfirmer::new(tx, 3));
        let asking = {
            let c = c.clone();
            tokio::spawn(async move { c.reveal(0, "Signal").await })
        };
        let UiEvent::HandOff {
            id, title, buttons, ..
        } = rx.recv().await.unwrap()
        else {
            panic!("expected a card");
        };
        assert_eq!(title, "Signal is hidden");
        assert_eq!(buttons, REVEAL_BUTTONS);
        c.answer(id, answer);
        assert_eq!(asking.await.unwrap(), shown, "{answer:?}");
        assert!(matches!(rx.recv().await.unwrap(), UiEvent::DismissCard(i) if i == id));
    }
}

#[tokio::test]
async fn background_reviews_are_announced_and_answerable_by_id() {
    let (tx, rx) = async_channel::unbounded();
    let c = Arc::new(UiConfirmer::new(tx, 3));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = asked.clone();
    c.on_background_review(Arc::new(
        move |a: &Action, _: Option<&Action>, _: &About, _: &crate::voice::Hush| {
            log.lock().unwrap().push(review_question(a));
        },
    ));
    let fg = review(&c, 0).await;
    let _ = rx.recv().await;
    // A foreground review is neither announced nor answerable by voice.
    assert!(asked.lock().unwrap().is_empty());
    assert_eq!(c.only_background_review(), None);
    let bg = review(&c, BACKGROUND_BASE).await;
    let _ = rx.recv().await;
    assert_eq!(asked.lock().unwrap().len(), 1);
    let id = c.only_background_review().expect("one background review");
    c.answer(id, Decision::Run);
    assert_eq!(bg.await.unwrap(), Decision::Run);
    assert_eq!(c.only_background_review(), None);
    c.stop_all();
    let _ = fg.await;
}

#[tokio::test]
async fn with_two_background_reviews_waiting_neither_is_the_only_one() {
    use cc_core::workers::SCHEDULED_BASE;
    let (tx, rx) = async_channel::unbounded();
    let c = Arc::new(UiConfirmer::new(tx, 3));
    let first = review(&c, BACKGROUND_BASE).await;
    let first_id = match card(&rx).await {
        UiEvent::Review { id, .. } => id,
        _ => unreachable!(),
    };
    let second = review(&c, SCHEDULED_BASE).await;
    let second_id = match card(&rx).await {
        UiEvent::Review { id, .. } => id,
        _ => unreachable!(),
    };
    assert_eq!(
        c.only_background_review(),
        None,
        "a \"yes\" could mean either"
    );
    c.answer(first_id, Decision::Skip);
    assert_eq!(first.await.unwrap(), Decision::Skip);
    assert_eq!(c.only_background_review(), Some(second_id));
    c.stop_background();
    assert_eq!(second.await.unwrap(), Decision::Stop);
}

#[tokio::test]
async fn a_shown_card_returns_at_once_and_is_answered_by_id() {
    let (tx, rx) = async_channel::unbounded();
    let c = UiConfirmer::new(tx, 3);
    let card = c.show_confirm(0, &Action::done("Click Send"), None).await;
    let UiEvent::Confirm { id, worker: 0, .. } = rx.recv().await.unwrap() else {
        panic!("expected the confirm card");
    };
    assert_eq!(id, card.id);
    c.answer(id, Decision::Run);
    assert_eq!(card.answer().await, Decision::Run);
}

#[tokio::test]
async fn a_shown_review_can_wait_without_a_countdown() {
    let (tx, rx) = async_channel::unbounded();
    let c = UiConfirmer::new(tx, 3);
    let card = c
        .show_review(0, &Action::done("Pay"), None, "pays money", 0)
        .await;
    match rx.recv().await.unwrap() {
        UiEvent::Review {
            id,
            seconds,
            reason,
            ..
        } => {
            assert_eq!((id, seconds, reason.as_str()), (card.id, 0, "pays money"));
        }
        other => panic!("expected a review card: {other:?}"),
    }
    c.answer(card.id, Decision::Skip);
    assert_eq!(card.answer().await, Decision::Skip);
}

#[tokio::test]
async fn a_withdrawn_card_is_taken_down_and_its_buttons_do_nothing() {
    let (tx, rx) = async_channel::unbounded();
    let c = UiConfirmer::new(tx, 3);
    let card = c.show_reveal(0, "Signal").await;
    assert!(matches!(rx.recv().await.unwrap(), UiEvent::HandOff { id, .. } if id == card.id));
    let id = card.id;
    c.withdraw(id).await;
    assert!(matches!(rx.recv().await.unwrap(), UiEvent::DismissCard(i) if i == id));
    c.answer(id, Decision::Run);
    assert_eq!(
        card.answer().await,
        Decision::Stop,
        "withdrawn, not answered"
    );
    c.stop_all();
    assert!(rx.try_recv().is_err(), "nothing else is sent");
}

#[test]
fn questions_prefer_the_models_words() {
    let mut a = Action::done("Click Submit.");
    assert_eq!(
        review_question(&a),
        "Your background task is ready to go on: Click Submit. Should I go ahead?"
    );
    a.say = Some("The form is filled in. Want me to send it?".into());
    assert_eq!(
        review_question(&a),
        "The form is filled in. Want me to send it?"
    );
    assert!(review_question(&Action::default()).contains("Should I go ahead?"));
}

#[test]
fn background_questions_come_from_the_shared_builder() {
    let mut a = Action::done("Click Submit.");
    assert_eq!(
        review_question(&a),
        cc_core::session::question::background_question(&a)
    );
    a.say = Some("Want me to send it?".into());
    assert_eq!(
        review_question(&a),
        cc_core::session::question::background_question(&a)
    );
}

/// The turn was stopped, or its question ended another way: the card goes with
/// the one who asked, and never waits for an answer nobody reads.
#[tokio::test]
async fn a_question_nobody_waits_for_takes_its_card_down() {
    let (tx, rx) = async_channel::unbounded();
    let c = Arc::new(UiConfirmer::new(tx, 3));
    let hidden = {
        let c = c.clone();
        tokio::spawn(async move { c.reveal(0, "Signal").await })
    };
    let UiEvent::HandOff { id, .. } = rx.recv().await.unwrap() else {
        panic!("expected a card");
    };
    assert!(c.foreground_waiting());
    hidden.abort();
    let _ = hidden.await;
    assert!(!c.foreground_waiting());
    assert!(matches!(rx.recv().await.unwrap(), UiEvent::DismissCard(i) if i == id));

    let step = review(&c, BACKGROUND_BASE).await;
    let UiEvent::Review { id, .. } = card(&rx).await else {
        panic!("expected a card");
    };
    step.abort();
    let _ = step.await;
    assert!(!c.background_waiting());
    assert!(matches!(rx.recv().await.unwrap(), UiEvent::DismissCard(i) if i == id));
    assert!(matches!(
        rx.recv().await.unwrap(),
        UiEvent::BackgroundWaiting(false)
    ));
    assert!(rx.try_recv().is_err());
}
