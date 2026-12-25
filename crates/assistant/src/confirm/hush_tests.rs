//! An answered background question falls silent at once, whatever answered it
//! (B2, the owner: "after clicking approve it still continued to read the
//! long command"): the question's `Hush` is silenced on every route.

use super::*;
use crate::voice::Hush;
use cc_core::workers::BACKGROUND_BASE;
use std::sync::Mutex;

fn enter() -> Action {
    serde_json::from_str(r#"{"action":"key","text":"return"}"#).unwrap()
}

/// A confirmer whose background questions hand their hush to the test.
fn confirmer() -> (
    Arc<UiConfirmer>,
    async_channel::Receiver<UiEvent>,
    Arc<Mutex<Vec<Hush>>>,
) {
    let (tx, rx) = async_channel::unbounded();
    let c = Arc::new(UiConfirmer::new(tx, 3));
    let hushes = Arc::new(Mutex::new(Vec::new()));
    let log = hushes.clone();
    c.on_background_review(Arc::new(
        move |_: &Action, _: Option<&Action>, _: &About, hush: &Hush| {
            log.lock().unwrap().push(hush.clone());
        },
    ));
    (c, rx, hushes)
}

fn ask(c: &Arc<UiConfirmer>, worker: WorkerId) -> tokio::task::JoinHandle<Decision> {
    let c = c.clone();
    tokio::spawn(async move {
        let e = enter();
        c.review_step(Ask::new(worker, &e, None, Some("held")))
            .await
    })
}

/// The id of the next card.
async fn card(rx: &async_channel::Receiver<UiEvent>) -> ConfirmId {
    loop {
        let e = tokio::time::timeout(std::time::Duration::from_secs(1), rx.recv())
            .await
            .expect("a card in time")
            .unwrap();
        if let UiEvent::Review { id, .. } = e {
            return id;
        }
    }
}

fn only(hushes: &Mutex<Vec<Hush>>) -> Hush {
    let h = hushes.lock().unwrap();
    assert_eq!(h.len(), 1, "one question asked");
    h[0].clone()
}

#[tokio::test]
async fn every_answer_silences_the_question() {
    for decision in [Decision::Run, Decision::Skip, Decision::Stop] {
        let (c, rx, hushes) = confirmer();
        let task = ask(&c, BACKGROUND_BASE);
        let id = card(&rx).await;
        let hush = only(&hushes);
        assert!(!hush.is_silenced(), "open while it waits");
        assert!(
            c.background_hush(id).is_some_and(|h| !h.is_silenced()),
            "its repeats are asked with the same hush"
        );
        c.answer(id, decision);
        assert!(hush.is_silenced(), "{decision:?} answers at once");
        assert_eq!(task.await.unwrap(), decision);
        assert!(c.background_hush(id).is_none());
    }
}

#[tokio::test]
async fn stopping_the_task_or_withdrawing_the_card_silences_it() {
    let (c, rx, hushes) = confirmer();
    let task = ask(&c, BACKGROUND_BASE);
    card(&rx).await;
    let hush = only(&hushes);
    // The Stop key stops foreground questions only: this one goes on.
    c.stop_all();
    assert!(!hush.is_silenced());
    c.stop_background();
    assert!(hush.is_silenced());
    assert_eq!(task.await.unwrap(), Decision::Stop);

    let (c, rx, hushes) = confirmer();
    let task = ask(&c, BACKGROUND_BASE);
    let id = card(&rx).await;
    c.withdraw(id).await;
    assert!(only(&hushes).is_silenced());
    let _ = task.await;
}

#[tokio::test]
async fn a_task_that_goes_away_silences_its_question() {
    let (c, rx, hushes) = confirmer();
    let task = ask(&c, BACKGROUND_BASE);
    card(&rx).await;
    let hush = only(&hushes);
    task.abort();
    let _ = task.await;
    assert!(
        hush.is_silenced(),
        "superseded or stopped: not one more word"
    );
}

#[tokio::test]
async fn another_questions_answer_leaves_this_one_open() {
    let (c, rx, hushes) = confirmer();
    let first = ask(&c, BACKGROUND_BASE);
    let a = card(&rx).await;
    let second = ask(&c, BACKGROUND_BASE + 1);
    let b = card(&rx).await;
    let both = hushes.lock().unwrap().clone();
    c.answer(a, Decision::Run);
    assert!(both[0].is_silenced());
    assert!(!both[1].is_silenced(), "only the answered one");
    c.answer(b, Decision::Skip);
    assert!(both[1].is_silenced());
    let _ = (first.await, second.await);
}
