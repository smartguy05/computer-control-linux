//! More turns while the screen cannot be seen (C8 review): tools refused by a
//! locked desktop, tools that put something on the screen, `look`, running out
//! of steps, approvals the desktop's own report saves, and what the agent says
//! it will do about such a step (`AgentEvent::Planned`). See
//! `screen_unavailable.rs` for the basics.

use async_trait::async_trait;
use cc_core::config::ConfirmPolicy;
use cc_core::session::ToolBox;
use cc_core::session::{Agent, AgentSettings, Ask, AutoConfirm, CancelFlag, Confirmer, Decision};
use cc_core::testing::{EchoTool, MockDesktop, MockModel};
use cc_core::traits::{Desktop, Tool, ToolOutput};
use cc_core::{Action, AgentEvent, CoreError, ScreenBlock, StepPlan};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::mpsc;

const DONE: &str = r#"{"action":"done","message":"I can't see the screen."}"#;
const CLICK: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Open the mail"}"#;
const LOOK: &str = r#"{"action":"look"}"#;
const LAUNCH: &str = r#"{"action":"tool","name":"launch","args":{"name":"Mail"}}"#;
const SHOW: &str = r#"{"action":"tool","name":"show","args":{"name":"Mail"}}"#;
const ECHO: [&str; 3] = [
    r#"{"action":"tool","name":"echo","args":{"text":"one"}}"#,
    r#"{"action":"tool","name":"echo","args":{"text":"two"}}"#,
    r#"{"action":"tool","name":"echo","args":{"text":"three"}}"#,
];

/// The Windows launcher's refusal while the PC is locked (before the variant).
const WIN_LOCKED: &str =
    "locked: the computer is locked, so ccwin cannot see or use the screen until it is unlocked";

fn agent(model: Arc<MockModel>, desktop: Arc<MockDesktop>, tools: Vec<Arc<dyn Tool>>) -> Agent {
    Agent {
        model,
        desktop: Some(desktop as Arc<dyn Desktop>),
        tools: ToolBox::new(tools),
        confirmer: Arc::new(AutoConfirm),
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm: ConfirmPolicy::Never,
            pace: cc_core::Pace::Responsive,
            max_steps: 6,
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

async fn run(a: &mut Agent, request: &str) -> (Result<String, CoreError>, Vec<AgentEvent>) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let out = a.run_turn(0, request, &tx, &CancelFlag::new()).await;
    drop(tx);
    let mut events = Vec::new();
    while let Some(e) = rx.recv().await {
        events.push(e);
    }
    (out, events)
}

fn user(model: &MockModel, n: usize) -> String {
    model.requests.lock().unwrap()[n].user.clone()
}

fn plans(events: &[AgentEvent]) -> Vec<StepPlan> {
    events
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Planned { plan, .. } => Some(*plan),
            _ => None,
        })
        .collect()
}

/// A tool that counts its runs and fails like the Windows launcher while
/// locked (`fails`), or puts something on the screen (`on_screen`).
struct Counted {
    name: &'static str,
    on_screen: bool,
    fails: Option<&'static str>,
    runs: AtomicUsize,
}

impl Counted {
    fn new(name: &'static str, on_screen: bool, fails: Option<&'static str>) -> Arc<Self> {
        Arc::new(Self {
            name,
            on_screen,
            fails,
            runs: AtomicUsize::new(0),
        })
    }
    fn runs(&self) -> usize {
        self.runs.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl Tool for Counted {
    fn name(&self) -> &'static str {
        self.name
    }
    fn usage(&self) -> &'static str {
        "test only"
    }
    fn needs_screen(&self) -> bool {
        self.on_screen
    }
    async fn run(&self, _args: serde_json::Value) -> cc_core::Result<ToolOutput> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        match self.fails {
            Some(text) => Err(CoreError::Desktop(text.into())),
            None => Ok(ToolOutput {
                message: "Launched Mail".into(),
                ..ToolOutput::default()
            }),
        }
    }
}

/// Approves everything and counts how often it was asked.
#[derive(Default)]
struct Counting(AtomicUsize);

#[async_trait]
impl Confirmer for Counting {
    async fn confirm(&self, _: usize, _: &Action) -> Decision {
        self.0.fetch_add(1, Ordering::SeqCst);
        Decision::Run
    }
    async fn confirm_step(&self, _: Ask<'_>) -> Decision {
        self.0.fetch_add(1, Ordering::SeqCst);
        Decision::Run
    }
    async fn review_step(&self, _: Ask<'_>) -> Decision {
        self.0.fetch_add(1, Ordering::SeqCst);
        Decision::Run
    }
}

#[tokio::test]
async fn a_tool_the_locked_desktop_refuses_ends_the_turn_after_one_refusal() {
    // With screen_context off nothing tells the loop before the launcher does.
    let model = Arc::new(MockModel::new([LAUNCH; 6]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let launch = Counted::new("launch", false, Some(WIN_LOCKED));
    let mut a = agent(model.clone(), desktop, vec![launch.clone()]);
    a.settings.screen_context = false;
    let err = run(&mut a, "open my email").await.0.unwrap_err();
    assert_eq!(err.screen_block(), Some(ScreenBlock::Locked), "{err}");
    assert_eq!(model.calls(), 2, "one refusal fed back, then the end");
    let second = user(&model, 1);
    assert!(
        second.contains(
            "refused: the screen cannot be seen right now because the computer is locked"
        ),
        "{second}"
    );
    // The desktop's own words stay out of the model's message.
    assert!(!second.contains("ccwin"), "{second}");
}

#[tokio::test]
async fn a_tool_that_puts_something_on_the_screen_is_not_run_while_it_cannot_be_seen() {
    let model = Arc::new(MockModel::new([SHOW, DONE]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let show = Counted::new("show", true, None);
    let mut a = agent(model.clone(), desktop, vec![show.clone()]);
    let (out, events) = run(&mut a, "open my email").await;
    assert_eq!(out.unwrap(), "I can't see the screen.");
    assert_eq!(show.runs(), 0, "nothing launched behind the lock");
    assert!(
        user(&model, 1).contains("refused: the screen cannot be seen"),
        "{}",
        user(&model, 1)
    );
    assert_eq!(plans(&events)[0], StepPlan::Refused);
}

#[tokio::test]
async fn a_tool_that_puts_something_on_the_screen_runs_when_it_can_be_seen() {
    let model = Arc::new(MockModel::new([SHOW, DONE]));
    let show = Counted::new("show", true, None);
    let mut a = agent(model, Arc::new(MockDesktop::default()), vec![show.clone()]);
    run(&mut a, "open my email").await.0.unwrap();
    assert_eq!(show.runs(), 1);
}

#[tokio::test]
async fn looking_again_and_again_while_locked_ends_with_the_lock() {
    let model = Arc::new(MockModel::new([LOOK; 6]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let mut a = agent(model.clone(), desktop, vec![]);
    let err = run(&mut a, "what's on my screen?").await.0.unwrap_err();
    assert_eq!(err.screen_block(), Some(ScreenBlock::Locked), "{err}");
    assert_eq!(model.calls(), 2);
}

#[tokio::test]
async fn running_out_of_steps_while_locked_names_the_lock() {
    let model = Arc::new(MockModel::new(ECHO));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let mut a = agent(model, desktop, vec![Arc::new(EchoTool)]);
    a.settings.max_steps = 3;
    let err = run(&mut a, "check my mail").await.0.unwrap_err();
    assert_eq!(err.screen_block(), Some(ScreenBlock::Locked), "{err}");
}

#[tokio::test]
async fn running_out_of_steps_with_the_screen_seen_is_still_the_step_limit() {
    let model = Arc::new(MockModel::new(ECHO));
    let mut a = agent(
        model,
        Arc::new(MockDesktop::default()),
        vec![Arc::new(EchoTool)],
    );
    a.settings.max_steps = 3;
    let err = run(&mut a, "check my mail").await.0.unwrap_err();
    assert!(matches!(err, CoreError::StepLimit(3)), "{err:?}");
}

#[tokio::test]
async fn no_approval_is_asked_when_the_desktop_says_it_is_locked_without_screenshots() {
    let model = Arc::new(MockModel::new([CLICK; 6]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let confirmer = Arc::new(Counting::default());
    let mut a = agent(model.clone(), desktop.clone(), vec![]);
    a.settings.screen_context = false;
    a.settings.confirm = ConfirmPolicy::Every;
    a.confirmer = confirmer.clone();
    let (out, events) = run(&mut a, "open my email").await;
    assert_eq!(out.unwrap_err().screen_block(), Some(ScreenBlock::Locked));
    assert_eq!(confirmer.0.load(Ordering::SeqCst), 0, "nothing asked");
    assert_eq!(plans(&events), [StepPlan::Refused, StepPlan::Refused]);
    assert!(desktop.calls().is_empty(), "{:?}", desktop.calls());
}

#[tokio::test]
async fn a_live_voice_step_while_locked_asks_nothing() {
    let model = Arc::new(MockModel::new(Vec::<&str>::new()));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let confirmer = Arc::new(Counting::default());
    let mut a = agent(model, desktop.clone(), vec![]);
    a.settings.confirm = ConfirmPolicy::Every;
    a.confirmer = confirmer.clone();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let click: Action = serde_json::from_str(CLICK).unwrap();
    for _ in 0..3 {
        let out = a
            .perform(0, click.clone(), &tx, &CancelFlag::new())
            .await
            .unwrap();
        assert!(out.contains("the computer is locked"), "{out}");
    }
    drop(tx);
    let mut events = Vec::new();
    while let Some(e) = rx.recv().await {
        events.push(e);
    }
    assert_eq!(confirmer.0.load(Ordering::SeqCst), 0, "nothing asked");
    assert!(plans(&events).iter().all(|p| *p == StepPlan::Refused));
    assert!(desktop.calls().is_empty());
}

#[tokio::test]
async fn a_desktop_that_does_not_say_so_is_asked_about_and_refuses_itself() {
    // A desktop without `Desktop::screen_block` (ccwin before it re-pins):
    // the approval is asked, then its refusal ends the turn the same way.
    let model = Arc::new(MockModel::new([CLICK; 6]));
    let desktop = Arc::new(MockDesktop::with_unreported_block(ScreenBlock::Locked));
    let confirmer = Arc::new(Counting::default());
    let mut a = agent(model.clone(), desktop.clone(), vec![]);
    a.settings.screen_context = false;
    a.settings.confirm = ConfirmPolicy::Every;
    a.confirmer = confirmer.clone();
    let err = run(&mut a, "open my email").await.0.unwrap_err();
    assert_eq!(err.screen_block(), Some(ScreenBlock::Locked), "{err}");
    assert_eq!(model.calls(), 2);
    assert_eq!(confirmer.0.load(Ordering::SeqCst), 2);
    assert!(desktop.calls().is_empty(), "{:?}", desktop.calls());
}
