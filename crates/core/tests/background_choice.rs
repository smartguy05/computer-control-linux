//! Tasks the assistant chose the back desk for by itself: only where there is
//! one, and "no, do it here" brings that task, and no other, to his screen.

use cc_core::AgentEvent;
use cc_core::action::risk::Consent;
use cc_core::config::ConfirmPolicy;
use cc_core::event::WorkerId;
use cc_core::session::{Agent, AgentSettings, AutoConfirm, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::traits::{Desktop, Tool, ToolOutput};
use cc_core::workers::{
    AgentFactory, Asked, BACKGROUND_TOOL, Coordinator, HANDED_BASE, Where, is_background,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc::{self, UnboundedReceiver};

const FIND: &str = "find and download the latest FreeBSD ISO";
const DONE: &str = r#"{"action":"done","message":"Here it is."}"#;
const START: &str =
    r#"{"action":"tool","name":"background","args":{"request":"Download the FreeBSD ISO"}}"#;

/// Notes what the turn that calls it knows of his words.
#[derive(Clone, Default)]
struct Noted(Arc<Mutex<Vec<Asked>>>);

#[async_trait::async_trait]
impl Tool for Noted {
    fn name(&self) -> &'static str {
        BACKGROUND_TOOL
    }
    fn usage(&self) -> &'static str {
        ""
    }
    async fn run(&self, _: serde_json::Value) -> cc_core::Result<ToolOutput> {
        unreachable!("run_for is used")
    }
    async fn run_for(&self, _: serde_json::Value, asked: &Asked) -> cc_core::Result<ToolOutput> {
        self.0.lock().unwrap().push(asked.clone());
        Ok(ToolOutput::default())
    }
}

/// Agents that take `delay` over each of `replies`.
fn factory(replies: &'static [&'static str], delay: u64, tool: Noted) -> AgentFactory {
    Arc::new(move || Agent {
        model: Arc::new(
            MockModel::new(replies.iter().copied()).delayed(Duration::from_millis(delay)),
        ),
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![Arc::new(tool.clone())]),
        confirmer: Arc::new(AutoConfirm),
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm: ConfirmPolicy::Never,
            max_steps: 4,
            ..AgentSettings::default()
        },
        history: Default::default(),
        context: None,
        privacy: None,
    })
}

/// A coordinator whose background tasks take a while, and what the foreground's
/// `background` tool was told.
fn desk() -> (Coordinator, UnboundedReceiver<AgentEvent>, Noted) {
    let (tx, rx) = mpsc::unbounded_channel();
    let noted = Noted::default();
    let coord = Coordinator::with_background(
        factory(&[START, DONE], 0, noted.clone()),
        Some(factory(&[DONE], 300, Noted::default())),
        tx,
    );
    (coord, rx, noted)
}

async fn until(rx: &mut UnboundedReceiver<AgentEvent>, last: AgentEvent) -> Vec<AgentEvent> {
    let mut seen = Vec::new();
    loop {
        let e = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .unwrap_or_else(|_| panic!("no {last:?} after {seen:?}"))
            .expect("channel open");
        seen.push(e);
        if seen.last() == Some(&last) {
            return seen;
        }
    }
}

fn prompts(events: &[AgentEvent], of: WorkerId) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Started { worker, prompt } if *worker == of => Some(prompt.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_chosen_task_runs_on_the_back_desk_or_not_at_all() {
    let (coord, mut rx, _) = desk();
    let handed = coord.start_chosen(FIND, Consent::FILE).expect("started");
    assert_eq!(handed.worker, HANDED_BASE);
    assert!(is_background(handed.worker) && !handed.waits);
    let worker = handed.worker;
    let events = until(&mut rx, AgentEvent::Finished { worker }).await;
    assert_eq!(prompts(&events, worker), [FIND]);
    // Without a back desk it would take his screen: nothing starts.
    let (tx, mut rx) = mpsc::unbounded_channel();
    let without = Coordinator::new(factory(&[DONE], 0, Noted::default()), tx);
    assert_eq!(without.start_chosen(FIND, Consent::FILE), None);
    assert_eq!(without.active_extras(), 0);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(rx.try_recv().is_err(), "nothing ran");
}

#[tokio::test]
async fn do_it_here_moves_the_task_to_his_screen() {
    for said in [
        "no, do it here",
        "No, do it on my screen please.",
        "do it here",
        "on my screen",
        "not in the background",
    ] {
        let (coord, mut rx, noted) = desk();
        let worker = coord.start_chosen(FIND, Consent::FILE).unwrap().worker;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(coord.bring_here(said, false), "{said}");
        let events = until(&mut rx, AgentEvent::Finished { worker: 0 }).await;
        let moved = prompts(&events, 0);
        assert_eq!(moved.len(), 1, "{said}: one new turn");
        assert!(moved[0].contains(FIND), "{said}: {moved:?}");
        // The task ended without a result, and nothing waits behind it.
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, AgentEvent::Reply { worker: w, .. } if *w == worker))
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(coord.background_pending(), 0, "{said}");
        // His words now say where, and still ask for the download.
        let asked = noted.0.lock().unwrap().clone();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].place(), Where::Here, "{said}");
        assert!(asked[0].wants_download(), "{said}");
    }
}

#[tokio::test]
async fn other_words_move_nothing() {
    let (coord, mut rx, _) = desk();
    assert!(!coord.bring_here("do it here", false), "no task");
    let worker = coord.start_chosen(FIND, Consent::FILE).unwrap().worker;
    for said in [
        "",
        "no",
        "yes",
        "show me",
        "what's on my screen",
        "put the new folder here",
        "do it here tomorrow",
        "stop the background task",
    ] {
        assert!(!coord.bring_here(said, false), "{said}");
    }
    let events = until(&mut rx, AgentEvent::Finished { worker }).await;
    assert!(prompts(&events, 0).is_empty());
    assert!(events.contains(&AgentEvent::Reply {
        worker,
        text: "Here it is.".into()
    }));
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!coord.bring_here("do it here", false), "it has ended");
}

/// The one that waits its turn is moved; the one he asked for goes on.
#[tokio::test]
async fn only_the_chosen_task_is_cancelled() {
    let (coord, mut rx, _) = desk();
    let his = coord.submit("in the background, find a flight");
    let chosen = coord.start_chosen(FIND, Consent::FILE).unwrap();
    assert!(chosen.waits);
    assert!(coord.bring_here("no, do it here", false));
    let events = until(&mut rx, AgentEvent::Finished { worker: his }).await;
    assert!(events.contains(&AgentEvent::Reply {
        worker: his,
        text: "Here it is.".into()
    }));
    tokio::time::sleep(Duration::from_millis(400)).await;
    let mut later = events;
    while let Ok(e) = rx.try_recv() {
        later.push(e);
    }
    assert!(prompts(&later, chosen.worker).is_empty(), "never started");
    assert_eq!(prompts(&later, 0).len(), 1);
    assert_eq!(coord.background_pending(), 0);
}

/// Agents of `desk`, but the foreground answers `replies`.
fn desk_with(replies: &'static [&'static str]) -> (Coordinator, UnboundedReceiver<AgentEvent>) {
    let (tx, rx) = mpsc::unbounded_channel();
    let coord = Coordinator::with_background(
        factory(replies, 0, Noted::default()),
        Some(factory(&[DONE], 600, Noted::default())),
        tx,
    );
    (coord, rx)
}

async fn running(coord: &Coordinator) -> WorkerId {
    let worker = coord.start_chosen(FIND, Consent::FILE).unwrap().worker;
    tokio::time::sleep(Duration::from_millis(50)).await;
    worker
}

/// "Here" after something newer is an answer to that, not to the old line.
#[tokio::test]
async fn words_said_to_something_newer_leave_the_task_alone() {
    const ASKS: &str =
        r#"{"action":"done","message":"Should I put the chart on your screen or in a file?"}"#;
    let (coord, mut rx) = desk_with(&[ASKS, DONE]);
    running(&coord).await;
    coord.submit("draw a chart");
    until(&mut rx, AgentEvent::Finished { worker: 0 }).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    for asking in [false, true] {
        assert!(!coord.bring_here("on my screen", asking), "{asking}");
        assert!(!coord.call_off("no", asking), "{asking}");
        assert!(!coord.stop_chosen(asking), "{asking}");
    }
    assert!(coord.has_chosen());
    // An answer that asks nothing: only the task's own question is newer.
    coord.submit("in a file");
    until(&mut rx, AgentEvent::Finished { worker: 0 }).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(!coord.bring_here("here", false));
    assert!(coord.bring_here("here", true));
}

/// "Do it here" steers the request the assistant is at work on.
#[tokio::test]
async fn words_said_while_it_works_steer_that() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let slow = Noted::default();
    let coord = Coordinator::with_background(
        factory(&[DONE], 400, slow.clone()),
        Some(factory(&[DONE], 600, slow)),
        tx,
    );
    running(&coord).await;
    coord.submit("open the calculator");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!coord.bring_here("do it here", false));
    assert!(!coord.bring_here("do it here", true));
    assert!(coord.has_chosen());
}

/// He asked for something else, which is not begun yet (one thread: it cannot
/// be): what he says now is about that, not about the step that asks.
#[tokio::test]
async fn a_request_that_waits_its_turn_is_work_too() {
    let (coord, _rx) = desk_with(&[DONE]);
    running(&coord).await;
    coord.submit("what is two plus two");
    assert!(!coord.bring_here("do it here", true));
    assert!(!coord.stop_chosen(true));
    assert!(coord.has_chosen());
}

#[tokio::test]
async fn a_plain_no_calls_the_task_off() {
    for said in ["no, cancel that", "never mind", "stop"] {
        let (coord, mut rx) = desk_with(&[DONE]);
        let told = Arc::new(Mutex::new(0));
        let t = told.clone();
        coord.on_withdrawn(Arc::new(move || *t.lock().unwrap() += 1));
        let worker = running(&coord).await;
        assert!(!coord.call_off("find the bus stop", false));
        assert!(coord.call_off(said, false), "{said}");
        let events = until(&mut rx, AgentEvent::Finished { worker }).await;
        assert!(prompts(&events, 0).is_empty(), "nothing runs instead");
        assert_eq!(*told.lock().unwrap(), 1);
        assert!(coord.was_withdrawn(worker), "its windows are to be closed");
        assert!(!coord.was_withdrawn(worker), "said once");
        assert!(!coord.has_chosen());
    }
    // A spoken stop over the line itself.
    let (coord, _rx) = desk_with(&[DONE]);
    let worker = running(&coord).await;
    coord.stop_foreground();
    assert!(coord.was_withdrawn(worker));
}

/// The back desk could not start: the request runs on his screen, once.
#[tokio::test]
async fn a_task_that_could_not_run_is_done_here() {
    let (coord, mut rx, noted) = desk();
    let worker = coord.start_chosen(FIND, Consent::FILE).unwrap().worker;
    assert!(!coord.redo_here(worker + 1), "another task");
    assert!(coord.redo_here(worker));
    assert!(!coord.redo_here(worker));
    let events = until(&mut rx, AgentEvent::Finished { worker: 0 }).await;
    assert_eq!(prompts(&events, 0), [FIND]);
    assert!(events.contains(&AgentEvent::Carried { worker: 0 }));
    assert!(noted.0.lock().unwrap()[0].wants_download());
}

/// Told how it ended, he is not told that it still runs, and "never mind" is
/// not about it any more, though the queue has not let go of it yet.
#[tokio::test]
async fn a_task_he_heard_the_end_of_does_not_run_on() {
    let (coord, _rx, _) = desk();
    let worker = coord.start_chosen(FIND, Consent::FILE).unwrap().worker;
    assert!(coord.has_chosen());
    coord.told_end(worker);
    assert!(!coord.has_chosen() && !coord.tell_of_chosen());
    assert!(!coord.call_off("never mind", false));
}

/// A Stop leaves a task running that he has moved on from: should the back
/// desk fail it, it does not come to his screen by itself after that Stop.
#[tokio::test]
async fn after_a_stop_nothing_comes_to_his_screen() {
    let (coord, _rx, _) = desk();
    let worker = coord.start_chosen(FIND, Consent::FILE).unwrap().worker;
    coord.cancel_all();
    assert!(coord.has_chosen(), "it goes on");
    assert!(!coord.redo_here(worker));
    // One begun since does.
    let next = coord.start_chosen(FIND, Consent::FILE).unwrap().worker;
    assert!(coord.redo_here(next));
}

/// Nothing more is said of what he called off or stopped; the rest is told.
#[tokio::test]
async fn what_he_called_off_is_known() {
    let (coord, _rx, _) = desk();
    let his = coord.submit("in the background, find a flight");
    let chosen = coord.start_chosen(FIND, Consent::FILE).unwrap().worker;
    assert!(coord.call_off("never mind", false));
    assert!(coord.was_called_off(chosen) && !coord.was_called_off(his));
    let scheduled = coord.submit_scheduled("water", Consent::NONE).unwrap();
    coord.cancel_background();
    assert!(coord.was_called_off(his) && coord.was_called_off(scheduled));
    let later = coord.start_chosen(FIND, Consent::FILE).unwrap().worker;
    assert!(!coord.was_called_off(later) && !coord.was_called_off(0));
}
