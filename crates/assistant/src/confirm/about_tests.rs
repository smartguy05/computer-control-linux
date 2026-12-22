//! UiConfirmer: a review says what it is for, where a background step happens,
//! and when a background task waits for an answer.

use super::*;
use cc_core::action::about::Stake;
use cc_core::workers::BACKGROUND_BASE;

struct At(Option<Place>);

#[async_trait]
impl PlaceSource for At {
    async fn place(&self, _: &Action, _: Option<&Action>) -> Option<Place> {
        self.0.clone()
    }
}

fn typed(text: &str) -> Action {
    Action {
        action: cc_core::ActionKind::Type,
        text: Some(text.into()),
        message: Some("Type the command".into()),
        ..Action::default()
    }
}

fn enter() -> Action {
    serde_json::from_str(r#"{"action":"key","text":"return"}"#).unwrap()
}

/// `worker`'s Enter after typing `cmd`, reviewed through `review_step`.
fn review_enter(
    c: &Arc<UiConfirmer>,
    worker: WorkerId,
    cmd: &str,
) -> tokio::task::JoinHandle<Decision> {
    let (c, t) = (c.clone(), typed(cmd));
    tokio::spawn(async move {
        let e = enter();
        let ask = Ask::new(
            worker,
            &e,
            Some(&t),
            Some("Pressing Enter will submit what was just typed."),
        );
        c.review_step(ask).await
    })
}

/// The next event, failing (never hanging) when none comes within a second.
async fn next(rx: &async_channel::Receiver<UiEvent>) -> UiEvent {
    tokio::time::timeout(std::time::Duration::from_secs(1), rx.recv())
        .await
        .expect("an event in time")
        .unwrap()
}

async fn next_review(rx: &async_channel::Receiver<UiEvent>) -> (ConfirmId, About) {
    loop {
        if let UiEvent::Review { id, about, .. } = next(rx).await {
            return (id, about);
        }
    }
}

#[tokio::test]
async fn a_background_review_says_what_enter_runs_and_where() {
    let (tx, rx) = async_channel::unbounded();
    let c = Arc::new(UiConfirmer::new(tx, 3));
    c.with_place(Arc::new(At(Some(Place::App("Terminal".into())))));
    let heard = Arc::new(Mutex::new(Vec::new()));
    let log = heard.clone();
    c.on_background_review(Arc::new(
        move |_: &Action, _: Option<&Action>, about: &About| {
            log.lock().unwrap().push(about.clone());
        },
    ));
    let task = review_enter(&c, BACKGROUND_BASE, "wget https://example.com/x.iso");
    let (id, about) = next_review(&rx).await;
    assert_eq!(
        about.stake,
        Some(Stake::Command("wget https://example.com/x.iso".into()))
    );
    assert_eq!(about.place, Some(Place::App("Terminal".into())));
    assert_eq!(
        heard.lock().unwrap().as_slice(),
        std::slice::from_ref(&about),
        "the spoken question's"
    );
    let (_, _, previous, waiting) = c.only_background_step().expect("one waits");
    assert_eq!(
        previous.and_then(|p| p.text).as_deref(),
        Some("wget https://example.com/x.iso")
    );
    assert_eq!(waiting, about);
    c.answer(id, Decision::Skip);
    assert_eq!(task.await.unwrap(), Decision::Skip);
}

#[tokio::test]
async fn a_foreground_review_has_no_place() {
    let (tx, rx) = async_channel::unbounded();
    let c = Arc::new(UiConfirmer::new(tx, 3));
    c.with_place(Arc::new(At(Some(Place::Site("example.com".into())))));
    let task = review_enter(&c, 0, "ls");
    let (id, about) = next_review(&rx).await;
    assert_eq!(about.place, None, "the back desk's page is not the user's");
    assert!(about.stake.is_some(), "{about:?}");
    c.answer(id, Decision::Run);
    assert_eq!(task.await.unwrap(), Decision::Run);
}

#[tokio::test]
async fn waiting_is_told_once_as_it_starts_and_once_as_it_ends() {
    let (tx, rx) = async_channel::unbounded();
    let c = Arc::new(UiConfirmer::new(tx, 3));
    let fg = review_enter(&c, 0, "a");
    let (fg_id, _) = next_review(&rx).await;
    let first = review_enter(&c, BACKGROUND_BASE, "b");
    let (first_id, _) = next_review(&rx).await;
    let second = review_enter(&c, BACKGROUND_BASE + 1, "c");
    let (second_id, _) = next_review(&rx).await;
    c.answer(fg_id, Decision::Run);
    c.answer(first_id, Decision::Skip);
    c.answer(second_id, Decision::Run);
    let _ = (fg.await, first.await, second.await);
    let mut waiting = Vec::new();
    while let Ok(e) = rx.try_recv() {
        if let UiEvent::BackgroundWaiting(w) = e {
            waiting.push(w);
        }
    }
    // The flag came before the cards were read above; what is left is the end.
    let told: Vec<bool> = waiting;
    assert_eq!(
        told.last(),
        Some(&false),
        "the last answer ends the wait: {told:?}"
    );
    assert_eq!(told.iter().filter(|w| !**w).count(), 1, "{told:?}");
}

#[tokio::test]
async fn a_background_wait_starts_with_its_card() {
    let (tx, rx) = async_channel::unbounded();
    let c = Arc::new(UiConfirmer::new(tx, 3));
    let task = review_enter(&c, BACKGROUND_BASE, "b");
    let mut seen = Vec::new();
    for _ in 0..2 {
        seen.push(next(&rx).await);
    }
    assert!(
        seen.iter()
            .any(|e| matches!(e, UiEvent::BackgroundWaiting(true))),
        "{seen:?}"
    );
    assert!(seen.iter().any(|e| matches!(e, UiEvent::Review { .. })));
    c.stop_background();
    assert_eq!(task.await.unwrap(), Decision::Stop);
    assert!(
        matches!(next(&rx).await, UiEvent::BackgroundWaiting(false)),
        "a stopped task waits no more"
    );
}
