//! A `done` answer reaches listeners while the model is still writing it.

use cc_core::event::WorkerId;
use cc_core::session::{Agent, AgentSettings, AutoConfirm, CancelFlag, ToolBox};
use cc_core::testing::{EchoTool, MockModel};
use cc_core::traits::Tool;
use cc_core::workers::BACKGROUND_BASE;
use cc_core::{AgentEvent, CoreError};
use std::sync::Arc;
use tokio::sync::mpsc;

fn agent(model: MockModel, stream: bool) -> Agent {
    let tools: Vec<Arc<dyn Tool>> = vec![Arc::new(EchoTool)];
    Agent {
        model: Arc::new(model),
        desktop: None,
        tools: ToolBox::new(tools),
        confirmer: Arc::new(AutoConfirm),
        settings: AgentSettings {
            stream,
            ..AgentSettings::default()
        },
        history: Default::default(),
        context: None,
        privacy: None,
    }
}

async fn run(a: &mut Agent, worker: WorkerId) -> (Result<String, CoreError>, Vec<AgentEvent>) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let out = a
        .run_turn(worker, "what's up", &tx, &CancelFlag::new())
        .await;
    drop(tx);
    let mut events = Vec::new();
    while let Some(e) = rx.recv().await {
        events.push(e);
    }
    (out, events)
}

/// The streamed text, `|` where an abandoned stream was dropped.
fn streamed(events: &[AgentEvent]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            AgentEvent::ReplyDelta { text, .. } => Some(text.as_str()),
            AgentEvent::ReplyAbandoned { .. } => Some("|"),
            _ => None,
        })
        .collect()
}

fn position(events: &[AgentEvent], pick: impl Fn(&AgentEvent) -> bool) -> usize {
    events.iter().position(pick).expect("event present")
}

#[tokio::test]
async fn streams_the_answer_before_the_reply() {
    let model =
        MockModel::new([r#"{"action":"done","message":"It is sunny. Enjoy it!"}"#]).streaming(5);
    let mut a = agent(model, true);
    let (out, events) = run(&mut a, 0).await;
    assert_eq!(out.unwrap(), "It is sunny. Enjoy it!");
    assert_eq!(streamed(&events), "It is sunny. Enjoy it!");
    let deltas = events
        .iter()
        .filter(|e| matches!(e, AgentEvent::ReplyDelta { .. }))
        .count();
    assert!(deltas > 1, "arrived in pieces");
    let first = position(&events, |e| matches!(e, AgentEvent::ReplyDelta { .. }));
    let reply = position(&events, |e| matches!(e, AgentEvent::Reply { .. }));
    assert!(first < reply);
}

#[tokio::test]
async fn only_the_done_step_streams() {
    let model = MockModel::new([
        r#"{"action":"tool","name":"echo","args":{"text":"hi"},"message":"Echoing"}"#,
        r#"{"action":"done","message":"Done echoing."}"#,
    ])
    .streaming(3);
    let mut a = agent(model, true);
    let (_, events) = run(&mut a, 0).await;
    assert_eq!(streamed(&events), "Done echoing.");
}

#[tokio::test]
async fn nothing_streams_when_turned_off_or_off_the_primary_assistant() {
    for (stream, worker) in [(false, 0), (true, 1), (true, BACKGROUND_BASE)] {
        let model = MockModel::new([r#"{"action":"done","message":"Quietly done."}"#]).streaming(4);
        let mut a = agent(model, stream);
        let (out, events) = run(&mut a, worker).await;
        assert_eq!(out.unwrap(), "Quietly done.");
        assert_eq!(streamed(&events), "", "stream={stream} worker={worker}");
    }
}

#[tokio::test]
async fn a_rejected_answer_is_abandoned_and_the_retry_streams() {
    let model = MockModel::new([
        r#"{"action":"done","message":"Oops","pixels":"lots"}"#,
        r#"{"action":"done","message":"Fixed."}"#,
    ])
    .streaming(4);
    let mut a = agent(model, true);
    let (out, events) = run(&mut a, 0).await;
    assert_eq!(out.unwrap(), "Fixed.");
    assert_eq!(streamed(&events), "Oops|Fixed.");
}

#[tokio::test]
async fn a_failed_model_call_abandons_what_streamed() {
    // One reply, then the mock runs out: the second step errors.
    let model = MockModel::new([r#"{"action":"done","message":"Half","pixels":"x"}"#]).streaming(4);
    let mut a = agent(model, true);
    let mut settings = a.settings.clone();
    settings.max_steps = 1;
    a.settings = settings;
    let (out, events) = run(&mut a, 0).await;
    assert!(out.is_err());
    assert_eq!(streamed(&events), "Half|");
}
