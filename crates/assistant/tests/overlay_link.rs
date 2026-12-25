//! `overlay::forward_linked`: an overlay that is not there at the start, goes
//! and comes back (the lock screen turns GNOME's extensions off) shows the
//! whole present state each time. Reported 2026-12-23: started while the screen
//! was locked, the pill never came.

mod common;

use cc_assistant::overlay::forward_linked;
use cc_assistant::{OverlayCaps, OverlayLink, UiEvent, VoiceState};
use cc_core::workers::BACKGROUND_BASE;
use common::approve::eventually;
use common::pill::FakePill;
use common::shown::{at_work, confirm, finished, review, started};
use std::sync::Arc;
use std::time::Duration;

const ALL: OverlayCaps = OverlayCaps {
    cards: true,
    marks: true,
    privacy: true,
};

struct Rig {
    link: OverlayLink,
    events: async_channel::Sender<UiEvent>,
    panel: async_channel::Receiver<UiEvent>,
    task: tokio::task::JoinHandle<()>,
}

fn rig() -> Rig {
    rig_where(false)
}

/// `expected`: the overlay is installed, so one may come.
fn rig_where(expected: bool) -> Rig {
    let link = OverlayLink::default();
    let (events, rx) = async_channel::unbounded();
    let (panel_tx, panel) = async_channel::unbounded();
    let task = tokio::spawn(forward_linked(link.clone(), rx, panel_tx, expected));
    Rig {
        link,
        events,
        panel,
        task,
    }
}

impl Rig {
    async fn see(&self, events: impl IntoIterator<Item = UiEvent>) {
        for e in events {
            self.events.send(e).await.expect("it still forwards");
        }
        let taken = || self.events.is_empty();
        eventually("the events forwarded", taken).await;
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    fn connect(&self) -> Arc<FakePill> {
        let pill = Arc::new(FakePill::default());
        self.link.connect(pill.clone(), ALL);
        pill
    }
    /// The panel's reviews and confirmations since last asked: id, countdown.
    fn asked(&self) -> Vec<(u64, u32)> {
        let card = |e| match e {
            UiEvent::Review { id, seconds, .. } => Some((id, seconds)),
            UiEvent::Confirm { id, .. } => Some((id, 0)),
            _ => None,
        };
        self.panel().into_iter().filter_map(card).collect()
    }
    fn panel(&self) -> Vec<UiEvent> {
        std::iter::from_fn(|| self.panel.try_recv().ok()).collect()
    }
}

/// With no event after it: he unlocks the screen, and the pill is there.
#[tokio::test]
async fn an_overlay_that_comes_later_shows_the_present_state() {
    let r = rig();
    r.see([
        UiEvent::Privacy("[1]".into()),
        UiEvent::Voice(VoiceState::Armed),
        UiEvent::Background(1),
    ])
    .await;
    assert_eq!(r.panel().len(), 3, "without one the panel gets everything");
    let pill = r.connect();
    eventually("the pill", || pill.state() == "armed").await;
    eventually("the rest", || pill.shown().privacy == "[1]").await;
    let words = "1 background task".to_string();
    assert_eq!(pill.shown().background, (1, words));
}

#[tokio::test]
async fn it_shows_the_cards_that_still_wait_and_no_other() {
    let r = rig();
    let first = r.connect();
    let hand_off = |id| UiEvent::HandOff {
        id,
        title: "Done: Flights".into(),
        summary: String::new(),
        buttons: vec!["show=Show me".into()],
    };
    r.see([
        UiEvent::Background(1),
        started(0),
        review(1, BACKGROUND_BASE),
        confirm(2, 0),
        confirm(3, 0),
        hand_off(1 << 40),
        hand_off((1 << 40) + 1),
        // Answered.
        UiEvent::DismissCard(2),
        UiEvent::DismissCard(1 << 40),
    ])
    .await;
    assert_eq!(first.cards(), [1, 3, (1 << 40) + 1]);
    r.link.disconnect();
    let again = r.connect();
    eventually("the cards", || again.cards() == [1, 3, (1 << 40) + 1]).await;
    assert_eq!(again.state(), "thinking");
    // A turn's end takes its cards with it.
    r.see([finished(0)]).await;
    let third = r.connect();
    eventually("the cards left", || third.cards() == [1, (1 << 40) + 1]).await;
}

#[tokio::test]
async fn what_happens_while_it_is_away_is_shown_when_it_is_back() {
    let r = rig();
    let first = r.connect();
    r.see([UiEvent::Voice(VoiceState::Armed), started(0)]).await;
    assert_eq!(first.state(), "thinking");
    r.link.disconnect();
    r.panel();
    r.see(at_work(0)).await;
    r.see([confirm(5, 0)]).await;
    assert_eq!(
        first.state(),
        "thinking",
        "nothing is sent to one that went"
    );
    let asked = |e: &UiEvent| matches!(e, UiEvent::Confirm { id: 5, .. });
    assert!(r.panel().iter().any(asked), "meanwhile the panel asks");
    let again = r.connect();
    eventually("the card", || again.cards() == [5]).await;
    r.see([finished(0)]).await;
    assert_eq!(again.state(), "armed");
    // With an overlay the panel no longer asks.
    r.see([confirm(6, 0)]).await;
    assert!(
        !r.panel()
            .iter()
            .any(|e| matches!(e, UiEvent::Confirm { .. }))
    );
}

/// The overlay went, most likely with the lock screen: nobody may be looking at
/// the panel, so no step there runs by itself. Without any overlay the panel
/// counts down as ever.
#[tokio::test]
async fn a_review_counts_down_nowhere_while_the_overlay_is_away() {
    let r = rig();
    r.see([review(1, 0)]).await;
    assert_eq!(r.asked(), [(1, 5)], "none is installed");
    let _pill = r.connect();
    r.see([]).await;
    r.link.disconnect();
    r.see([review(2, 0)]).await;
    assert_eq!(r.asked(), [(2, 0)], "it waits for him");
}

/// Started on the lock screen: the overlay is installed and has not come yet.
#[tokio::test]
async fn a_review_counts_down_nowhere_before_an_installed_overlay_came() {
    let r = rig_where(true);
    r.see([review(1, 0)]).await;
    assert_eq!(r.asked(), [(1, 0)]);
}

/// He locks the screen with a step waiting and comes back an hour later: it
/// asks again, and never runs by itself seconds after he unlocks.
#[tokio::test]
async fn a_review_that_outlived_its_overlay_waits_for_him() {
    let r = rig();
    let first = r.connect();
    r.see([started(0), review(1, 0)]).await;
    assert_eq!(first.shown().counting[&1], 5, "he is there");
    r.link.disconnect();
    r.see([review(2, 0)]).await;
    let again = r.connect();
    eventually("the cards", || again.cards() == [1, 2]).await;
    assert!(again.shown().counting.is_empty(), "{:?}", again.shown());
}

/// The panel asks what the overlay asked as it went (the extension was turned
/// off or crashed), each once.
#[tokio::test]
async fn the_cards_of_an_overlay_that_went_are_the_panels() {
    let r = rig();
    let _pill = r.connect();
    r.see([
        started(0),
        confirm(1, 0),
        confirm(2, 0),
        review(3, 0),
        review(4, BACKGROUND_BASE),
        UiEvent::DismissCard(2),
    ])
    .await;
    assert_eq!(r.asked(), [], "the overlay asks");
    r.link.disconnect();
    r.see([]).await;
    assert_eq!(r.asked(), [(1, 0), (3, 0), (4, 0)]);
    // It came and went again: the panel still has them.
    let _pill = r.connect();
    r.see([confirm(5, 0)]).await;
    r.link.disconnect();
    r.see([]).await;
    assert_eq!(r.asked(), [(5, 0)]);
}

#[tokio::test]
async fn it_ends_with_the_events() {
    let r = rig();
    r.events.close();
    tokio::time::timeout(Duration::from_secs(1), r.task)
        .await
        .expect("it ends")
        .unwrap();
    assert!(r.panel.is_closed());
}
