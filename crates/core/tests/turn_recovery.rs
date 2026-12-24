//! A turn that goes wrong (regression, 2026-12-21): the user's correction reaches
//! the running turn, repeating the same step is pointed out, the last step asks
//! for an answer, and a turn that gives up is remembered for the next one.

use cc_core::session::{Agent, AgentSettings, AutoConfirm, CancelFlag, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::traits::{ChatModel, Desktop, StepRequest};
use cc_core::workers::{AgentFactory, Coordinator};
use cc_core::{AgentEvent, CoreError, Result};
use std::sync::Arc;
use tokio::sync::{Notify, mpsc};

const CLICK: &str = r#"{"action":"click","x":0.5,"y":0.5}"#;
const DONE: &str = r#"{"action":"done","message":"Found it."}"#;

fn agent(model: Arc<dyn ChatModel>, max_steps: usize) -> Agent {
    Agent {
        model,
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        tools: ToolBox::new(Vec::new()),
        confirmer: Arc::new(AutoConfirm),
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm: cc_core::config::ConfirmPolicy::Never,
            pace: cc_core::Pace::Responsive,
            max_steps,
            max_tokens: 256,
            background: false,
            by_context: false,
            stream: false,
            listener: false,
        },
        history: Default::default(),
        context: None,
        privacy: None,
    }
}

async fn run(a: &mut Agent, request: &str, cancel: &CancelFlag) -> Result<String> {
    let (tx, _rx) = mpsc::unbounded_channel();
    a.run_turn(0, request, &tx, cancel).await
}

fn user(model: &MockModel, n: usize) -> String {
    model.requests.lock().unwrap()[n].user.clone()
}

#[tokio::test]
async fn what_the_user_said_meanwhile_reaches_the_next_step() {
    let model = Arc::new(MockModel::new([CLICK, DONE]));
    let mut a = agent(model.clone(), 6);
    let cancel = CancelFlag::new();
    cancel.add_note("it's rover.epetalo.us");
    run(&mut a, "find when I shared rover.au", &cancel)
        .await
        .unwrap();
    assert!(user(&model, 0).contains("The user just said: \"it's rover.epetalo.us\""));
    assert!(cancel.take_notes().is_empty(), "a note is used once");
}

#[tokio::test]
async fn the_same_step_three_times_is_pointed_out() {
    let model = Arc::new(MockModel::new([CLICK, CLICK, CLICK, DONE]));
    let mut a = agent(model.clone(), 10);
    run(&mut a, "search", &CancelFlag::new()).await.unwrap();
    assert!(!user(&model, 2).contains("tried this 3 times"));
    assert!(user(&model, 3).contains("tried this 3 times"));
}

#[tokio::test]
async fn the_last_step_asks_for_an_answer() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"click","x":0.1,"y":0.1}"#,
        r#"{"action":"click","x":0.2,"y":0.2}"#,
        DONE,
    ]));
    let mut a = agent(model.clone(), 3);
    assert_eq!(
        run(&mut a, "search", &CancelFlag::new()).await.unwrap(),
        "Found it."
    );
    assert!(!user(&model, 1).contains("This is your last step"));
    assert!(user(&model, 2).contains("This is your last step"));
}

#[tokio::test]
async fn a_turn_that_gave_up_is_remembered() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"click","x":0.1,"y":0.1}"#,
        r#"{"action":"click","x":0.2,"y":0.2}"#,
        DONE,
    ]));
    let mut a = agent(model.clone(), 2);
    assert!(matches!(
        run(&mut a, "find rover.au", &CancelFlag::new()).await,
        Err(CoreError::StepLimit(2))
    ));
    run(&mut a, "it's rover.epetalo.us", &CancelFlag::new())
        .await
        .unwrap();
    let reqs = model.requests.lock().unwrap();
    let history = &reqs[2].history;
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].text, "find rover.au");
    assert!(
        history[1].text.contains("Couldn't finish"),
        "{}",
        history[1].text
    );
}

/// Holds its first reply until released.
struct Gated {
    inner: MockModel,
    gate: Arc<Notify>,
    started: Arc<Notify>,
}

#[async_trait::async_trait]
impl ChatModel for Gated {
    fn name(&self) -> String {
        "gated".into()
    }
    fn supports_vision(&self) -> bool {
        true
    }
    async fn complete(&self, request: &StepRequest) -> Result<String> {
        if self.inner.calls() == 0 {
            self.started.notify_one();
            self.gate.notified().await;
        }
        self.inner.complete(request).await
    }
}

#[tokio::test]
async fn a_request_while_busy_goes_into_the_running_turn() {
    let gate = Arc::new(Notify::new());
    let started = Arc::new(Notify::new());
    let model = Arc::new(Gated {
        inner: MockModel::new([CLICK, DONE, DONE]),
        gate: gate.clone(),
        started: started.clone(),
    });
    let m = model.clone();
    let factory: AgentFactory = Arc::new(move || agent(m.clone(), 6));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory, tx);
    coord.submit("find rover.au");
    started.notified().await;
    assert_eq!(coord.submit("it's rover.epetalo.us"), 0);
    gate.notify_one();
    let mut turns = 0;
    while let Some(e) = rx.recv().await {
        match e {
            AgentEvent::Started { .. } => turns += 1,
            AgentEvent::Finished { .. } => break,
            _ => {}
        }
    }
    assert_eq!(turns, 1, "the correction did not start a turn of its own");
    let second = model.inner.requests.lock().unwrap()[1].user.clone();
    assert!(second.contains("it's rover.epetalo.us"), "{second}");
}
