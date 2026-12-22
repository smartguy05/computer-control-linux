//! `Coordinator::restart_foreground`, the voice's carry-on: he went on talking
//! after his command was sent, so the turn started for it stops and the
//! joined words run as a new turn, never as a steering note for the turn
//! being stopped.

use cc_core::AgentEvent;
use cc_core::session::{Agent, AutoConfirm, ToolBox};
use cc_core::testing::MockModel;
use cc_core::workers::{AgentFactory, Coordinator};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

/// Every agent answers once after `delay_ms`, so a turn stays busy meanwhile.
fn factory(delay_ms: u64) -> AgentFactory {
    Arc::new(move || Agent {
        model: Arc::new(
            MockModel::new([r#"{"action":"done","message":"done"}"#])
                .delayed(Duration::from_millis(delay_ms)),
        ),
        desktop: None,
        tools: ToolBox::new(Vec::new()),
        confirmer: Arc::new(AutoConfirm),
        settings: Default::default(),
        history: Default::default(),
        context: None,
        privacy: None,
    })
}

/// Every event of the primary assistant until `n` turns finished (5 s at most).
async fn events_until_finished(
    rx: &mut mpsc::UnboundedReceiver<AgentEvent>,
    n: usize,
) -> Vec<AgentEvent> {
    let mut seen = Vec::new();
    let mut finished = 0;
    while finished < n {
        let e = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .expect("an event")
            .expect("channel open");
        if matches!(e, AgentEvent::Finished { worker: 0 }) {
            finished += 1;
        }
        seen.push(e);
    }
    seen
}

fn prompts(events: &[AgentEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Started { worker: 0, prompt } => Some(prompt.clone()),
            _ => None,
        })
        .collect()
}

fn replies(events: &[AgentEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, AgentEvent::Reply { worker: 0, .. }))
        .count()
}

#[tokio::test]
async fn the_running_turn_stops_and_the_joined_words_run_as_a_new_turn() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(400), tx);
    assert!(coord.submit_foreground("open my email"));
    // The first turn is waiting for its model.
    tokio::time::sleep(Duration::from_millis(100)).await;
    coord.restart_foreground("open my email from Bob");
    let events = events_until_finished(&mut rx, 2).await;
    assert_eq!(
        prompts(&events),
        ["open my email", "open my email from Bob"],
        "a new turn, not a note: {events:?}"
    );
    // Only the joined request is answered: the stopped turn says nothing.
    assert_eq!(replies(&events), 1, "{events:?}");
}

#[tokio::test]
async fn the_joined_words_are_not_read_as_a_stop() {
    // "…and stop at the bank" must run, not stop: it is not routed again.
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(400), tx);
    assert!(coord.submit_foreground("find a route home"));
    tokio::time::sleep(Duration::from_millis(100)).await;
    coord.restart_foreground("stop");
    let events = events_until_finished(&mut rx, 2).await;
    assert_eq!(prompts(&events), ["find a route home", "stop"]);
}

#[tokio::test]
async fn with_nothing_running_it_is_a_plain_new_turn() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(0), tx);
    coord.restart_foreground("open my email from Bob");
    let events = events_until_finished(&mut rx, 1).await;
    assert_eq!(prompts(&events), ["open my email from Bob"]);
    assert_eq!(replies(&events), 1);
}

#[tokio::test]
async fn the_interceptor_is_not_asked_again() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(0), tx);
    let asked = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let seen = asked.clone();
    coord.set_interceptor(Arc::new(move |r: &str| {
        seen.lock().unwrap().push(r.to_string());
        false
    }));
    coord.restart_foreground("open my email from Bob");
    events_until_finished(&mut rx, 1).await;
    assert!(asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_joined_words_do_not_wait_for_the_stopped_turns_model() {
    // The first turn's model would take 3 s more: the stop ends its call, so
    // the joined request starts at once (and nothing of the old answer streams).
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(3000), tx);
    assert!(coord.submit_foreground("open my email"));
    tokio::time::sleep(Duration::from_millis(100)).await;
    let restarted = std::time::Instant::now();
    coord.restart_foreground("open my email from Bob");
    let mut seen = Vec::new();
    loop {
        let e = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .expect("an event")
            .expect("channel open");
        let second =
            matches!(&e, AgentEvent::Started { worker: 0, prompt } if prompt.ends_with("Bob"));
        seen.push(e);
        if second {
            break;
        }
    }
    assert!(
        restarted.elapsed() < Duration::from_millis(1000),
        "{:?}",
        restarted.elapsed()
    );
    assert!(
        !seen
            .iter()
            .any(|e| matches!(e, AgentEvent::ReplyDelta { .. })),
        "{seen:?}"
    );
}
