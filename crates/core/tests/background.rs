//! The coordinator's background queue (tasks on the back desk).

use cc_core::action::risk::Consent;
use cc_core::config::ConfirmPolicy;
use cc_core::event::WorkerId;
use cc_core::session::{Agent, AgentSettings, Confirmer, Decision, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::traits::Desktop;
use cc_core::workers::{
    AgentFactory, BACKGROUND_BASE, Coordinator, SCHEDULED_BASE, is_background, is_scheduled,
};
use cc_core::{Action, AgentEvent};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

/// Approves every step after a short wait, so a task stays busy for a while.
struct Slow;

#[async_trait::async_trait]
impl Confirmer for Slow {
    async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
        tokio::time::sleep(Duration::from_millis(150)).await;
        Decision::Run
    }
}

fn factory(replies: &'static [&'static str]) -> AgentFactory {
    Arc::new(move || Agent {
        model: Arc::new(MockModel::new(replies.iter().copied())),
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![]),
        confirmer: Arc::new(Slow),
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm: ConfirmPolicy::Every,
            max_steps: 4,
            ..AgentSettings::default()
        },
        history: Default::default(),
        context: None,
        privacy: None,
    })
}

const CLICK_THEN_DONE: &[&str] = &[
    r#"{"action":"click","x":0.5,"y":0.5}"#,
    r#"{"action":"done","message":"found it"}"#,
];

async fn until_finished(rx: &mut mpsc::UnboundedReceiver<AgentEvent>, n: usize) -> Vec<AgentEvent> {
    let mut events = Vec::new();
    let mut finished = 0;
    while finished < n {
        let e = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .expect("timed out")
            .expect("channel open");
        if matches!(e, AgentEvent::Finished { .. }) {
            finished += 1;
        }
        events.push(e);
    }
    events
}

#[tokio::test]
async fn background_tasks_run_one_at_a_time_on_their_own_agents() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::with_background(
        factory(&[r#"{"action":"done","message":"hi"}"#]),
        Some(factory(CLICK_THEN_DONE)),
        tx,
    );
    let a = coord.submit("in the background, find a flight");
    let b = coord.submit("meanwhile check the weather");
    assert!(is_background(a) && is_background(b) && a != b);
    assert!(a >= BACKGROUND_BASE);
    assert_eq!(coord.background_pending(), 2);
    assert_eq!(coord.submit("what time is it"), 0);
    let events = until_finished(&mut rx, 3).await;
    // Background tasks never overlap: each finishes before the next starts.
    let bg: Vec<String> = events
        .iter()
        .filter(|e| is_background(e.worker()))
        .filter_map(|e| match e {
            AgentEvent::Started { worker, .. } => Some(format!("start {worker}")),
            AgentEvent::Finished { worker } => Some(format!("end {worker}")),
            _ => None,
        })
        .collect();
    assert_eq!(
        bg,
        [
            format!("start {a}"),
            format!("end {a}"),
            format!("start {b}"),
            format!("end {b}")
        ]
    );
    // Each task got a fresh agent: both replies are the first task's answer.
    let replies = events
        .iter()
        .filter(|e| matches!(e, AgentEvent::Reply { text, worker } if text == "found it" && is_background(*worker)))
        .count();
    assert_eq!(replies, 2);
    assert_eq!(coord.background_pending(), 0);
}

#[tokio::test]
async fn stopping_the_foreground_leaves_background_tasks_alone() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::with_background(
        factory(&[r#"{"action":"done","message":"hi"}"#]),
        Some(factory(CLICK_THEN_DONE)),
        tx,
    );
    let id = coord.submit("in the background, find a flight");
    tokio::time::sleep(Duration::from_millis(30)).await;
    coord.cancel_all();
    let events = until_finished(&mut rx, 1).await;
    assert!(events.contains(&AgentEvent::Reply {
        worker: id,
        text: "found it".into()
    }));
}

#[tokio::test]
async fn cancel_background_stops_the_task_and_drops_the_queue() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::with_background(
        factory(&[r#"{"action":"done","message":"hi"}"#]),
        Some(factory(CLICK_THEN_DONE)),
        tx,
    );
    let a = coord.submit("in the background, one");
    let b = coord.submit("in the background, two");
    tokio::time::sleep(Duration::from_millis(30)).await;
    coord.cancel_background();
    let events = until_finished(&mut rx, 1).await;
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::Error { worker, .. } if *worker == a))
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(rx.try_recv().is_err(), "the queued task must not start");
    assert_eq!(coord.background_pending(), 0);
    let _ = b;
}

/// A task's question reaches the assistant he talks to, unless he stopped
/// the background work or everything since.
#[tokio::test]
async fn a_stop_drops_the_question_a_task_ended_with() {
    type Stop = fn(&Coordinator);
    let stops: [(Stop, bool); 3] = [
        (|_| {}, true),
        (Coordinator::cancel_background, false),
        (Coordinator::cancel_all, false),
    ];
    for (stop, told) in stops {
        let model = Arc::new(MockModel::new([r#"{"action":"done","message":"hi"}"#]));
        let front = model.clone();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let coord = Coordinator::with_background(
            Arc::new(move || Agent {
                model: front.clone(),
                ..factory(&[])()
            }),
            Some(factory(&[
                r#"{"action":"done","message":"Do you want more results?"}"#,
            ])),
            tx,
        );
        coord.submit("in the background, find reviews");
        until_finished(&mut rx, 1).await;
        while coord.background_pending() > 0 {
            tokio::task::yield_now().await;
        }
        stop(&coord);
        coord.submit("yes");
        until_finished(&mut rx, 1).await;
        let history = model.requests.lock().unwrap()[0].history.len();
        assert_eq!(history, if told { 2 } else { 0 });
    }
}

#[tokio::test]
async fn without_a_back_desk_background_requests_use_extra_assistants() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(&[r#"{"action":"done","message":"hi"}"#]), tx);
    let id = coord.submit("meanwhile draw a clock");
    assert!(id > 0 && !is_background(id));
    until_finished(&mut rx, 1).await;
}

#[tokio::test]
async fn the_interceptor_sees_requests_first() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::with_background(
        factory(&[r#"{"action":"done","message":"hi"}"#]),
        Some(factory(CLICK_THEN_DONE)),
        tx,
    );
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let s = seen.clone();
    coord.set_interceptor(Arc::new(move |text: &str| {
        s.lock().unwrap().push(text.to_string());
        text.eq_ignore_ascii_case("show me")
    }));
    assert_eq!(coord.try_submit(" Show me "), None);
    assert_eq!(coord.try_submit("what time is it"), Some(0));
    until_finished(&mut rx, 1).await;
    assert_eq!(*seen.lock().unwrap(), ["Show me", "what time is it"]);
}

#[tokio::test]
async fn scheduled_tasks_share_the_queue_under_their_own_ids() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let c = Coordinator::with_background(
        factory(CLICK_THEN_DONE),
        Some(factory(CLICK_THEN_DONE)),
        tx.clone(),
    );
    let asked = c.submit("in the background, find a page");
    let scheduled = c
        .submit_scheduled("summarize the news", Consent::default())
        .unwrap();
    assert_eq!((asked, scheduled), (BACKGROUND_BASE, SCHEDULED_BASE));
    assert!(is_scheduled(scheduled) && is_background(scheduled));
    assert!(!is_scheduled(asked));
    assert_eq!(c.background_pending(), 2);
    let events = until_finished(&mut rx, 2).await;
    assert!(events.iter().any(|e| matches!(
        e,
        AgentEvent::Started { worker, prompt }
            if *worker == scheduled && prompt == "summarize the news"
    )));
    let without = Coordinator::new(factory(CLICK_THEN_DONE), tx);
    assert!(without.submit_scheduled("x", Consent::default()).is_none());
}

#[tokio::test]
async fn a_task_handed_over_by_a_turn_runs_where_his_own_do() {
    use cc_core::workers::{HANDED_BASE, HANDED_EXTRA_BASE, is_model_worded};
    let done = || factory(&[r#"{"action":"done","message":"hi"}"#]);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::with_background(done(), Some(factory(CLICK_THEN_DONE)), tx);
    let his = coord.submit("in the background, find a flight");
    let first = coord
        .start_background("Find a hotel", Consent::default())
        .unwrap();
    assert_eq!(first.worker, HANDED_BASE);
    assert!(first.waits, "his own task still runs");
    assert!(is_background(first.worker) && !is_scheduled(first.worker));
    // Its words are the model's, his own task's are his.
    assert!(is_model_worded(first.worker) && !is_model_worded(his) && !is_model_worded(0));
    until_finished(&mut rx, 2).await;
    // Without a back desk: beside him, as many as there is room for.
    let (tx, _rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(CLICK_THEN_DONE), tx);
    let one = coord
        .start_background("Find a hotel", Consent::default())
        .unwrap();
    assert_eq!(one.worker, HANDED_EXTRA_BASE);
    assert!(is_model_worded(one.worker) && !is_background(one.worker));
    assert!(
        coord
            .start_background("Find a car", Consent::default())
            .is_some()
    );
    assert_eq!(
        coord.start_background("Find a boat", Consent::default()),
        None,
        "no room"
    );
}
