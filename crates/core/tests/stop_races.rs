//! A Stop at the awkward moments of a turn (2026-12-23): between the model's
//! reply and its step, during the pause before a step (also one he had just
//! approved, or whose review ran out), while a tool runs, and while the model
//! is asked. Nothing that was not done yet is done after it, and nothing of the
//! stopped turn is answered.

use async_trait::async_trait;
use cc_core::config::ConfirmPolicy;
use cc_core::event::WorkerId;
use cc_core::session::{Agent, AgentSettings, CancelFlag, Confirmer, Decision, ToolBox};
use cc_core::testing::{DesktopCall, MockDesktop, MockModel};
use cc_core::traits::{Desktop, Tool, ToolOutput};
use cc_core::workers::Coordinator;
use cc_core::{Action, AgentEvent, CoreError};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::mpsc;

const CLICK: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Send"}"#;
const DONE: &str = r#"{"action":"done","message":"Done."}"#;

/// Presses Stop at one moment of a step.
struct StopsAt {
    cancel: CancelFlag,
    /// In the pause before the input, not as it answers.
    in_pause: bool,
}

#[async_trait]
impl Confirmer for StopsAt {
    async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
        // A countdown that ran out, or his yes, just as he pressed Stop.
        if self.in_pause {
            let cancel = self.cancel.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(5)).await;
                cancel.cancel();
            });
        } else {
            self.cancel.cancel();
        }
        Decision::Run
    }
    async fn before_input(&self, _: WorkerId, _: &Action, _: Duration) {
        self.cancel.cancel();
    }
}

/// A tool that takes a while (a web search), and counts its uses.
#[derive(Default)]
struct Slow {
    begun: AtomicUsize,
    finish: bool,
}

#[async_trait]
impl Tool for Slow {
    fn name(&self) -> &'static str {
        "slow"
    }
    fn usage(&self) -> &'static str {
        "{}"
    }
    async fn run(&self, _: serde_json::Value) -> cc_core::Result<ToolOutput> {
        self.begun.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_secs(2)).await;
        Ok(ToolOutput {
            message: "Found it.".into(),
            finish: self.finish,
            ..ToolOutput::default()
        })
    }
}

struct Rig {
    agent: Agent,
    desktop: Arc<MockDesktop>,
    tool: Arc<Slow>,
}

fn rig(model: MockModel, confirm: ConfirmPolicy, confirmer: Arc<dyn Confirmer>) -> Rig {
    let desktop = Arc::new(MockDesktop::default());
    let tool = Arc::new(Slow {
        finish: true,
        ..Slow::default()
    });
    let agent = Agent {
        model: Arc::new(model),
        desktop: Some(desktop.clone() as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![tool.clone() as Arc<dyn Tool>]),
        confirmer,
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm,
            pace: cc_core::Pace::Guided,
            max_steps: 6,
            max_tokens: 256,
            background: false,
            by_context: false,
            stream: true,
            listener: false,
        },
        history: Default::default(),
        context: None,
        privacy: None,
    };
    Rig {
        agent,
        desktop,
        tool,
    }
}

/// Run one turn; its result and its events.
async fn run(r: &mut Rig, cancel: &CancelFlag) -> (Result<String, CoreError>, Vec<AgentEvent>) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let out = r.agent.run_turn(0, "send it", &tx, cancel).await;
    drop(tx);
    let mut events = Vec::new();
    while let Some(e) = rx.recv().await {
        events.push(e);
    }
    (out, events)
}

fn clicked(r: &Rig) -> bool {
    let calls = r.desktop.calls();
    calls.iter().any(|c| matches!(c, DesktopCall::Click(..)))
}

fn stopped(r: &Rig, out: Result<String, CoreError>, events: &[AgentEvent]) {
    assert!(!clicked(r), "the step ran after the Stop");
    assert!(matches!(out, Err(CoreError::Cancelled)), "{out:?}");
    for e in events {
        assert!(
            !matches!(
                e,
                AgentEvent::Executed { .. }
                    | AgentEvent::ToolOutput { .. }
                    | AgentEvent::Reply { .. }
            ),
            "{e:?}"
        );
    }
}

#[tokio::test]
async fn a_stop_in_the_pause_before_a_step_ends_it() {
    let cancel = CancelFlag::new();
    let confirmer = Arc::new(StopsAt {
        cancel: cancel.clone(),
        in_pause: true,
    });
    let mut r = rig(
        MockModel::new([CLICK, DONE]),
        ConfirmPolicy::Never,
        confirmer,
    );
    let (out, events) = run(&mut r, &cancel).await;
    stopped(&r, out, &events);
}

#[tokio::test]
async fn a_stop_in_the_pause_after_a_yes_or_a_countdown_ends_the_step() {
    let cancel = CancelFlag::new();
    let confirmer = Arc::new(StopsAt {
        cancel: cancel.clone(),
        in_pause: true,
    });
    let mut r = rig(
        MockModel::new([CLICK, DONE]),
        ConfirmPolicy::Every,
        confirmer,
    );
    let (out, events) = run(&mut r, &cancel).await;
    stopped(&r, out, &events);
}

#[tokio::test]
async fn a_countdown_that_runs_out_as_he_stops_never_runs_the_step() {
    let cancel = CancelFlag::new();
    let confirmer = Arc::new(StopsAt {
        cancel: cancel.clone(),
        in_pause: false,
    });
    let mut r = rig(
        MockModel::new([CLICK, DONE]),
        ConfirmPolicy::Every,
        confirmer,
    );
    let (out, events) = run(&mut r, &cancel).await;
    stopped(&r, out, &events);
}

/// The turn does not wait for the tool, and what it finds is not said.
#[tokio::test]
async fn a_stop_while_a_tool_runs_ends_the_turn_at_once() {
    let cancel = CancelFlag::new();
    let model = MockModel::new([r#"{"action":"tool","name":"slow","args":{}}"#, DONE]);
    let mut r = rig(
        model,
        ConfirmPolicy::Never,
        Arc::new(cc_core::session::AutoConfirm),
    );
    let (tool, stop) = (r.tool.clone(), cancel.clone());
    let pressed = tokio::spawn(async move {
        while tool.begun.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        stop.cancel();
        std::time::Instant::now()
    });
    let (out, events) = run(&mut r, &cancel).await;
    let after = pressed.await.unwrap().elapsed();
    stopped(&r, out, &events);
    assert!(after < Duration::from_millis(500), "it took {after:?}");
}

/// The model's late reply is dropped, with the tool call in it (a background
/// task it would have started is one).
#[tokio::test]
async fn a_late_reply_starts_nothing() {
    let cancel = CancelFlag::new();
    let model = MockModel::new([r#"{"action":"tool","name":"slow","args":{}}"#, DONE])
        .delayed(Duration::from_millis(200));
    let mut r = rig(
        model,
        ConfirmPolicy::Never,
        Arc::new(cc_core::session::AutoConfirm),
    );
    let stop = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        stop.cancel();
    });
    let (out, events) = run(&mut r, &cancel).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    stopped(&r, out, &events);
    assert_eq!(r.tool.begun.load(Ordering::SeqCst), 0);
}

/// What a Stop would end, and which words are one, as a turn waits and runs.
#[tokio::test]
async fn the_coordinator_knows_what_a_stop_would_end() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(
        Arc::new(|| {
            let model = MockModel::new([DONE]).delayed(Duration::from_secs(60));
            rig(
                model,
                ConfirmPolicy::Never,
                Arc::new(cc_core::session::AutoConfirm),
            )
            .agent
        }),
        tx,
    );
    assert!(!coord.foreground_pending());
    assert!(!coord.stops_foreground("no, stop"), "nothing runs");
    coord.submit("send it");
    assert!(coord.foreground_pending(), "queued counts too");
    while !matches!(rx.recv().await, Some(AgentEvent::Started { .. })) {}
    assert!(coord.stops_foreground("no, stop"));
    assert!(!coord.stops_foreground("the other one"));
    coord.cancel_all();
    while !matches!(rx.recv().await, Some(AgentEvent::Finished { .. })) {}
    tokio::time::timeout(Duration::from_secs(2), async {
        while coord.foreground_pending() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("nothing is left");
}

/// Asks whether a hidden app may be shown; he presses Stop at that question.
struct StopsAtReveal {
    cancel: CancelFlag,
    /// Its answer never comes (the card just stays up).
    unanswered: bool,
    asked: std::sync::Mutex<Vec<String>>,
}

#[async_trait]
impl Confirmer for StopsAtReveal {
    async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
        Decision::Run
    }
    async fn reveal(&self, _: WorkerId, app: &str) -> bool {
        self.asked.lock().unwrap().push(app.into());
        self.cancel.cancel();
        if self.unanswered {
            std::future::pending::<()>().await;
        }
        true
    }
}

/// Runs a request that names two hidden apps; the questions put to him.
async fn asked_to_show(stopped_before: bool, unanswered: bool) -> Vec<String> {
    let cancel = CancelFlag::new();
    let confirmer = Arc::new(StopsAtReveal {
        cancel: cancel.clone(),
        unanswered,
        asked: Default::default(),
    });
    let hidden = ["org.signal.Signal".to_string(), "org.telegram".to_string()];
    let policy = Arc::new(cc_core::privacy::Policy::new(&hidden, None));
    let desktop = MockDesktop::with_hidden(policy.clone(), "org.signal.Signal", "Signal")
        .and_hidden("org.telegram", "Telegram");
    let mut r = rig(
        MockModel::new([DONE]),
        ConfirmPolicy::Never,
        confirmer.clone(),
    );
    r.agent.desktop = Some(Arc::new(desktop));
    r.agent.privacy = Some(policy.clone());
    if stopped_before {
        cancel.cancel();
    }
    let (tx, _rx) = mpsc::unbounded_channel();
    let request = "copy the last message from Signal to Telegram";
    let turn = r.agent.run_turn(0, request, &tx, &cancel);
    let out = tokio::time::timeout(Duration::from_secs(2), turn)
        .await
        .expect("the stopped turn does not wait for an answer");
    assert!(matches!(out, Err(CoreError::Cancelled)), "{out:?}");
    assert!(policy.is_hidden("org.signal.Signal", std::time::Instant::now()));
    confirmer.asked.lock().unwrap().clone()
}

#[tokio::test]
async fn a_stop_ends_the_questions_about_hidden_apps() {
    assert_eq!(
        asked_to_show(false, false).await,
        ["Signal"],
        "no second one"
    );
    assert_eq!(asked_to_show(false, true).await, ["Signal"], "nor a wait");
    assert!(asked_to_show(true, false).await.is_empty(), "none after it");
}

/// Never answers a step's card.
struct Unanswered;

#[async_trait]
impl Confirmer for Unanswered {
    async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
        std::future::pending().await
    }
}

/// The card went up just after the Stop had answered the ones there were.
#[tokio::test]
async fn a_stopped_turn_never_waits_at_a_card() {
    let cancel = CancelFlag::new();
    let mut r = rig(
        MockModel::new([CLICK, DONE]),
        ConfirmPolicy::Every,
        Arc::new(Unanswered),
    );
    let stop = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        stop.cancel();
    });
    let turn = tokio::time::timeout(Duration::from_secs(2), run(&mut r, &cancel));
    let (out, events) = turn.await.expect("it ends");
    stopped(&r, out, &events);
}
