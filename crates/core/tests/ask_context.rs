//! The agent loop hands a confirmer the whole context of the step it asks about
//! (`Confirmer::confirm_step` / `review_step` with an `Ask`): the step before it,
//! the reason it was held and its risk. A spoken question needs them to read
//! typed text back and to ask "yes, buy it" at high risk (SPEC §4.1).

use cc_core::action::risk::Risk;
use cc_core::config::ConfirmPolicy;
use cc_core::event::WorkerId;
use cc_core::session::{Agent, AgentSettings, Ask, CancelFlag, Confirmer, Decision, ToolBox};
use cc_core::testing::{DesktopCall, MockDesktop, MockModel, ScriptedConfirm};
use cc_core::traits::Desktop;
use cc_core::{Action, CoreError};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

fn settings(confirm: ConfirmPolicy) -> AgentSettings {
    AgentSettings {
        screen_context: true,
        allow_actions: true,
        confirm,
        pace: cc_core::Pace::Responsive,
        max_steps: 6,
        max_tokens: 256,
        background: false,
        by_context: false,
        stream: false,
        listener: false,
    }
}

fn agent(
    model: Arc<MockModel>,
    desktop: Arc<MockDesktop>,
    c: Arc<dyn Confirmer>,
    s: AgentSettings,
) -> Agent {
    Agent {
        model,
        desktop: Some(desktop as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![]),
        confirmer: c,
        settings: s,
        history: Default::default(),
        context: None,
        privacy: None,
    }
}

async fn run(a: &mut Agent, request: &str) -> Result<String, CoreError> {
    let (tx, _rx) = mpsc::unbounded_channel();
    a.run_turn(0, request, &tx, &CancelFlag::new()).await
}

/// What one `Ask` held.
#[derive(Debug, Clone, PartialEq)]
struct Seen {
    method: &'static str,
    action: String,
    previous: Option<String>,
    reason: Option<String>,
    risk: Risk,
}

/// Records every question with its context and answers `answer`. The old
/// context-free methods record themselves as "confirm"/"review" so a loop that
/// still calls them fails the test with a clear message.
struct Contexts {
    seen: Mutex<Vec<Seen>>,
    answer: Decision,
}

impl Contexts {
    fn new(answer: Decision) -> Arc<Self> {
        Arc::new(Self {
            seen: Mutex::new(Vec::new()),
            answer,
        })
    }
    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
    fn log(&self, method: &'static str, ask: Ask<'_>) -> Decision {
        self.seen.lock().unwrap().push(Seen {
            method,
            action: ask.action.label(),
            previous: ask.previous.and_then(|p| p.text.clone()),
            reason: ask.reason.map(str::to_string),
            risk: ask.risk,
        });
        self.answer
    }
}

#[async_trait::async_trait]
impl Confirmer for Contexts {
    async fn confirm(&self, worker: WorkerId, action: &Action) -> Decision {
        let ask = Ask {
            worker,
            action,
            previous: None,
            reason: None,
            risk: Risk::Normal,
        };
        self.log("confirm (no context)", ask);
        Decision::Skip
    }
    async fn review(&self, worker: WorkerId, action: &Action, _: &str) -> Decision {
        let ask = Ask {
            worker,
            action,
            previous: None,
            reason: None,
            risk: Risk::Normal,
        };
        self.log("review (no context)", ask);
        Decision::Skip
    }
    async fn confirm_step(&self, ask: Ask<'_>) -> Decision {
        self.log("confirm_step", ask)
    }
    async fn review_step(&self, ask: Ask<'_>) -> Decision {
        self.log("review_step", ask)
    }
}

const DONE: &str = r#"{"action":"done","message":"Done."}"#;

#[tokio::test]
async fn every_asks_with_the_previous_step_so_typed_text_can_be_read_back() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"type","text":"hello Bob"}"#,
        r#"{"action":"key","text":"return","message":"Send the message"}"#,
        DONE,
    ]));
    let desktop = Arc::new(MockDesktop::default());
    let c = Contexts::new(Decision::Run);
    let mut a = agent(
        model,
        desktop.clone(),
        c.clone(),
        settings(ConfirmPolicy::Every),
    );
    assert!(run(&mut a, "say hello to Bob").await.is_ok());
    let seen = c.seen();
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert!(seen.iter().all(|s| s.method == "confirm_step"), "{seen:?}");
    assert_eq!(seen[0].previous, None, "the first step has none before it");
    assert_eq!(seen[1].previous.as_deref(), Some("hello Bob"));
    assert!(
        seen.iter().all(|s| s.reason.is_none()),
        "nothing is held under every"
    );
    assert!(
        desktop
            .calls()
            .iter()
            .any(|c| matches!(c, DesktopCall::Type(t) if t == "hello Bob"))
    );
}

#[tokio::test]
async fn risky_reviews_carry_the_reason_and_high_risk() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"click","x":0.5,"y":0.5,"message":"Pay £20 to Tesco"}"#,
        DONE,
    ]));
    let desktop = Arc::new(MockDesktop::default());
    let c = Contexts::new(Decision::Skip);
    let mut a = agent(
        model,
        desktop.clone(),
        c.clone(),
        settings(ConfirmPolicy::Risky),
    );
    assert!(run(&mut a, "pay Tesco").await.is_ok());
    let seen = c.seen();
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0].method, "review_step");
    assert_eq!(seen[0].risk, Risk::High);
    assert!(
        seen[0]
            .reason
            .as_deref()
            .is_some_and(|r| !r.trim().is_empty())
    );
    assert!(
        desktop
            .calls()
            .iter()
            .all(|c| !matches!(c, DesktopCall::Click(..)))
    );
}

#[tokio::test]
async fn an_ordinary_step_under_every_is_normal_risk() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"click","x":0.5,"y":0.5,"message":"Click the search box"}"#,
        DONE,
    ]));
    let c = Contexts::new(Decision::Run);
    let mut a = agent(
        model,
        Arc::new(MockDesktop::default()),
        c.clone(),
        settings(ConfirmPolicy::Every),
    );
    assert!(run(&mut a, "search").await.is_ok());
    let seen = c.seen();
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(
        (seen[0].method, seen[0].risk),
        ("confirm_step", Risk::Normal)
    );
}

#[tokio::test]
async fn confirmers_with_only_the_old_methods_behave_as_before() {
    // ScriptedConfirm implements only `confirm`: Skip, then Run.
    let model = Arc::new(MockModel::new([
        r#"{"action":"click","x":0.1,"y":0.1,"message":"First"}"#,
        r#"{"action":"click","x":0.2,"y":0.2,"message":"Second"}"#,
        DONE,
    ]));
    let desktop = Arc::new(MockDesktop::default());
    let c = Arc::new(ScriptedConfirm::new([Decision::Skip]));
    let mut a = agent(model, desktop.clone(), c, settings(ConfirmPolicy::Every));
    assert!(run(&mut a, "click twice").await.is_ok());
    let clicks = desktop
        .calls()
        .iter()
        .filter(|c| matches!(c, DesktopCall::Click(..)))
        .count();
    assert_eq!(clicks, 1, "the skipped step did not run, the next one did");
}
