//! What the pill shows after a Stop (`UiEvent::Stopped`): its whole resting
//! state, told again each time, and nothing the stopped turns still send.
//! Reported 2026-12-23: "it just kept showing what it had".

mod common;

use cc_assistant::overlay::{Bridge, apply};
use cc_assistant::{OverlayCaps, UiEvent, VoiceState};
use cc_core::workers::BACKGROUND_BASE;
use common::pill::FakePill;
use common::shown::{at_work, confirm, finished, review, started};

const ALL: OverlayCaps = OverlayCaps {
    cards: true,
    marks: true,
    privacy: true,
};
const STOPPED: UiEvent = UiEvent::Stopped(VoiceState::Armed);

struct Rig {
    bridge: Bridge,
    pill: FakePill,
}

impl Rig {
    fn new() -> Self {
        Self {
            bridge: Bridge::new(ALL),
            pill: FakePill::default(),
        }
    }
    async fn see(&mut self, events: impl IntoIterator<Item = UiEvent>) {
        for e in events {
            for call in self.bridge.map(&e) {
                apply(&self.pill, call).await.unwrap();
            }
        }
    }
    /// The foreground rests: no words, marks or cards of it.
    fn rests(&self) {
        let s = self.pill.shown();
        assert_eq!(s.state, "armed", "{s:?}");
        assert_eq!((s.user.as_str(), s.assistant.as_str()), ("", ""), "{s:?}");
        assert_eq!(s.marks, 0, "{s:?}");
        assert!(s.cards.values().all(|(_, stays)| *stays), "{s:?}");
    }
}

#[tokio::test]
async fn a_stop_clears_everything_of_the_turn() {
    let mut r = Rig::new();
    r.see([UiEvent::UserSaid("open my email".into()), started(0)])
        .await;
    r.see(at_work(0)).await;
    r.see([confirm(1, 0), review(2, 0), STOPPED]).await;
    r.rests();
    assert!(r.pill.cards().is_empty());
}

/// The events of a turn being stopped come a moment later, by another way.
#[tokio::test]
async fn nothing_the_stopped_turns_still_send_is_shown() {
    let mut r = Rig::new();
    r.see([started(0), started(1), STOPPED]).await;
    for worker in [0, 1] {
        r.see(at_work(worker)).await;
        r.rests();
        assert_eq!(r.pill.shown().line, "", "no status of it either");
    }
    r.see([finished(0), finished(1)]).await;
    r.rests();
    // The next request shows as ever, and rests as it ends.
    r.see([started(0)]).await;
    assert_eq!(r.pill.state(), "thinking");
    r.see(at_work(0)).await;
    assert_eq!(r.pill.shown().assistant, "It is sunny.");
    r.see([finished(0)]).await;
    assert_eq!(r.pill.state(), "armed");
}

/// Its card was on its way as he pressed Stop: it never goes up.
#[tokio::test]
async fn a_card_of_a_stopped_turn_never_goes_up() {
    let mut r = Rig::new();
    r.see([started(0), STOPPED, confirm(3, 0), review(4, 0)])
        .await;
    assert!(r.pill.cards().is_empty());
    r.see([finished(0), started(0), confirm(5, 0)]).await;
    assert_eq!(r.pill.cards(), [5], "the next request's does");
}

/// Stop, and at once a new request, before the stopped one has ended.
#[tokio::test]
async fn a_request_right_after_a_stop_is_shown() {
    let mut r = Rig::new();
    r.see([started(0), STOPPED, UiEvent::Voice(VoiceState::Listening)])
        .await;
    assert_eq!(r.pill.state(), "listening");
    r.see([finished(0), started(0)]).await;
    assert_eq!(r.pill.state(), "thinking");
}

#[tokio::test]
async fn background_work_shows_the_truth_after_a_stop() {
    let mut r = Rig::new();
    r.see([
        UiEvent::Background(1),
        UiEvent::BackgroundWaiting(true),
        review(7, BACKGROUND_BASE),
        started(0),
        confirm(8, 0),
        STOPPED,
    ])
    .await;
    r.rests();
    assert_eq!(r.pill.cards(), [7], "its question waits on");
    let words = "1 background task needs you".to_string();
    assert_eq!(r.pill.shown().background, (1, words));
}

/// A Stop at rest puts right whatever is stale on the screen.
#[tokio::test]
async fn a_second_stop_repairs_a_stale_pill() {
    let mut r = Rig::new();
    r.see([UiEvent::Voice(VoiceState::Armed), STOPPED]).await;
    {
        let mut s = r.pill.0.lock().unwrap();
        s.state = "thinking".into();
        s.marks = 3;
        s.assistant = "It is".into();
        s.background = (1, "1 background task".into());
        s.cards.insert(4, ("Send it".into(), false));
    }
    r.see([STOPPED]).await;
    r.rests();
    assert_eq!(r.pill.shown().background, (0, String::new()));
}

#[tokio::test]
async fn it_rests_as_the_voice_does() {
    let mut r = Rig::new();
    r.see([started(0), UiEvent::Stopped(VoiceState::Idle)])
        .await;
    assert_eq!(r.pill.state(), "idle", "no wake word is set up");
}
