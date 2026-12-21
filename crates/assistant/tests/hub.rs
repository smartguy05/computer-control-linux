//! The background hub opens "show me" on the user's own screen through the
//! `AppLauncher`, and without overlay cards hands off through a [`Notifier`].

use async_trait::async_trait;
use cc_assistant::{BackDeskLife, BackHost, Hub, Notifier, PeekFrame, PeekSource, UiEvent};
use cc_core::action::Button;
use cc_core::testing::{BackCall, LaunchCall, MockBackDesk, MockLauncher};
use cc_tools::handoff::HandOff;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct IdleLife;

#[async_trait]
impl BackDeskLife for IdleLife {
    async fn reap_leftovers(&self) {}
    fn watch_idle(&self) {}
    async fn stop(&self) {}
}

struct NoPeek;

#[async_trait]
impl PeekSource for NoPeek {
    fn size(&self) -> (u32, u32) {
        (1280, 800)
    }
    async fn frame(&self) -> cc_core::Result<Option<PeekFrame>> {
        Ok(None)
    }
    async fn move_pixels(&self, _x: f64, _y: f64) -> cc_core::Result<()> {
        Ok(())
    }
    async fn button(&self, _button: Button, _pressed: bool) -> cc_core::Result<()> {
        Ok(())
    }
    async fn wheel(&self, _steps: i32) -> cc_core::Result<()> {
        Ok(())
    }
    async fn keysym(&self, _keysym: u32, _pressed: bool) -> cc_core::Result<()> {
        Ok(())
    }
}

/// Records what it was asked to show and answers with `choice`.
struct FakeNotifier {
    choice: Option<String>,
    shown: Mutex<Vec<(String, Vec<String>)>>,
}

#[async_trait]
impl Notifier for FakeNotifier {
    async fn notify(&self, title: &str, _summary: &str, buttons: &[String]) -> Option<String> {
        self.shown
            .lock()
            .unwrap()
            .push((title.to_string(), buttons.to_vec()));
        self.choice.clone()
    }
}

fn flights() -> HandOff {
    HandOff {
        title: "Flights".into(),
        summary: "Cheapest is $212.".into(),
        url: Some("https://example.com/flights".into()),
        ..HandOff::default()
    }
}

async fn handoff_id(ui: &async_channel::Receiver<UiEvent>) -> u64 {
    match tokio::time::timeout(Duration::from_secs(5), ui.recv()).await {
        Ok(Ok(UiEvent::HandOff { id, title, .. })) => {
            assert_eq!(title, "Done: Flights");
            id
        }
        other => panic!("expected a hand-off card, got {other:?}"),
    }
}

async fn until(what: &str, done: impl Fn() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(tokio::time::Instant::now() < deadline, "timed out: {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn show_me_opens_the_page_on_the_users_screen() {
    let out = tempfile::tempdir().unwrap();
    let launcher = Arc::new(MockLauncher::default());
    let desk = Arc::new(MockBackDesk::default());
    let back = BackHost {
        desk: desk.clone(),
        life: Arc::new(IdleLife),
        peek: Arc::new(NoPeek),
    };
    let (ui_tx, ui_rx) = async_channel::unbounded();
    let hub = Hub::new(
        back,
        launcher.clone(),
        None,
        ui_tx,
        out.path().to_path_buf(),
        true,
    );
    (hub.sink())(flights());
    let id = handoff_id(&ui_rx).await;
    hub.card(id, "show").await;
    assert_eq!(
        launcher.calls(),
        [
            LaunchCall::FocusNext,
            LaunchCall::Open(PathBuf::from("https://example.com/flights"))
        ],
        "raise what opens next, then open the page with the default app"
    );
    assert!(desk.calls().contains(&BackCall::ReleaseTask));
}

#[tokio::test]
async fn without_cards_a_hand_off_becomes_a_notification() {
    let out = tempfile::tempdir().unwrap();
    let desk = Arc::new(MockBackDesk::default());
    let back = BackHost {
        desk: desk.clone(),
        life: Arc::new(IdleLife),
        peek: Arc::new(NoPeek),
    };
    let notifier = Arc::new(FakeNotifier {
        choice: Some("dismiss".into()),
        shown: Mutex::new(vec![]),
    });
    let (ui_tx, ui_rx) = async_channel::unbounded();
    let hub = Hub::new(
        back,
        Arc::new(MockLauncher::default()),
        Some(notifier.clone()),
        ui_tx,
        out.path().to_path_buf(),
        false,
    );
    (hub.sink())(flights());
    handoff_id(&ui_rx).await;
    until("the notification", || {
        !notifier.shown.lock().unwrap().is_empty()
    })
    .await;
    let (title, buttons) = notifier.shown.lock().unwrap()[0].clone();
    assert_eq!(title, "Done: Flights");
    assert!(buttons.iter().any(|b| b.starts_with("show=")));
    // Its answer is a card button: "dismiss" lets the back desk close the task.
    until("the dismissal", || {
        desk.calls().contains(&BackCall::ReleaseTask)
    })
    .await;
}
