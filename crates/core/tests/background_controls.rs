//! What he says about the background task the assistant chose is caught in
//! code, keeps the download he asked for, and the assistant he talks to can list
//! and stop tasks without touching the app's own controls (the owner's report,
//! 2026-12-24).

use cc_core::action::risk::Consent;
use cc_core::config::ConfirmPolicy;
use cc_core::event::WorkerId;
use cc_core::session::{Agent, AgentSettings, Confirmer, Decision, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::traits::Desktop;
use cc_core::workers::{AgentFactory, BackgroundDoor, BackgroundTask, Coordinator};
use cc_core::{Action, AgentEvent};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc::{self, UnboundedReceiver};

/// His two sentences, as speech to text wrote them.
const HIS: &str = "download the free BSD ISO";
const HERE: &str = "Actually do that here instead of the background.";

const IMAGES: &str = r#"{"action":"click","x":0.02,"y":0.3,"message":"Check the latest FreeBSD 15.2 installer images."}"#;
const DOWNLOADS: &str = r#"{"action":"click","x":0.3,"y":0.9,"message":"Open the FreeBSD 15.2 installer downloads for 64-bit Intel and AMD computers."}"#;
const ISO: &str = r#"{"action":"click","x":0.1,"y":0.4,"message":"Download the standard FreeBSD 15.2 AMD64 installer ISO in Chrome."}"#;
const DONE: &str = r#"{"action":"done","message":"It is downloading."}"#;

/// The steps that were held, with who took them.
#[derive(Clone, Default)]
struct Held(Arc<Mutex<Vec<(WorkerId, String)>>>);

#[async_trait::async_trait]
impl Confirmer for Held {
    async fn confirm(&self, worker: WorkerId, action: &Action) -> Decision {
        let step = action.message.clone().unwrap_or_default();
        self.0.lock().unwrap().push((worker, step));
        Decision::Skip
    }
}

fn factory(replies: &'static [&'static str], delay: u64, held: &Held) -> AgentFactory {
    let held = held.clone();
    Arc::new(move || Agent {
        model: Arc::new(
            MockModel::new(replies.iter().copied()).delayed(Duration::from_millis(delay)),
        ),
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![]),
        confirmer: Arc::new(held.clone()),
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm: ConfirmPolicy::Risky,
            pace: cc_core::Pace::Responsive,
            max_steps: 6,
            ..AgentSettings::default()
        },
        history: Default::default(),
        context: None,
        privacy: None,
    })
}

struct Desk {
    coord: Coordinator,
    events: UnboundedReceiver<AgentEvent>,
    held: Held,
}

/// `front` answers for the assistant he talks to, `back`, after `delay` ms
/// each, for the back desk.
fn desk(front: &'static [&'static str], back: &'static [&'static str], delay: u64) -> Desk {
    let held = Held::default();
    let (tx, events) = mpsc::unbounded_channel();
    let coord = Coordinator::with_background(
        factory(front, 0, &held),
        Some(factory(back, delay, &held)),
        tx,
    );
    Desk {
        coord,
        events,
        held,
    }
}

impl Desk {
    async fn finished(&mut self, worker: WorkerId) -> Vec<AgentEvent> {
        let mut seen = Vec::new();
        loop {
            let e = tokio::time::timeout(Duration::from_secs(5), self.events.recv())
                .await
                .unwrap_or_else(|_| panic!("{worker} never finished: {seen:?}"))
                .expect("channel open");
            seen.push(e);
            if seen.last() == Some(&AgentEvent::Finished { worker }) {
                return seen;
            }
        }
    }

    fn chosen(&self) -> WorkerId {
        self.coord.start_chosen(HIS, Consent::FILE).unwrap().worker
    }

    fn held(&self) -> Vec<(WorkerId, String)> {
        self.held.0.lock().unwrap().clone()
    }
}

/// The background task on his own words: no step of his log is held there.
#[tokio::test]
async fn his_download_in_the_background_asks_nothing() {
    let mut d = desk(&[DONE], &[IMAGES, DOWNLOADS, ISO, DONE], 0);
    let worker = d.chosen();
    d.finished(worker).await;
    assert_eq!(d.held(), []);
}

/// His exact two sentences: the task comes to his screen with its consent.
#[tokio::test]
async fn brought_here_the_download_he_asked_for_is_not_asked_about() {
    let mut d = desk(&[DOWNLOADS, ISO, DONE], &[DONE], 500);
    d.chosen();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(d.coord.bring_here(HERE, false), "his sentence is caught");
    let events = d.finished(0).await;
    assert!(events.contains(&AgentEvent::Carried { worker: 0 }));
    assert_eq!(d.held(), []);
}

/// The same with a stop before it, or a browser.
#[tokio::test]
async fn brought_here_after_a_stop_it_keeps_its_consent() {
    for said in [
        "Stop, do it here.",
        "Cancel that download and do it here instead.",
        "Stop doing that in the background and do it here.",
        "Actually do that here in Chrome instead of the back ground.",
    ] {
        let mut d = desk(&[ISO, DONE], &[DONE], 500);
        d.chosen();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(d.coord.would_take(said, false), "{said}");
        assert!(d.coord.bring_here(said, false), "{said}");
        d.finished(0).await;
        assert_eq!(d.held(), [], "{said}");
    }
}

/// With several tasks a stop that names one is for the assistant and its tool:
/// no new background task, and no stop of the turn on his screen.
#[tokio::test]
async fn a_stop_of_one_of_several_is_no_new_task() {
    const FLIGHT: &str = "find a flight to Denver";
    let d = desk(&[DONE], &[DONE], 500);
    d.coord.start_chosen(FLIGHT, Consent::NONE).unwrap();
    d.chosen();
    d.coord.submit("open my email");
    tokio::time::sleep(Duration::from_millis(50)).await;
    let said = "cancel the flight search in the background";
    assert!(!d.coord.stops_background(said));
    assert!(d.coord.names_background_stop(said) && !d.coord.stops_foreground(said));
    d.coord.submit(said);
    assert_eq!(d.coord.background_tasks().len(), 2, "no third one");
}

/// Without such a task the same words are a request like any other.
#[tokio::test]
async fn without_a_chosen_task_they_are_a_request() {
    let d = desk(&[DONE], &[DONE], 300);
    for said in [HERE, "do that here", "stop that download", "cancel that"] {
        assert!(!d.coord.bring_here(said, false), "{said}");
        assert!(!d.coord.call_off(said, false), "{said}");
        assert!(!d.coord.would_take(said, false), "{said}");
    }
}

/// Recognising does nothing; it only spares the checks.
#[tokio::test]
async fn control_phrases_are_recognised_before_they_are_acted_on() {
    let d = desk(&[DONE], &[DONE], 500);
    d.chosen();
    tokio::time::sleep(Duration::from_millis(50)).await;
    for said in [HERE, "stop that download", "never mind", "No."] {
        assert!(d.coord.would_take(said, false), "{said}");
    }
    for said in [
        "yes",
        "stop the music",
        "did you stop that?",
        "open my email",
    ] {
        assert!(!d.coord.would_take(said, false), "{said}");
    }
    assert!(d.coord.has_chosen(), "nothing was done");
    assert!(d.coord.bring_here(HERE, false));
}

/// "Do you mean FreeBSD?" / "yes": an answer, with nothing to wait for.
#[tokio::test]
async fn a_plain_answer_to_the_assistants_question_is_recognised() {
    const ASKS: &str = r#"{"action":"done","message":"Do you mean FreeBSD?"}"#;
    let mut d = desk(&[ASKS, DONE], &[DONE], 0);
    assert!(!d.coord.would_take("yes", false), "nothing was asked");
    d.coord.submit("find the BSD ISO");
    d.finished(0).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    for said in ["yes", "Yes please.", "no"] {
        assert!(d.coord.would_take(said, false), "{said}");
    }
    for said in ["yes, and email it to", "what's the weather"] {
        assert!(!d.coord.would_take(said, false), "{said}");
    }
}

#[tokio::test]
async fn the_tasks_are_listed_in_the_order_they_run() {
    let d = desk(&[DONE], &[DONE], 300);
    assert_eq!(d.coord.background_tasks(), []);
    let first = d.coord.submit("in the background, find a flight");
    let second = d.chosen();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let task = |worker, request: &str, waits| BackgroundTask {
        worker,
        request: request.into(),
        waits,
    };
    assert_eq!(
        d.coord.background_tasks(),
        [task(first, "find a flight", false), task(second, HIS, true)]
    );
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!(d.coord.background_tasks(), [], "both have ended");
}

/// The one named ends without a word, running or waiting; the other goes on.
#[tokio::test]
async fn one_task_is_stopped_and_no_other() {
    for stop_first in [true, false] {
        let mut d = desk(&[DONE], &[DONE], 200);
        let first = d.coord.submit("in the background, find a flight");
        let second = d.chosen();
        tokio::time::sleep(Duration::from_millis(50)).await;
        let (stopped, other) = match stop_first {
            true => (first, second),
            false => (second, first),
        };
        assert!(!d.coord.stop_background_task(second + 50), "no such task");
        assert!(d.coord.stop_background_task(stopped));
        assert!(!d.coord.stop_background_task(stopped), "it is gone");
        assert!(d.coord.was_called_off(stopped) && !d.coord.was_called_off(other));
        let events = d.finished(other).await;
        let replied = |w| {
            let of = |e: &AgentEvent| matches!(e, AgentEvent::Reply { worker, .. } if *worker == w);
            events.iter().any(of)
        };
        assert!(replied(other) && !replied(stopped), "{events:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(d.coord.background_pending(), 0);
    }
}

#[test]
fn the_door_lists_and_stops_once_connected() {
    let door = BackgroundDoor::default();
    assert!(door.tasks().is_empty() && !door.stop_task(7));
    assert!(!door.sees_tasks(), "not connected");
    let task = BackgroundTask {
        worker: 7,
        request: HIS.into(),
        waits: false,
    };
    let listed = task.clone();
    door.connect_tasks(
        Arc::new(move || vec![listed.clone()]),
        Arc::new(|worker| worker == 7),
    );
    assert!(door.sees_tasks());
    assert_eq!(door.clone().tasks(), [task]);
    assert!(door.stop_task(7) && !door.stop_task(8));
}

/// "That download" is the ISO, not the newer flight search: neither is ended
/// in code, and the tool can end the one he means.
#[tokio::test]
async fn a_stop_that_names_an_older_task_leaves_the_newest_alone() {
    let d = desk(&[DONE], &[DONE], 500);
    d.chosen();
    d.coord
        .start_chosen("find a flight to Denver", Consent::NONE)
        .unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!d.coord.would_take("stop that download", false));
    assert!(!d.coord.call_off("stop that download", false));
    assert!(!d.coord.stops_background("stop the background download"));
    assert_eq!(d.coord.background_tasks().len(), 2, "both go on");
    assert!(d.coord.stops_background("stop all the background tasks"));
    assert!(d.coord.call_off("cancel the flight search", false));
    let left = d.coord.background_tasks();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].request, HIS);
    assert!(d.coord.stops_background("stop the background download"));
}
